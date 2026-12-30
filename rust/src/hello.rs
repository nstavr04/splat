//! The first time: a board drops out of the notch, says what Splat needs, and has macOS ask for one thing at a time.
use crate::{app, art::{LEAF, PEN, RED, SUN}, bonjour, ink::{self, ink, Image, Ink, Piece, P}, mac::*, prefs, sound::Sound};
use objc2::{define_class, msg_send, rc::Retained, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_graphics::CGContext;
use objc2_foundation::NSObjectProtocol;
use objc2_quartz_core::*;
use std::{cell::{Cell, RefCell}, sync::atomic::{AtomicU8, Ordering::Relaxed}};

const W: f64 = 440.;
const H: f64 = 340.;
/// The top of the board. Above it are the two ropes, up into the notch.
const TOP: f64 = 280.;
const GO: (f32, f32, f32, f32) = (120., 26., 320., 72.);
const ROWS: [f64; 2] = [172., 114.];
/// How long macOS gets for its question about friends before we carry on.
const WAIT: f64 = 30.;

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Box4 { Todo, Asking, Yes, No, /** No network to ask about. */ Later }
#[derive(Clone, Copy, PartialEq)] enum Stage { Hi, Friends, Files, Done }
struct Hello { panel: Retained<NSPanel>, l: Retained<CALayer>, drop: Spring, _beat: Beat, last: f64, stage: Stage, since: f64, rows: [Box4; 2], looked: f64, leaving: Option<f64> }
thread_local! { static HELLO: RefCell<Option<Hello>> = const { RefCell::new(None) }; /** Checks answer for macOS here. */ pub static FAKE: Cell<[Option<bool>; 2]> = const { Cell::new([None; 2]) }; }
/// What macOS said about the folder: 0 not yet, 1 yes, 2 no.
static FOLDER: AtomicU8 = AtomicU8::new(0);

fn friends() -> Option<bool> { if testing() { return FAKE.get()[0] } if bonjour::seen() { Some(true) } else if bonjour::blocked() { Some(false) } else { None } }
fn folder() -> Option<bool> { if testing() { return FAKE.get()[1] } match FOLDER.load(Relaxed) { 1 => Some(true), 2 => Some(false), _ => None } }
/// Looking inside is what makes macOS ask. It waits for the answer.
pub fn ask_folder() { if testing() { return } std::thread::spawn(|| FOLDER.store(if std::fs::read_dir(prefs::inbox()).is_ok() { 1 } else { 2 }, Relaxed)); }

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "SplatHello"]
    struct Board;
    unsafe impl NSObjectProtocol for Board {}
    impl Board {
        #[unsafe(method(acceptsFirstMouse:))] fn first_mouse(&self, _e: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(mouseDown:))] fn mouse_down(&self, e: &NSEvent) { click(e.locationInWindow()) }
    }
);
fn click(p: objc2_core_foundation::CGPoint) {
    let Some((stage, rows)) = HELLO.with_borrow(|h| h.as_ref().filter(|h| h.leaving.is_none()).map(|h| (h.stage, h.rows))) else { return }; let (x, y) = (p.x as f32, p.y as f32);
    if gap(p, pt(W - 36., TOP - 26.)) < 18. { return leave() }
    if let Some(i) = (0..2).find(|i| rows[*i] == Box4::No && (p.y - ROWS[*i]).abs() < 26.) { play(Sound::Pop); return if !testing() { open_page(["x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork", "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders"][i]) } }
    if x < GO.0 || x > GO.2 || y < GO.1 || y > GO.3 { return }
    match stage { Stage::Hi => { play(Sound::Pop); app::look_around(); step(Stage::Friends) } Stage::Done => { leave(); after(0.35, app::practice) } _ => {} }
}
fn step(s: Stage) { HELLO.with_borrow_mut(|h| if let Some(h) = h { h.stage = s; h.since = now(); match s { Stage::Friends => h.rows[0] = Box4::Asking, Stage::Files => h.rows[1] = Box4::Asking, _ => {} } h.paint() }) }
/// Back up into the notch. Whatever wasn't asked yet gets asked now, without the board.
fn leave() {
    let Some(s) = HELLO.with_borrow_mut(|h| h.as_mut().map(|h| { h.leaving = Some(now()); h.stage })) else { return }; play(Sound::Pop); if testing() { return } prefs::set_on("welcomed", true);
    if s == Stage::Hi { app::look_around() } if matches!(s, Stage::Hi | Stage::Friends) { ask_folder() }
}
/// Only for someone who hasn't seen it and hasn't used Splat before.
pub fn due() -> bool { !prefs::on("welcomed") && prefs::book("people").is_empty() }
pub fn is_open() -> bool { HELLO.with_borrow(|h| h.is_some()) }
pub fn open() {
    let Some(s) = screen() else { return }; if is_open() { return } let (f, n) = (s.frame(), notch(&s)); let at = rect(mid(n).x - W / 2., f.origin.y + f.size.height - H, W, H);
    let w = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(mtm()), at, NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel, NSBackingStoreType::Buffered, false);
    w.setOpaque(false); w.setBackgroundColor(Some(&NSColor::clearColor())); w.setHasShadow(false); unsafe { w.setReleasedWhenClosed(false) } w.setHidesOnDeactivate(false);
    w.setLevel(if testing() { 101 } else { NSFloatingWindowLevel }); // low, so macOS's questions come up in front of it
    w.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Stationary);
    let v: Retained<Board> = unsafe { msg_send![Board::alloc(mtm()), initWithFrame: rect(0., 0., W, H)] }; v.setWantsLayer(true); w.setContentView(Some(&v)); let l = sprite(&v.layer().unwrap(), None, W, H); let t = now();
    let h = Hello { panel: w.clone(), l, drop: Spring::at(1.), _beat: frames(beat), last: t, stage: Stage::Hi, since: t, rows: [Box4::Todo; 2], looked: t, leaving: None }; h.paint(); still(|| place(&h.l, pt(W / 2., H * 1.5), 1., 1., 0.)); HELLO.set(Some(h)); w.orderFrontRegardless(); play(Sound::Boing);
    if crate::checks::arg("--into").is_some() && !testing() { after(1.5, || press(220., 48.)); for i in 0..12 { after(1. + i as f64, move || println!("{i}: {:?}", state())) } } // the real thing, clicked for you: `--moved --into DIR`
}
fn beat() {
    let t = now(); let mut next = None;
    let gone = HELLO.with_borrow_mut(|h| { let Some(h) = h else { return false }; MOVED.set(true); let dt = (t - h.last).min(0.04); h.last = t;
        if h.leaving.is_some() { h.drop.to(1.05, 260., 30., dt) } else { h.drop.to(0., 170., if lively() > 0. { 15. } else { 30. }, dt) }
        still(|| place(&h.l, pt(W / 2., H / 2. + H * h.drop.x.max(-0.03)), 1., 1., 0.)); if let Some(l) = h.leaving { return t - l > 0.4 }
        let (was, held) = (h.rows, t - h.since);
        match h.stage {
            // A no can also mean macOS is still asking, so it only counts once there's been time to answer.
            Stage::Friends => { match friends() { Some(true) => h.rows[0] = Box4::Yes, Some(false) if held > WAIT => h.rows[0] = Box4::No, None if held > WAIT => h.rows[0] = Box4::Later, _ => {} } if h.rows[0] != Box4::Asking && held > 0.7 { next = Some(Stage::Files) } }
            Stage::Files => if held > 0.7 { if let Some(y) = folder() { h.rows[1] = if y { Box4::Yes } else { Box4::No }; next = Some(Stage::Done) } }, _ => {}
        }
        // Changed your mind in System Settings? The tick turns up by itself.
        if matches!(h.rows[0], Box4::No | Box4::Later) && friends() == Some(true) { h.rows[0] = Box4::Yes }
        if h.stage == Stage::Done && h.rows[1] == Box4::No { if folder() == Some(true) { h.rows[1] = Box4::Yes } else if t - h.looked > 2. { h.looked = t; ask_folder() } }
        if h.rows != was { if h.rows.iter().zip(&was).any(|(a, b)| a != b && *a == Box4::Yes) { play(Sound::Pop) } h.paint() } false
    });
    if gone { if let Some(h) = HELLO.take() { h.panel.orderOut(None) } return }
    if let Some(s) = next { step(s); match s { Stage::Files => ask_folder(), Stage::Done => { if !testing() { prefs::set_on("welcomed", true) } play(Sound::Tada) } _ => {} } }
}
impl Hello {
    fn paint(&self) {
        let mut o = Image::new((W * 2.) as usize, (H * 2.) as usize); let (w, top) = (W as f32, TOP as f32);
        for x in [w / 2. - 62., w / 2. + 62.] { o.ink(&ink::line(&[(x, top - 14.), (x, H as f32 + 10.)], 6.), &ink(0xE2B071, PEN * 0.8), 2., false) }
        o.ink(&[Piece::Rect((10., 8.), (w - 10., top), 12.)], &Ink { wob: 2., wave: 40., ..ink(0xFFFFFF, PEN) }, 2., false); for x in [w / 2. - 62., w / 2. + 62.] { o.ink(&[ink::ball(x, top - 13., 5.)], &ink(SUN, 3.2), 2., false) }
        let mut write = |s: &str, size: f32, x: f32, y: f32, pen: f32| if let Some((v, long)) = ink::letters(s, size, 0.) { let v: Vec<Vec<P>> = v.iter().map(|m| m.iter().map(|p| (p.0 + x - long / 2., p.1 + y - size / 2.)).collect()).collect(); o.pen(&v.iter().map(|v| &v[..]).collect::<Vec<_>>(), pen, ink::LINE, 2., 0.) };
        write(match self.stage { Stage::Done if self.rows == [Box4::Yes; 2] => "ALL SET!", Stage::Done => "NEARLY!", _ => "HI! I LIVE UP HERE" }, 19., w / 2., 228., 4.);
        let go = match self.stage { Stage::Hi => Some("LET'S GO"), Stage::Done => Some("THROW ONE!"), _ => None };
        if let Some(s) = go { o.ink(&[Piece::Rect((GO.0, GO.1), (GO.2, GO.3), 10.)], &Ink { seed: 3., ..ink(LEAF, PEN) }, 2., false); let mut v = ink::letters(s, 18., 0.).unwrap(); for p in v.0.iter_mut().flatten() { p.0 += (GO.0 + GO.2 - v.1) / 2.; p.1 += (GO.1 + GO.3 - 18.) / 2. } o.pen(&v.0.iter().map(|v| &v[..]).collect::<Vec<_>>(), 4., ink::LINE, 2., 0.) }
        let (x, y) = (w - 36., top - 26.); o.pen(&[&[(x - 6., y - 6.), (x + 6., y + 6.)], &[(x - 6., y + 6.), (x + 6., y - 6.)]], 3.6, ink::LINE, 2., 0.);
        for (i, r) in self.rows.iter().enumerate() {
            let y = ROWS[i] as f32; o.ink(&[Piece::Rect((36., y - 16.), (68., y + 16.), 7.)], &Ink { seed: i as f32 + 1., ..ink(if *r == Box4::Asking { SUN } else { 0xFFFFFF }, 3.6) }, 2., false);
            match r { Box4::Yes => o.pen(&[&[(42., y + 1.), (50., y - 8.)], &[(50., y - 8.), (70., y + 20.)]], 6.5, LEAF, 2., 0.), Box4::No => o.pen(&[&[(44., y - 8.), (60., y + 8.)], &[(44., y + 8.), (60., y - 8.)]], 5.5, RED, 2., 0.), _ => {} }
        }
        let inbox = name(&prefs::inbox()); let inbox = if testing() { "Downloads".into() } else { crate::pile::shorten(&inbox) };
        let o = pic(&o); let i = draw(W, H, 2., |c| {
            CGContext::draw_image(Some(c), rect(0., 0., W, H), Some(&o)); let black = color(ink::LINE, 1.); let left = |s: &str, y: f64, z: f64| { let a = words(s, &font(z), &black); a.drawAtPoint(pt(84., y - a.size().height / 2.)) };
            for (i, r) in self.rows.iter().enumerate() {
                left(&if i == 0 { "See friends nearby".into() } else { format!("Put catches in {inbox}") }, ROWS[i] + 11., 17.);
                left(match r { Box4::Asking => "macOS is asking. Click Allow.", Box4::No => "macOS said no. Click here to change it.", Box4::Later => "Turn on Wi-Fi and I'll look again.", _ if i == 0 => "So you can throw at each other.", _ => "Only the ones you say yes to." }, ROWS[i] - 11., 13.)
            }
        }); still(|| show(&self.l, Some(&i)))
    }
}
/// For the checks.
pub fn press(x: f64, y: f64) { click(pt(x, y)) }
pub fn state() -> Option<[Box4; 2]> { HELLO.with_borrow(|h| h.as_ref().map(|h| h.rows)) }
