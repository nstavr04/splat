//! Small helpers around macOS: threads, pictures, words, layers, sounds.
use crate::{sound::Sound, ink::Image};
use block2::RcBlock;
use objc2::{define_class, msg_send, rc::Retained, runtime::AnyObject, sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::*;
use objc2_core_foundation::*;
use objc2_core_graphics::*;
use objc2_foundation::*;
use objc2_quartz_core::*;
use std::{cell::{Cell, RefCell}, collections::HashMap, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}};

pub type Pic = CFRetained<CGImage>;
pub const PLUM: u32 = 0x1D0F1A;
/// On during checks: no sounds, and nobody's real settings are touched.
pub static TESTING: AtomicBool = AtomicBool::new(false);
pub fn testing() -> bool { TESTING.load(Relaxed) }

pub fn mtm() -> MainThreadMarker { MainThreadMarker::new().expect("main thread only") }
pub fn now() -> f64 { CACurrentMediaTime() }
pub fn pt(x: f64, y: f64) -> CGPoint { CGPoint { x, y } }
pub fn rect(x: f64, y: f64, w: f64, h: f64) -> CGRect { CGRect { origin: pt(x, y), size: CGSize { width: w, height: h } } }
pub fn holds(r: CGRect, p: CGPoint) -> bool { p.x >= r.origin.x && p.y >= r.origin.y && p.x < r.origin.x + r.size.width && p.y < r.origin.y + r.size.height }
pub fn mid(r: CGRect) -> CGPoint { pt(r.origin.x + r.size.width / 2., r.origin.y + r.size.height / 2.) }
pub fn gap(a: CGPoint, b: CGPoint) -> f64 { (a.x - b.x).hypot(a.y - b.y) }
pub fn ns(s: &str) -> Retained<NSString> { NSString::from_str(s) }
pub fn url(p: &Path) -> Retained<NSURL> { NSURL::fileURLWithPath(&ns(&p.to_string_lossy())) }
pub fn name(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().into() }
/// Turns off all the floating about when macOS is set to reduce motion.
pub fn lively() -> f64 {
    thread_local!(static SEEN: Cell<(f64, f64)> = const { Cell::new((-9., 1.)) }); let (t, l) = SEEN.get(); if now() - t < 1. { return l }
    let l = if NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() { 0. } else { 1. }; SEEN.set((now(), l)); l
}

pub struct Carry<T>(pub T);
unsafe impl<T> Send for Carry<T> {}

