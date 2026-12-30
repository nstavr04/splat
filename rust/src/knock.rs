//! You've scraped at a splat and there's something in it: a board pops up where you were scraping. Nothing is sent until you say so.
use crate::{art::{LEAF, PEN, RED}, ink::{self, ink, Image, Ink, Piece, P}, mac::*, sling, sound::Sound};
use objc2::{define_class, msg_send, rc::Retained, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::*;
use objc2_core_graphics::CGContext;
use objc2_quartz_core::*;
use std::cell::RefCell;

const W: f64 = 372.;
/// One line's worth, and what each line after that adds.
const H: f64 = 152.;
const LINE: f64 = 21.;
/// No answer for this long counts as ducking.
const WAIT: f64 = 60.;
const CATCH: (f32, f32) = (30., 178.);
const DUCK: (f32, f32) = (194., 342.);
const KEYS: (f32, f32) = (24., 68.);
type Answer = Box<dyn FnOnce(bool)>;
struct Knock { panel: Retained<NSPanel>, h: f64, l: Retained<CALayer>, size: Spring, beat: Option<Beat>, born: f64, last: f64, answer: Option<Answer>, leaving: Option<f64> }
thread_local!(static KNOCK: RefCell<Option<Knock>> = const { RefCell::new(None) });

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "SplatDoor"]
    struct Door;
    impl Door {
        #[unsafe(method(acceptsFirstMouse:))] fn first_mouse(&self, _e: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(mouseDown:))] fn mouse_down(&self, e: &NSEvent) {
            let p = e.locationInWindow(); let (x, y) = (p.x as f32, p.y as f32); if y < KEYS.0 || y > KEYS.1 || KNOCK.with_borrow(|k| k.as_ref().is_none_or(|k| now() - k.born < 0.3)) { return } // not a click that was already on its way
            if x >= CATCH.0 && x <= CATCH.1 { answer(true) } else if x >= DUCK.0 && x <= DUCK.1 { answer(false) }
        }
    }
);
fn board(name: &str, lines: &[String], h: f64) -> Pic {
    let mut o = Image::new((W * 2.) as usize, (h * 2.) as usize); let w = W as f32;
    o.ink(&[Piece::Rect((10., 8.), (w - 10., h as f32 - 10.), 12.)], &Ink { wob: 2., wave: 40., ..ink(0xFFFFFF, PEN) }, 2., false);
    for (s, k, c) in [("CATCH", CATCH, LEAF), ("DUCK", DUCK, RED)] {
        o.ink(&[Piece::Rect((k.0, KEYS.0), (k.1, KEYS.1), 10.)], &Ink { seed: k.0, ..ink(c, PEN) }, 2., false);
        if let Some((v, long)) = ink::letters(s, 19., 0.) { let v: Vec<Vec<P>> = v.iter().map(|m| m.iter().map(|p| (p.0 + (k.0 + k.1 - long) / 2., p.1 + (KEYS.0 + KEYS.1 - 19.) / 2.)).collect()).collect(); o.pen(&v.iter().map(|v| &v[..]).collect::<Vec<_>>(), 4., ink::LINE, 2., 0.) }
    }
    let o = pic(&o); draw(W, h, 2., |c| { CGContext::draw_image(Some(c), rect(0., 0., W, h), Some(&o)); let l = color(ink::LINE, 1.); put_words(name, pt(W / 2., h - 36.), if name.chars().count() > 22 { 16. } else { 21. }, &l); for (i, s) in lines.iter().enumerate() { put_words(s, pt(W / 2., h - 64. - LINE * i as f64), if i + 1 < lines.len() { 15. } else { 13. }, &l) } })
}
/// Says who it is and what they've got, the names first, and passes on the answer. `at` is the middle of it, on the screen.
pub fn ask(name: &str, lines: &[String], at: CGPoint, then: impl FnOnce(bool) + 'static) {
    let Some(s) = screen() else { return then(false) }; if KNOCK.with_borrow(|k| k.as_ref().is_some_and(|k| k.answer.is_some())) { return then(false) } close(); if !sling::is_busy() { sling::fold() }
    let h = H + LINE * (lines.len().max(1) - 1) as f64; let f = s.frame(); let at = rect((at.x - W / 2.).clamp(f.origin.x, f.origin.x + f.size.width - W), (at.y - h / 2.).clamp(f.origin.y, f.origin.y + f.size.height - h), W, h);
    let w = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(mtm()), at, NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel, NSBackingStoreType::Buffered, false);
    w.setOpaque(false); w.setBackgroundColor(Some(&NSColor::clearColor())); w.setHasShadow(false); unsafe { w.setReleasedWhenClosed(false) } w.setHidesOnDeactivate(false); w.setLevel(NSScreenSaverWindowLevel);
    w.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Stationary);
    let v: Retained<Door> = unsafe { msg_send![Door::alloc(mtm()), initWithFrame: rect(0., 0., W, h)] }; v.setWantsLayer(true); w.setContentView(Some(&v)); let l = sprite(&v.layer().unwrap(), Some(&board(name, lines, h)), W, h); let t = now();
    let k = Knock { panel: w.clone(), h, l, size: Spring::at(0.4), beat: Some(frames(beat)), born: t, last: t, answer: Some(Box::new(then)), leaving: None }; still(|| place(&k.l, pt(W / 2., k.h / 2.), 0.4, 0.4, 0.)); KNOCK.set(Some(k)); w.orderFrontRegardless(); play(Sound::Boing);
}
fn answer(yes: bool) {
    let a = KNOCK.with_borrow_mut(|k| k.as_mut().and_then(|k| { let a = k.answer.take(); if a.is_some() { k.leaving = Some(now()) } a })); if let Some(a) = a { play(Sound::Pop); a(yes) }
}
fn beat() {
    let t = now(); let (late, gone) = KNOCK.with_borrow_mut(|k| k.as_mut().map_or((false, false), |k| {
        MOVED.set(true); let dt = (t - k.last).min(0.04); k.last = t; if k.leaving.is_some() { k.size.to(0., 420., 34., dt) } else { k.size.to(0.94, 380., 19., dt) }
        still(|| { let z = k.size.x.clamp(0., 1.03); place(&k.l, pt(W / 2., k.h / 2.), z, z, 0.) }); (k.answer.is_some() && t - k.born > WAIT, k.leaving.is_some_and(|l| t - l > 0.25))
    })); if late { answer(false) } if gone { close() }
}
fn close() { if let Some(mut k) = KNOCK.take() { k.beat = None; k.panel.orderOut(None) } }
/// For the checks: the window, and where its two buttons are.
pub fn door() -> Option<(Retained<NSPanel>, CGPoint, CGPoint)> { KNOCK.with_borrow(|k| k.as_ref().map(|k| (k.panel.clone(), pt(104., 46.), pt(268., 46.)))) }
