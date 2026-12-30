//! The menu bar icon and everything that can open the slingshot.
use crate::{art::{Ammo, ALL}, hello, hotkey, identity::Identity, install, mac::*, mess, net::*, prefs, settings, sling, sound::Sound, update};
use block2::RcBlock;
use objc2::{define_class, msg_send, rc::Retained, runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject}, sel, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::CGRect;
use objc2_core_graphics::*;
use objc2_foundation::*;
use std::{cell::{Cell, RefCell}, path::PathBuf, ptr::NonNull, sync::{mpsc::{channel, Receiver}, Arc, OnceLock}};

static NET: OnceLock<Arc<Net>> = OnceLock::new();
thread_local! {
    static PEERS: RefCell<Vec<Peer>> = const { RefCell::new(vec![]) };
    static ME: RefCell<Option<(Retained<Delegate>, Retained<NSStatusItem>, Vec<Retained<AnyObject>>)>> = const { RefCell::new(None) };
    static DRAGS: Cell<isize> = const { Cell::new(0) };
}
pub fn net() -> Option<Arc<Net>> { NET.get().cloned() }
pub fn peers() -> Vec<Peer> { PEERS.with_borrow(|p| p.clone()) }
pub fn set_peers(p: Vec<Peer>) { PEERS.set(p) }
/// Tells everyone nearby about a new name.
pub fn rename() { if let Some(n) = net() { std::thread::spawn(move || n.advertise()); } }