/// Runs on the main thread soon, even while an alert is up.
pub fn on_main(f: impl FnOnce() + Send + 'static) {
    let f = Cell::new(Some(f)); let b = RcBlock::new(move || if let Some(f) = f.take() { f() });
    let Some(l) = CFRunLoop::main() else { return };
    unsafe { l.perform_block(kCFRunLoopCommonModes.map(|m| m.as_ref()), Some(&b)) }; l.wake_up();
}
fn timer(s: f64, repeats: bool, f: impl Fn() + 'static) -> Retained<NSTimer> {
    let b = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| f());
    unsafe { let t = NSTimer::timerWithTimeInterval_repeats_block(s, repeats, &b); NSRunLoop::mainRunLoop().addTimer_forMode(&t, NSRunLoopCommonModes); t }
}
pub fn after(s: f64, f: impl FnOnce() + 'static) { let f = Cell::new(Some(f)); timer(s, false, move || if let Some(f) = f.take() { f() }); }
pub enum Beat { Timer(Retained<NSTimer>), Link(Retained<AnyObject>) }
pub fn every(s: f64, f: impl Fn() + 'static) -> Beat { Beat::Timer(timer(s, true, f)) }
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SplatTicker"]
    #[ivars = Box<dyn Fn()>]
    struct Ticker;
    impl Ticker { #[unsafe(method(tick:))] fn tick(&self, _l: &AnyObject) { let me = self.retain(); (me.ivars())() } } // held on to, since a beat can end itself
);
/// Runs just before every new picture on the screen, as often as the screen can manage. A plain timer drifts in and out of step with it. Before macOS 14 that's all there is.
pub fn frames(f: impl Fn() + 'static) -> Beat {
    let f = move || paced(&f); let sel = sel!(displayLinkWithTarget:selector:);
    if let Some(s) = screen().filter(|s| s.respondsToSelector(sel) && crate::checks::arg("--offscreen").is_none()) {
        let t = Ticker::alloc(mtm()).set_ivars(Box::new(f)); let t: Retained<Ticker> = unsafe { msg_send![super(t), init] };
        return unsafe { let l: Retained<AnyObject> = msg_send![&s, displayLinkWithTarget: &*t, selector: sel!(tick:)]; let _: () = msg_send![&l, addToRunLoop: &*NSRunLoop::mainRunLoop(), forMode: NSRunLoopCommonModes]; Beat::Link(l) }
    }
    every(1. / 120., f)
}
// For the speed check: when each beat began, how long it took, and whether it changed anything on screen.
thread_local! { pub static PACE: RefCell<Option<Vec<(f64, f64, bool)>>> = const { RefCell::new(None) }; pub static MOVED: Cell<bool> = const { Cell::new(false) }; }
fn paced(f: &impl Fn()) { if PACE.with_borrow(|p| p.is_none()) { return f() } let t = now(); MOVED.set(false); f(); let d = now() - t; PACE.with_borrow_mut(|p| if let Some(p) = p { p.push((t, d, MOVED.get())) }) }
impl Drop for Beat { fn drop(&mut self) { match self { Beat::Timer(t) => t.invalidate(), Beat::Link(l) => unsafe { let _: () = msg_send![&**l, invalidate]; } } } }

// Checks can move this pointer; otherwise it's the real one.
thread_local!(pub static HAND: Cell<Option<CGPoint>> = const { Cell::new(None) });
pub fn pointer() -> CGPoint { HAND.get().unwrap_or_else(NSEvent::mouseLocation) }

// MARK: Springs. Everything that moves hangs on one.
#[derive(Default, Clone, Copy)]
pub struct Spring { pub x: f64, pub v: f64 }
impl Spring {
    pub fn at(x: f64) -> Spring { Spring { x, v: 0. } }
    pub fn to(&mut self, goal: f64, k: f64, d: f64, dt: f64) { for _ in 0..2 { let h = dt / 2.; self.v += ((goal - self.x) * k - self.v * d) * h; self.x += self.v * h } }
}

// MARK: Pictures and words
fn srgb() -> Option<CFRetained<CGColorSpace>> { CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })) }
pub fn pic(i: &Image) -> Pic {
    let bytes = unsafe { std::slice::from_raw_parts(i.px.as_ptr().cast::<u8>(), i.px.len() * 4) };
    let p = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(bytes)));
    unsafe { CGImage::new(i.w, i.h, 8, 32, i.w * 4, srgb().as_deref(), CGBitmapInfo(CGImageAlphaInfo::PremultipliedLast.0), p.as_deref(), std::ptr::null(), true, CGColorRenderingIntent::RenderingIntentDefault) }.expect("a picture")
}
/// Draws with AppKit into a new picture, `scale` pixels per point.
pub fn draw(w: f64, h: f64, scale: f64, f: impl FnOnce(&CGContext)) -> Pic {
    let c = unsafe { CGBitmapContextCreate(std::ptr::null_mut(), (w * scale) as usize, (h * scale) as usize, 8, 0, srgb().as_deref(), CGImageAlphaInfo::PremultipliedLast.0) }.expect("a canvas");
    CGContext::scale_ctm(Some(&c), scale, scale); let old = NSGraphicsContext::currentContext();
    NSGraphicsContext::setCurrentContext(Some(&NSGraphicsContext::graphicsContextWithCGContext_flipped(&c, false)));
    f(&c); NSGraphicsContext::setCurrentContext(old.as_deref()); CGBitmapContextCreateImage(Some(&c)).expect("a picture")
}
pub fn save_png(i: &CGImage, path: &str) {
    let r = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), i);
    let d = unsafe { r.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }.expect("a png"); let _ = std::fs::write(path, d.to_vec());
}
pub fn color(h: u32, a: f64) -> Retained<NSColor> { let c = |s: u32| (h >> s & 255) as f64 / 255.; NSColor::colorWithSRGBRed_green_blue_alpha(c(16), c(8), c(0), a) }
/// The most hand-written letters every Mac has, for anything the painted ones can't spell.
pub fn font(size: f64) -> Retained<NSFont> { NSFont::fontWithName_size(&ns("ChalkboardSE-Bold"), size).unwrap_or_else(|| NSFont::boldSystemFontOfSize(size)) }
pub fn words(s: &str, f: &NSFont, c: &NSColor) -> Retained<NSAttributedString> {
    let (f, c): (&AnyObject, &AnyObject) = (f.as_ref(), c.as_ref());
    unsafe { NSAttributedString::new_with_attributes(&ns(s), &NSDictionary::from_slices(&[NSFontAttributeName, NSForegroundColorAttributeName], &[f, c])) }
}
pub fn put_words(s: &str, at: CGPoint, size: f64, c: &NSColor) { let a = words(s, &font(size), c); let z = a.size(); a.drawAtPoint(pt(at.x - z.width / 2., at.y - z.height / 2.)) }
pub fn symbol(n: &str, size: f64) -> Option<Retained<NSImage>> {
    let i = NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns(n), None)?;
    i.imageWithSymbolConfiguration(&NSImageSymbolConfiguration::configurationWithPointSize_weight(size, unsafe { NSFontWeightBold }))
}
pub fn image(p: &CGImage, w: f64, h: f64) -> Retained<NSImage> { NSImage::initWithCGImage_size(NSImage::alloc(), p, CGSize { width: w, height: h }) }

// MARK: Layers
/// Changes layers at once, without Core Animation easing them itself.
pub fn still(f: impl FnOnce()) { CATransaction::begin(); CATransaction::setDisableActions(true); f(); CATransaction::commit() }
pub fn show(l: &CALayer, p: Option<&CGImage>) { unsafe { l.setContents(p.map(|p| { let a: &AnyObject = p.as_ref(); a })) } }
pub fn sprite(on: &CALayer, p: Option<&CGImage>, w: f64, h: f64) -> Retained<CALayer> { let l = CALayer::new(); l.setBounds(rect(0., 0., w, h)); show(&l, p); on.addSublayer(&l); l }
/// Puts a layer somewhere, turned by `rot` radians and stretched.
pub fn place(l: &CALayer, at: CGPoint, sx: f64, sy: f64, rot: f64) { let (s, c) = rot.sin_cos(); l.setPosition(at); l.setAffineTransform(CGAffineTransform { a: c * sx, b: s * sx, c: -s * sy, d: c * sy, tx: 0., ty: 0. }) }
pub fn layered(frame: CGRect) -> Retained<NSView> { let v = NSView::initWithFrame(mtm().alloc(), frame); v.setWantsLayer(true); v.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable); v }

// MARK: Sounds
static WAVS: Mutex<Option<HashMap<String, Vec<u8>>>> = Mutex::new(None);
thread_local!(static PLAYING: RefCell<Vec<Retained<NSSound>>> = const { RefCell::new(vec![]) });
fn wav(s: Sound) -> Vec<u8> {
    let k = format!("{s:?}"); if let Some(w) = WAVS.lock().unwrap().get_or_insert_default().get(&k) { return w.clone() }
    let w = s.wav(); WAVS.lock().unwrap().get_or_insert_default().insert(k, w.clone()); w
}
pub fn warm_up() { std::thread::spawn(|| for s in Sound::every() { wav(s); }); }
pub fn play(s: Sound) {
    let v = crate::prefs::num("volume") as f32; if testing() || v < 0.01 { return }
    let Some(n) = NSSound::initWithData(NSSound::alloc(), &NSData::from_vec(wav(s))) else { return };
    n.setVolume(v); n.play(); PLAYING.with_borrow_mut(|p| { p.retain(|s| s.isPlaying()); p.push(n) });
}