/// The first question about someone new. It comes up out of nowhere, so a key you happened to be pressing can't answer it.
pub fn stranger(name: &str, code: &str, files: usize, size: i64) -> bool {
    let what = if files == 1 { "1 file".into() } else { format!("{files} files") };
    careful(&format!("{name} wants to throw {what} at you"), &format!("Code: {code}\n\n{} in all. Only catch if {name} is someone you know and sees the same code. That's only for the first time. After this, you get splatted first and asked after.", bytes(size)), &["Catch", "Duck"])
}
fn bytes(n: i64) -> Retained<NSString> { NSByteCountFormatter::stringFromByteCount_countStyle(n.max(0), NSByteCountFormatterCountStyle::File) }
/// What's in a splat, for its label and the board: every name if there's room, otherwise the first three and how many more.
pub fn told(names: &[String], files: usize, size: i64) -> (String, Vec<String>) {
    let z = bytes(size); let n = if files > names.len() || files > 4 { names.len().min(3) } else { files }; let mut lines: Vec<String> = names.iter().take(n).map(|n| crate::pile::shorten(n)).collect();
    lines.push(match files { 1 => format!("{z}. Want it?"), k if n > 0 && k > n => format!("and {} more, {z} in all. Want them?", k - n), k => format!("{k} files, {z}. Want them?") });
    (if files == 1 { "1 file".into() } else { format!("{files} files") }, lines)
}
struct Me;
impl Host for Me {
    fn name(&self) -> String { prefs::my_name() }
    fn inbox(&self) -> PathBuf { prefs::inbox() }
    fn paused(&self) -> bool { prefs::on("paused") }
    fn knows(&self, print: &str) -> bool { prefs::book("people").contains_key(print) }
    fn add(&self, print: &str, name: &str) { prefs::meet(print, name) }
    fn ask(&self, what: Option<(usize, i64)>, name: &str, code: &str) -> Receiver<bool> {
        let (tx, rx) = channel(); let (n, c) = (name.to_string(), code.to_string());
        on_main(move || { let _ = tx.send(match what {
            None => alert(&format!("Does {n} see {c}?"), "First throw only. If the same code is on their Mac, nobody is listening in between.", &["Yes, throw it", "No, cancel"]),
            Some((files, size)) => stranger(&n, &c, files, size),
        }); }); rx
    }
    /// Splat first, questions later: it's a surprise until they've scraped at it.
    fn offer(&self, o: Offer) -> Receiver<bool> {
        let (tx, rx) = channel(); on_main(move || {
            if let (Some(e), None) = (o.entry, prefs::seat(&o.from)) { prefs::sit(&o.from, e) }
            // A friend can change their name, but not quietly into someone else's.
            let who = match prefs::book("people").get(&o.from) { Some(b) if *b != o.name => format!("{} (was {b})", o.name), _ => o.name.clone() };
            let (label, lines) = told(&o.names, o.files, o.size); let n = o.name.clone();
            let answer = Box::new(move |yes| if tx.send(yes).is_err() && yes { mess::shoo(); alert("Too late!", &format!("{n} isn't waiting any more. Ask them to throw it again."), &["OK"]); });
            mess::tease(o.ammo.as_deref().and_then(Ammo::from).unwrap_or(Ammo::Snowball), o.power.clamp(0.1, 1.3), o.angle.clamp(-1., 1.), prefs::seat(&o.from).unwrap_or(Side::Ahead), &format!("{} splatted you!", o.name), mess::Gift { name: format!("From {who}"), lines, label, answer })
        }); rx
    }
    fn lost(&self, name: &str, here: bool) { let n = name.to_string(); on_main(move || { mess::shoo(); let why = if here { format!("Splat couldn't save it in {}. Check there's space, and that Splat may use that folder in System Settings → Privacy & Security → Files and Folders.", crate::mac::name(&prefs::inbox())) } else { "The connection dropped. Ask them to throw it again.".into() }; alert(&format!("{n}'s throw didn't land"), &why, &["OK"]); }) }
    fn status(&self, s: String) { sling::say(s) }
    fn caught(&self, c: Caught) { on_main(move || {
        if c.offered { return mess::deliver(c.files) }
        if let (Some(e), None) = (c.entry, prefs::seat(&c.from)) { prefs::sit(&c.from, e) } // they threw first, so now we know which side they're on too
        mess::hit(c.ammo.as_deref().and_then(Ammo::from).unwrap_or(Ammo::Snowball), c.power.clamp(0.1, 1.3), c.angle, prefs::seat(&c.from).unwrap_or(Side::Ahead), c.files, Some(&format!("{} splatted you!", c.name)))
    }) }
    fn peers(&self, p: Vec<Peer>) { on_main(move || set_peers(p)) }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SplatApp"]
    pub struct Delegate;
    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))] fn launched(&self, _n: &NSNotification) { self.start() }
        /// Opening Splat again (Spotlight, Applications) brings the slingshot up.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))] fn reopen(&self, _a: &NSApplication, _v: bool) -> bool { if let Some(a) = install::loose() { if !sling::is_open() { install::offer(a) } } else if !hello::is_open() { sling::present(vec![], false, true) } false }
    }
    unsafe impl NSMenuDelegate for Delegate { #[unsafe(method(menuNeedsUpdate:))] fn update(&self, m: &NSMenu) { self.fill(m) } }
    unsafe impl NSWindowDelegate for Delegate {}
    impl Delegate {
        /// Click opens the tray. Right-click (or control-click) opens the menu.
        #[unsafe(method(clicked:))] fn clicked(&self, _s: Option<&AnyObject>) {
            let right = app().currentEvent().is_some_and(|e| e.r#type() == NSEventType::RightMouseUp || e.modifierFlags().contains(NSEventModifierFlags::Control)); if !right { return sling::toggle() }
            let Some(i) = ME.with_borrow(|m| m.as_ref().map(|m| m.1.clone())) else { return }; let m = NSMenu::new(mtm()); m.setDelegate(Some(ProtocolObject::from_ref(self))); i.setMenu(Some(&m)); if let Some(b) = i.button(mtm()) { unsafe { b.performClick(None) } } i.setMenu(None);
        }
        #[unsafe(method(openTray:))] fn tray(&self, _s: Option<&AnyObject>) { sling::present(vec![], false, true) }
        #[unsafe(method(settings:))] fn settings(&self, _s: Option<&AnyObject>) { settings::open() }
        #[unsafe(method(pickAmmo:))] fn pick(&self, i: &NSMenuItem) { if let Some(a) = ALL.get(i.tag() as usize) { prefs::set_text("ammo", a.key()); play(Sound::Pop) } }
        #[unsafe(method(network:))] fn network(&self, _s: Option<&AnyObject>) { open_page("x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork") }
        #[unsafe(method(update:))] fn renew(&self, _s: Option<&AnyObject>) { update::restart() }
        #[unsafe(method(duck:))] fn duck(&self, _s: Option<&AnyObject>) { prefs::set_on("paused", !prefs::on("paused")) }
        #[unsafe(method(practice:))] fn practice(&self, _s: Option<&AnyObject>) { practice() }
        /// Right-click a file in Finder → Throw with Splat.
        #[unsafe(method(throwFiles:userData:error:))] fn service(&self, pb: &NSPasteboard, _d: Option<&NSString>, e: *mut *mut NSString) {
            let f = files_on(pb); if f.is_empty() { if !e.is_null() { unsafe { *e = Retained::autorelease_ptr(ns("Nothing to throw")) } } return } on_main(move || sling::present(f, false, true))
        }
        // Files can be dropped straight onto the icon.
        #[unsafe(method(draggingEntered:))] fn over(&self, _d: &AnyObject) -> NSDragOperation { glow(true); NSDragOperation::Copy }
        #[unsafe(method(draggingExited:))] fn left(&self, _d: Option<&AnyObject>) { glow(false) }
        #[unsafe(method(performDragOperation:))] fn dropped(&self, d: &ProtocolObject<dyn NSDraggingInfo>) -> bool { glow(false); let f = files_on(&d.draggingPasteboard()); let ok = !f.is_empty(); if ok { on_main(move || sling::present(f, false, true)) } ok }
    }
);
pub fn practice() { let f = std::env::temp_dir().join("invoice.txt"); if std::fs::write(&f, "You owe me one snowball.\n").is_ok() { sling::present(vec![f], true, true) } }
/// Starts looking for friends. The first time, this is what makes macOS ask about the local network.
pub fn look_around() {
    static ONCE: std::sync::Once = std::sync::Once::new(); let Some(n) = net() else { return };
    ONCE.call_once(|| { std::thread::spawn(move || if let Err(e) = n.start() { let e = e.to_string(); on_main(move || { alert("Splat can't look for friends", &e, &["OK"]); }) }); })
}
/// The menu, right where you clicked on the stall.
pub fn menu_at(e: &NSEvent, v: &NSView) { let Some(d) = ME.with_borrow(|m| m.as_ref().map(|m| m.0.clone())) else { return }; let m = NSMenu::new(mtm()); d.fill(&m); NSMenu::popUpContextMenu_withEvent_forView(&m, e, v) }
fn glow(on: bool) { ME.with_borrow(|m| if let Some(b) = m.as_ref().and_then(|m| m.1.button(mtm())) { b.highlight(on) }) }