// MARK: Bits of AppKit
pub fn app() -> Retained<NSApplication> { NSApplication::sharedApplication(mtm()) }
#[allow(deprecated)] pub fn come_forward() { app().activateIgnoringOtherApps(true) }
/// The camera notch, or the same place on a screen that hasn't got one.
pub fn notch(s: &NSScreen) -> CGRect {
    let (f, v) = (s.frame(), s.visibleFrame()); let top = f.origin.y + f.size.height; let (l, r) = (s.auxiliaryTopLeftArea(), s.auxiliaryTopRightArea()); let (a, b) = (l.origin.x + l.size.width, r.origin.x);
    if l.size.width > 0. && b - a > 40. { return rect(a, top - l.size.height, b - a, l.size.height) } let h = (top - v.origin.y - v.size.height).clamp(24., 40.); rect(mid(f).x - 92., top - h, 184., h)
}
/// A small tap from the trackpad, on Macs that can.
pub fn buzz() { if !testing() { NSHapticFeedbackManager::defaultPerformer().performFeedbackPattern_performanceTime(NSHapticFeedbackPattern::LevelChange, NSHapticFeedbackPerformanceTime::Now) } }
/// The screen the pointer is on.
pub fn screen() -> Option<Retained<NSScreen>> { let p = pointer(); NSScreen::screens(mtm()).iter().find(|s| holds(s.frame(), p)).or_else(|| NSScreen::mainScreen(mtm())) }
pub fn alert(title: &str, body: &str, buttons: &[&str]) -> bool { box_up(title, body, buttons, false) }
/// An alert the keyboard can't say yes to, and that takes no clicks for its first second.
pub fn careful(title: &str, body: &str, buttons: &[&str]) -> bool { box_up(title, body, buttons, true) }
fn box_up(title: &str, body: &str, buttons: &[&str], careful: bool) -> bool {
    let a = NSAlert::new(mtm()); a.setMessageText(&ns(title)); a.setInformativeText(&ns(body)); for b in buttons { a.addButtonWithTitle(&ns(b)); }
    if careful { let b = a.buttons(); for b in &b { b.setKeyEquivalent(&ns("")); b.setRefusesFirstResponder(true); b.setEnabled(false) } after(1., move || for b in &b { b.setEnabled(true) }) }
    a.window().setLevel(NSScreenSaverWindowLevel); come_forward(); a.runModal() == NSAlertFirstButtonReturn
}
/// Free space where this folder is, counting what macOS would clear out to make room.
pub fn room(dir: &Path) -> Option<i64> {
    let v = NSURL::fileURLWithPath(&ns(&dir.to_string_lossy())).resourceValuesForKeys_error(&NSArray::from_slice(&[unsafe { NSURLVolumeAvailableCapacityForImportantUsageKey }])).ok()?;
    let n = v.objectForKey(unsafe { NSURLVolumeAvailableCapacityForImportantUsageKey })?.downcast::<NSNumber>().ok()?.longLongValue(); (n > 0).then_some(n)
}
pub fn open_page(u: &str) { if let Some(u) = NSURL::URLWithString(&ns(u)) { NSWorkspace::sharedWorkspace().openURL(&u); } }
pub fn files_on(pb: &NSPasteboard) -> Vec<PathBuf> {
    use objc2::ClassType;
    let yes = NSNumber::new_bool(true); let yes: &AnyObject = yes.as_ref();
    let o = unsafe { NSDictionary::from_slices(&[NSPasteboardURLReadingFileURLsOnlyKey], &[yes]) };
    let found = unsafe { pb.readObjectsForClasses_options(&NSArray::from_slice(&[NSURL::class()]), Some(&o)) };
    found.map(|a| a.iter().filter_map(|u| u.downcast::<NSURL>().ok()?.path().map(|p| PathBuf::from(p.to_string()))).collect()).unwrap_or_default()
}
pub fn choose(folder: bool, from: Option<&Path>, word: &str) -> Vec<PathBuf> {
    let o = NSOpenPanel::openPanel(mtm()); o.setCanChooseDirectories(true); o.setCanChooseFiles(!folder); o.setAllowsMultipleSelection(!folder); o.setCanCreateDirectories(folder); o.setPrompt(Some(&ns(word)));
    if let Some(p) = from { o.setDirectoryURL(Some(&url(p))) }
    come_forward(); if o.runModal() != NSModalResponseOK { return vec![] }
    o.URLs().iter().filter_map(|u| u.path().map(|p| PathBuf::from(p.to_string()))).collect()
}