impl Delegate {
    pub fn new() -> Retained<Delegate> { unsafe { msg_send![Delegate::alloc(mtm()), init] } }
    fn start(&self) {
        warm_up(); crate::stock::warm(); if let Some(a) = install::loose() { return install::offer(a) } app().setMainMenu(Some(&settings::menu_bar(self))); let dir = prefs::home();
        let me = match Identity::load(Some(&dir)) { Ok(i) => i, Err(e) => { alert("Splat couldn't start", &format!("It couldn't save its security key: {e}"), &["OK"]); return app().terminate(None) } };
        update::start();
        let n = Net::new(me, Arc::new(Me)); let _ = NET.set(n);
        let why = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent().and_then(|e| -> Option<Retained<NSAppleEventDescriptor>> { unsafe { msg_send![&e, paramDescriptorForKeyword: u32::from_be_bytes(*b"prdt")] } }).map(|d| d.enumCodeValue().to_be_bytes());
        let quiet = matches!(why.as_ref(), Some(b"lgit" | b"svit")); let moved = install::moved(); let hello = moved || (!quiet && hello::due());
        // macOS asks once about each of these. A newcomer gets the board first, which asks for one at a time.
        if !hello { look_around(); hello::ask_folder() }
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSSquareStatusItemLength); item.setAutosaveName(Some(&ns("Splat"))); // remembers where you drag it
        if let Some(b) = item.button(mtm()) {
            b.setImage(Some(&mark())); b.setToolTip(Some(&ns("Splat"))); unsafe { b.setTarget(Some(self)); b.setAction(Some(sel!(clicked:))) } b.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
            if let Some(w) = b.window() { w.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }])); w.setDelegate(Some(ProtocolObject::from_ref(self))) }
        }
        hotkey::FIRE.set(shortcut); hotkey::apply();
        // The slingshot comes out when the mouse rests on the notch, or a dragged file gets near it.
        DRAGS.set(dragged_board().changeCount()); let listen = |m, f: fn()| { let b = RcBlock::new(move |_: NonNull<NSEvent>| f()); NSEvent::addGlobalMonitorForEventsMatchingMask_handler(m, &b) };
        let ears = [listen(NSEventMask::LeftMouseDown, || DRAGS.set(dragged_board().changeCount())), listen(NSEventMask::LeftMouseDragged, dragging), listen(NSEventMask::MouseMoved, hover)];
        unsafe { app().setServicesProvider(Some(self)) } NSUpdateDynamicServices(); // or macOS may keep sending right-clicks to an older copy of Splat
        ME.set(Some((self.retain_me(), item, ears.into_iter().flatten().collect())));
        // Quiet when macOS starts it at login or for a right-click. Just moved in: it lands with a splat, which slides off before the board asks anything.
        if moved { install::eject(); mess::hit(Ammo::Tomato, 0.9, 0., Side::Ahead, vec![], Some("I'm in!")); after(2.3, mess::shoo); after(2.9, hello::open) } else if hello { hello::open() } else if !quiet { sling::present(vec![], false, true) }
    }
    fn retain_me(&self) -> Retained<Delegate> { use objc2::Message; self.retain() }
    fn fill(&self, m: &NSMenu) {
        m.removeAllItems(); let add = |t: &str, a: Option<objc2::runtime::Sel>, k: &str| { let i = unsafe { m.addItemWithTitle_action_keyEquivalent(&ns(t), a, &ns(k)) }; if a.is_some_and(|a| a != sel!(terminate:)) { unsafe { i.setTarget(Some(self)) } } i }; let line = || m.addItem(&NSMenuItem::separatorItem(mtm()));
        if let Some(v) = update::ready() { add(&format!("Restart to Get Splat {v}"), Some(sel!(update:)), ""); line() }
        let k = hotkey::shown(); add(&if k.is_empty() { "Open Slingshot".into() } else { format!("Open Slingshot   {k}") }, Some(sel!(openTray:)), ""); add("Practice Throw", Some(sel!(practice:)), ""); line();
        let now = Ammo::from(&prefs::text("ammo")).unwrap_or(Ammo::Snowball);
        for (n, a) in ALL.into_iter().enumerate() { let t = a.key(); let i = add(&(t[..1].to_uppercase() + &t[1..]), Some(sel!(pickAmmo:)), ""); i.setTag(n as isize); i.setState(if a == now { NSControlStateValueOn } else { NSControlStateValueOff }); i.setImage(Some(&image(&pic(&a.toy(8., 0)), 22., 22.))) }
        line(); let p: Vec<_> = peers().into_iter().map(|p| p.name).collect(); if crate::bonjour::blocked() { add("Allow Splat to See Friends…", Some(sel!(network:)), ""); } else { add(&if p.is_empty() { "No friends with Splat nearby".into() } else { format!("Nearby: {}", p.join(", ")) }, None, ""); }
        add("Duck Everything", Some(sel!(duck:)), "").setState(if prefs::on("paused") { NSControlStateValueOn } else { NSControlStateValueOff }); add("Settings…", Some(sel!(settings:)), ","); line();
        add("Quit Splat", Some(sel!(terminate:)), "q");
    }
}
/// From any app: load what's selected in Finder and go straight to aiming, or open the empty tray.
fn shortcut() { if sling::is_busy() { return } if sling::is_open() { return sling::fold() } hotkey::selection(|f| sling::present(f, false, true)) }
fn dragged_board() -> Retained<NSPasteboard> { NSPasteboard::pasteboardWithName(unsafe { NSPasteboardNameDrag }) }
fn dragging() {
    if sling::is_open() || hello::is_open() || !prefs::on("dragTrigger") { return } let b = dragged_board(); if b.changeCount() == DRAGS.get() || !b.types().is_some_and(|t| t.iter().any(|t| *t == *unsafe { NSPasteboardTypeFileURL })) { return }
    let Some(s) = screen() else { return }; let n = notch(&s); if gap(pointer(), pt(mid(n).x, n.origin.y + n.size.height)) < 230. { sling::present(vec![], false, false) }
}
/// Runs on every mouse move, so it only compares numbers. It has to stay there for a moment: passing by doesn't count.
pub fn hover() {
    thread_local! { static DOORS: RefCell<(f64, Vec<CGRect>)> = const { RefCell::new((-9., vec![])) }; static KNOCKED: Cell<bool> = const { Cell::new(false) }; }
    let inside = || { let p = pointer(); DOORS.with_borrow_mut(|d| { if now() - d.0 > 3. { *d = (now(), NSScreen::screens(mtm()).iter().map(|s| { let (n, bare) = (notch(&s), s.safeAreaInsets().top < 1.); let h = if bare { 4. } else { n.size.height }; rect(n.origin.x, n.origin.y + n.size.height - h, n.size.width, h + 2.) }).collect()) } d.1.iter().any(|r| holds(*r, p)) }) };
    if KNOCKED.get() || !inside() || sling::is_open() || hello::is_open() || NSEvent::pressedMouseButtons() != 0 || !prefs::on("notchTrigger") { return }
    KNOCKED.set(true); after(0.12, move || { KNOCKED.set(false); if inside() && !sling::is_open() { sling::present(vec![], false, false) } });
}
/// The Splat mark for the menu bar.
fn mark() -> Retained<NSImage> {
    let i = image(&draw(18., 18., 2., |c| {
        CGContext::set_gray_fill_color(Some(c), 0., 1.); let (o, r) = (pt(9., 9.4), 7.6); let ball = |x: f64, y: f64, q: f64| CGContext::fill_ellipse_in_rect(Some(c), rect(o.x + (x - q) * r, o.y + (y - q) * r, 2. * q * r, 2. * q * r));
        for (x, y, q) in [(0., 0.10, 0.76), (-0.74, 0.46, 0.27), (0.66, 0.62, 0.31), (0.86, 0.02, 0.23), (-0.84, -0.08, 0.25), (-0.12, 0.82, 0.25)] { ball(x, y, q) }
        for (x, y, q) in [(-0.48, -0.86, 0.135), (0.02, -1.08, 0.16), (0.50, -0.74, 0.125)] { CGContext::fill_rect(Some(c), rect(o.x + (x - q * 0.86) * r, o.y + y * r, q * 1.72 * r, (0.1 - y) * r)); ball(x, y, q) }
    }), 18., 18.); i.setTemplate(true); i
}
pub fn run() { let a = app(); a.setActivationPolicy(NSApplicationActivationPolicy::Accessory); let d = Delegate::new(); a.setDelegate(Some(ProtocolObject::from_ref(&*d))); a.run() }
