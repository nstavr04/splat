//! The slingshot. It lives in the camera notch: a little market stall drops out of it with the ammo on its shelf,
//! and the two arms slide further out as you pull. It moves as smoothly as the screen can; only the drawings themselves change a few times a second, like a cartoon's. On a screen without a notch it comes out of the top edge instead.
use crate::{app, art::{self, Ammo, ALL}, ink::{self, P}, mac::*, mess, net::{self, Outcome, Peer, Shot, Side}, parcel, pile, prefs, signs::*, sound::Sound, stock::Art};
use objc2::{define_class, msg_send, rc::Retained, runtime::{AnyObject, ProtocolObject}, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::*;
use objc2_core_graphics::{CGContext, CGMutablePath};
use objc2_foundation::*;
use objc2_quartz_core::*;
use std::{cell::{Cell, RefCell}, path::PathBuf};

/// Power 1 is a full pull. You can go well past it, for as long as the rubber holds.
const FULL_PULL: f64 = 270.;
const LIMIT: f64 = 1.6;
const MIN_POWER: f64 = 0.3;
const PATIENCE: f64 = 1.8;
/// Half the stall's width, shelf and all, and how far down it comes.
const HALF: f64 = 156.;
const DROP: f64 = 200.;
/// How often it moves when nothing's happening. Otherwise it's with every picture the screen shows.
const CALM: f64 = 30.;
/// How far the arms slide out of the notch for a real throw. Tucked away they're this far the other way.
const REACH: f64 = 210.;
const TUCKED: f64 = -0.5;

#[derive(Clone)]
pub enum Target { Friend(Peer), AirDrop /* no Splat on their Mac: normal AirDrop, no mess */, Me /* practice */, Home /* Applications: Splat throws itself in */ }
impl Target {
    fn seat(&self) -> Option<&str> { match self { Target::Friend(p) => Some(&p.id), Target::AirDrop => None, Target::Me => Some("me"), Target::Home => None } }
    fn side(&self) -> Side { self.seat().and_then(prefs::seat).unwrap_or(Side::Ahead) }
    pub fn name(&self) -> &str { match self { Target::Friend(p) => &p.name, Target::AirDrop => "AirDrop it", Target::Me => "Yourself", Target::Home => "Applications" } }
    fn key(&self) -> String { format!("to:{}", self.seat().unwrap_or("airdrop")) }
    /// A round street sign: their initial, or for AirDrop its waves.
    fn disc(&self) -> Pic {
        let rim = match self { Target::AirDrop => art::BLUE, Target::Me | Target::Home => art::SUN, Target::Friend(p) => [art::RED, art::LEAF, 0xFF9E55, 0x9A7BE0][p.id.bytes().map(usize::from).sum::<usize>() % 4] }; let mut o = art::sign(rim, 0xFFFFFF);
        let s = match self { Target::AirDrop => { let v: Vec<Vec<P>> = [10f32, 19., 28.].iter().map(|r| (0..7).map(|i| { let a = (i as f32 - 3.) * 0.27; (60. + r * a.sin(), 47. + r * a.cos()) }).collect()).chain([vec![(60., 46.)]]).collect(); o.pen(&v.iter().map(|v| &v[..]).collect::<Vec<_>>(), 5., ink::LINE, 2., 0.); return pic(&o) }
            Target::Home => { art::folder(&mut o); return pic(&o) }
            Target::Me => "ME".into(), Target::Friend(p) => p.name.chars().take(1).collect::<String>() };
        let k = if s.len() == 2 { 25. } else { 36. }; if let Some((v, w)) = ink::letters(&s, k, 0.) { let v: Vec<Vec<P>> = v.iter().map(|m| m.iter().map(|p| (p.0 + 60. - w / 2., p.1 + 60. - k / 2.)).collect()).collect(); o.pen(&v.iter().map(|v| &v[..]).collect::<Vec<_>>(), 5.4, ink::LINE, 2., 0.); return pic(&o) }
        let d = pic(&o); draw(120., 120., 2., |c| { CGContext::draw_image(Some(c), rect(0., 0., 120., 120.), Some(&d)); put_words(&s.to_uppercase(), pt(60., 61.), 42., &color(ink::LINE, 1.)) })
    }
}

/// What has to happen once the slingshot has let go of its own state: these can open other windows and wait there.
pub enum Act { None, Hide, Quit, Pick, Settings, Throw(Target), Flop(&'static str, f64) }

// MARK: The view. It only passes on what the hand does.
define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "SplatStage"]
    pub struct Stage;
    impl Stage {
        #[unsafe(method(acceptsFirstResponder))] fn first(&self) -> bool { true }
        #[unsafe(method(acceptsFirstMouse:))] fn first_mouse(&self, _e: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(hitTest:))] fn hit_test(&self, _p: CGPoint) -> *mut NSView { let v: &NSView = self; v as *const NSView as *mut NSView } // the glass never takes a click itself
        #[unsafe(method(mouseDown:))] fn mouse_down(&self, e: &NSEvent) { let p = e.locationInWindow(); act(|s| s.down(p)) }
        /// The same menu as the icon in the menu bar, which macOS hides when there's no room.
        #[unsafe(method(rightMouseDown:))] fn right_down(&self, e: &NSEvent) { if with(|s| { s.picking = s.phase == Phase::Idle; s.picking }) != Some(true) { return } app::menu_at(e, self); with(|s| { s.picking = false; s.near = now() }); }
        #[unsafe(method(mouseDragged:))] fn mouse_dragged(&self, e: &NSEvent) { let p = e.locationInWindow(); act(|s| { s.drag(p); Act::None }) }
        #[unsafe(method(mouseUp:))] fn mouse_up(&self, _e: &NSEvent) { act(|s| { s.pressing = false; s.up() }) }
        #[unsafe(method(keyDown:))] fn key_down(&self, e: &NSEvent) { let (k, c) = (e.keyCode(), e.characters().map(|c| c.to_string()).unwrap_or_default()); act(|s| s.key(k, &c)) }
        #[unsafe(method(draggingEntered:))] fn drag_in(&self, _d: &AnyObject) -> NSDragOperation { let ok = with(|s| { s.hovering = s.phase == Phase::Idle; s.hovering }).unwrap_or(false); if ok { NSDragOperation::Copy } else { NSDragOperation::None } }
        /// Dropping on something on the shelf picks that ammo on the way in.
        #[unsafe(method(draggingUpdated:))] fn drag_on(&self, d: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            let p = d.draggingLocation(); with(|s| { if !s.hovering { return NSDragOperation::None } if let Some(i) = s.goods_at(p) { if ALL[i] != s.ammo { s.choose(i) } } NSDragOperation::Copy }).unwrap_or(NSDragOperation::None)
        }
        #[unsafe(method(draggingExited:))] fn drag_out(&self, _d: Option<&AnyObject>) { with(|s| s.hovering = false); }
        #[unsafe(method(performDragOperation:))] fn dropped(&self, d: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            let f = files_on(&d.draggingPasteboard()); with(|s| { s.hovering = false; if s.phase != Phase::Idle || f.is_empty() { return false } s.add(&f, false); s.panel.makeKeyAndOrderFront(None); true }).unwrap_or(false)
        }
    }
);
define_class!(
    #[unsafe(super(NSPanel, NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "SplatPanel"]
    pub struct KeyPanel;
    impl KeyPanel { #[unsafe(method(canBecomeKeyWindow))] fn key(&self) -> bool { true } }
);

/// A rubber band with a black line round it.
struct Band([Retained<CAShapeLayer>; 2]);
impl Band {
    fn new(on: &CALayer) -> Band { Band([ink::LINE, art::RED].map(|c| { let l = CAShapeLayer::new(); l.setStrokeColor(Some(&color(c, 1.).CGColor())); l.setFillColor(None); l.setLineCap(unsafe { kCALineCapRound }); on.addSublayer(&l); l })) }
    fn set(&self, a: CGPoint, b: CGPoint, w: f64) { for (l, t) in self.0.iter().zip([w + 4., (w - 4.).max(1.6)]) { let p = CGMutablePath::new(); unsafe { CGMutablePath::move_to_point(Some(&p), std::ptr::null(), a.x, a.y); CGMutablePath::add_line_to_point(Some(&p), std::ptr::null(), b.x, b.y) } l.setPath(Some(&p)); l.setLineWidth(t) } }
    fn hide(&self, h: bool) { for l in &self.0 { l.setHidden(h) } }
}
/// Something small that flies off: a puff of dust or a bead of sweat, redrawn twelve times a second.
struct Spark { l: Retained<CALayer>, born: f64, puff: bool, at: CGPoint, v: CGPoint, size: f64 }
/// A drawing on springs.
struct Toy { l: Retained<CALayer>, x: Spring, y: Spring, s: Spring, tilt: Spring, seed: f64 }
impl Toy {
    fn new(l: Retained<CALayer>, at: CGPoint) -> Toy { Toy { l, x: Spring::at(at.x), y: Spring::at(at.y), s: Spring::at(0.2), tilt: Spring::default(), seed: fastrand::f64() * 6. } }
    fn tick(&mut self, at: CGPoint, size: f64, sway: f64, lean: f64, dt: f64, t: f64) {
        let l = lively(); let (k, d) = if l > 0. { (230., 14.) } else { (400., 40.) };
        self.x.to(at.x, k, d, dt); self.y.to(at.y + l * (t * 1.6 + self.seed).sin() * sway, k, d, dt); self.s.to(size, k * 1.3, d, dt); self.tilt.to(-self.x.v * 0.0006, 160., 9., dt);
        let j = (self.s.v * 0.05).clamp(-0.2, 0.2) * l; place(&self.l, pt(self.x.x, self.y.x), self.s.x * (1. + j), self.s.x * (1. - j), lean + self.tilt.x + l * (t * 1.1 + self.seed).sin() * 0.03);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase { Idle, Pulling, Flying, Flopping, Result }
pub struct Sling {
    pub panel: Retained<KeyPanel>, id: u64, beat: Option<Beat>, pub size: CGSize, mouth: CGPoint /* top middle, inside the notch */, hang: f64, solid: bool,
    pub phase: Phase, pub files: Vec<PathBuf>, pub ammo: Ammo, practice: bool, /** What's in it is Splat itself, on its way to Applications. */ moving_in: bool, /** Friends are showing. */ pub full: bool, pub targets: Vec<Target>, pub fixed: bool, message: String,
    /// How far the arms are out, and how open the stall is.
    out: Spring, goal: f64, open: Spring, pop: Spring, closing: Option<f64>, visited: bool, near: f64,
    pull: [Spring; 2], lean: Spring, jelly: Spring, lift: [Spring; 2],
    hovering: bool, pressing: bool, /** The window for choosing files is up. */ picking: bool, grabbed: CGPoint, moving: Option<usize>, moved: CGPoint,
    t0: f64, noted: f64, busy: f64, last: f64, from: CGPoint, to: CGPoint, step: i32, strain: Option<f64>, snapped: bool, seen: CGPoint, stirred: f64,
    bits: Bits, dim: Retained<NSView>, shade: f64, top: Retained<NSView>, tray: Retained<CALayer>, back: Band, front: Band, arms: [Retained<CALayer>; 2], ball: Retained<CALayer>, balls: Vec<Pic>, takes: Vec<Vec<Pic>>, puffs: Vec<Pic>, bead: Pic, sparks: Vec<Spark>, wet: f64, patch: Retained<CALayer>, count: Retained<CALayer>, counted: usize, dots: Vec<Retained<CALayer>>, blob: Toy, toys: Vec<Toy>, discs: Vec<(String, Toy)>,
}
thread_local! {
    static SLING: RefCell<Option<Sling>> = const { RefCell::new(None) };
    /// Files from a throw that went wrong, so the next open still has them.
    static KEPT: RefCell<Option<(Vec<PathBuf>, f64)>> = const { RefCell::new(None) };
    static COUNT: Cell<u64> = const { Cell::new(0) };
}
pub fn with<R>(f: impl FnOnce(&mut Sling) -> R) -> Option<R> { SLING.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f)) }
fn act(f: impl FnOnce(&mut Sling) -> Act) {
    match with(f).unwrap_or(Act::None) {
        Act::None => {} Act::Hide => hide(), Act::Quit => crate::mac::app().terminate(None), Act::Settings => { play(Sound::Pop); crate::settings::open() }
        // It stays out while you're looking for a file, and the clicks go to that window.
        Act::Pick => { with(|s| s.picking = true); let f = choose(false, None, "Load"); with(|s| { s.picking = false; s.near = now() }); if is_open() || !f.is_empty() { present(f, false, true) } }
        Act::Throw(t) => throw(t), Act::Flop(why, power) => {
            let Some((a, f, practice)) = with(|s| (s.ammo, s.files.clone(), s.practice)) else { return };
            if !practice { KEPT.set(Some((f, now()))) } hide(); mess::hit(a, power, 0., Side::Ahead, vec![], Some(why)); after(0.9, || play(Sound::Fail));
        }
    }
}
pub fn repaint() { with(|s| s.reload()); }
pub fn is_open() -> bool { SLING.with_borrow(|s| s.is_some()) }
pub fn is_busy() -> bool { with(|s| s.phase != Phase::Idle).unwrap_or(false) }
pub fn toggle() { if is_busy() { return } if is_open() { fold() } else { present(vec![], false, true) } }
/// Everything goes back into the notch.
pub fn fold() { with(|s| s.closing = s.closing.or(Some(now()))); }
pub fn hide() { let Some(mut s) = SLING.with(|s| s.try_borrow_mut().ok()?.take()) else { return }; s.beat = None; s.panel.orderOut(None) }
/// `key` takes the keyboard too (Esc, 1 to 4). Coming near the notch with the mouse doesn't, so you can keep typing.
pub fn present(files: Vec<PathBuf>, practice: bool, key: bool) {
    let Some(screen) = screen() else { return }; if is_busy() { return } if practice || with(|s| s.files.is_empty() && s.panel.frame() != screen.frame()).unwrap_or(false) { hide() }
    if with(|s| { s.closing = None; s.near = now(); s.goal = if s.full { 1. } else { 0. }; s.add(&files, false); if key { s.panel.makeKeyAndOrderFront(None) } }).is_some() { return }
    let mut s = Sling::new(&screen); s.practice = practice; s.reload();
    let quiet = files.is_empty(); let mut load = files; if let (true, Some(k)) = (quiet, KEPT.take()) { if now() - k.1 < 180. { load = k.0 } }
    s.add(&load, quiet); s.tick(0.001); s.panel.orderFrontRegardless(); if key { s.panel.makeKeyWindow() } SLING.set(Some(s));
}

/// Fresh from the download: the slingshot comes right out with Splat in it, and Applications to throw it at.
pub fn move_in(app: PathBuf) {
    let Some(screen) = screen() else { return }; hide(); let mut s = Sling::new(&screen); s.moving_in = true; s.ammo = Ammo::Tomato; (s.targets, s.fixed, s.full, s.goal) = (vec![Target::Home], true, true, 1.);
    s.add(&[app], true); s.tick(0.001); s.panel.orderFrontRegardless(); s.panel.makeKeyWindow(); SLING.set(Some(s));
}

pub fn let_go() { act(|s| s.key(36, "")) }

impl Sling {
    fn new(screen: &NSScreen) -> Sling {
        let m = mtm(); let home = screen.frame(); let all = rect(0., 0., home.size.width, home.size.height); let n = notch(screen); let mouth = pt(mid(n).x - home.origin.x, home.size.height);
        let panel: Retained<KeyPanel> = unsafe { msg_send![KeyPanel::alloc(m), initWithContentRect: home, styleMask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel, backing: NSBackingStoreType::Buffered, defer: false] };
        panel.setOpaque(false); panel.setBackgroundColor(Some(&NSColor::clearColor())); panel.setHasShadow(false); panel.setLevel(NSPopUpMenuWindowLevel); panel.setIgnoresMouseEvents(true); unsafe { panel.setReleasedWhenClosed(false) }
        panel.setHidesOnDeactivate(false); panel.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Stationary); panel.setAcceptsMouseMovedEvents(false);
        let stage: Retained<Stage> = unsafe { msg_send![Stage::alloc(m), initWithFrame: all] }; stage.setWantsLayer(true); stage.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]));
        panel.setContentView(Some(&stage)); panel.makeFirstResponder(Some(&stage));
        // A breath of colour too faint to see, so a file can be dropped anywhere between the pieces.
        let dim = layered(all); let bits = Bits::new(all); let top = layered(all); for v in [&dim, &bits.view, &top] { stage.addSubview(v) }
        let on = top.layer().unwrap(); let dot = Art::Dot.pic(); let dots = (0..7).map(|_| { let l = sprite(&on, Some(&dot), 24., 24.); l.setHidden(true); l }).collect();
        let tray = sprite(&on, Some(&Art::Stall.pic()), art::W as f64, art::H as f64); tray.setAnchorPoint(pt(0.5, 1.)); tray.setZPosition(-3.);
        let arm = Art::Arm.pic(); let arms = [0, 1].map(|_| { let l = sprite(&on, Some(&arm), 80., 380.); l.setZPosition(-2.); l.setAnchorPoint(pt(0.5, 38. / 380.)); l }); let back = Band::new(&on); let ball = sprite(&on, None, 136., 136.); let count = sprite(&on, None, 40., 40.); let front = Band::new(&on); let patch = sprite(&on, Some(&Art::Patch.pic()), 120., 60.);
        let blob = sprite(&on, Some(&Art::Glow.pic()), 116., 116.);
        let ammo = Ammo::from(&prefs::text("ammo")).filter(|_| !testing()).unwrap_or(Ammo::Snowball); let c = pt(mouth.x, mouth.y - 20.);
        let takes: Vec<Vec<Pic>> = ALL.iter().map(|a| (0..art::TAKES).map(|k| Art::Toy(*a, k).pic()).collect()).collect(); let toys = takes.iter().map(|k| Toy::new(sprite(&on, Some(&k[0]), 100., 100.), c)).collect();
        prepare(["MEGA SPLAT", "Easy now…", "IT'S GOING TO SNAP!!"].map(|s| Look::say(s, 32., 2)).into()); COUNT.set(COUNT.get() + 1); let t = now();
        Sling { panel, id: COUNT.get(), beat: Some(frames(|| { with(|s| { let t = now(); s.beat(t) }).map(|a| act(|_| a)); })), size: home.size, mouth, hang: n.size.height + 66., solid: false,
            phase: Phase::Idle, files: vec![], ammo, practice: false, moving_in: false, full: false, targets: vec![], fixed: false, message: String::new(),
            out: Spring::at(TUCKED), goal: 0., open: Spring::at(0.15), pop: Spring::at(0.2), closing: None, visited: false, near: t,
            pull: Default::default(), lean: Spring::default(), jelly: Spring::default(), lift: Default::default(),
            hovering: false, pressing: false, picking: false, grabbed: c, moving: None, moved: c, t0: t, noted: -9., busy: t, last: t, from: c, to: c, step: 0, strain: None, snapped: false, seen: c, stirred: t,
            bits, dim, shade: 0., top, tray, back, front, arms, ball, balls: vec![], takes, puffs: (0..3).map(|k| Art::Puff(k).pic()).collect(), bead: Art::Sweat.pic(), sparks: vec![], wet: 0., patch, count, counted: 0, dots, blob: Toy::new(blob, c), toys, discs: vec![] }
    }
    pub fn rest(&self) -> CGPoint { pt(self.mouth.x, self.mouth.y - self.hang - REACH * self.out.x) }
    /// The ends of the two arms, where the rubber is tied on.
    fn tips(&self) -> [CGPoint; 2] { let (r, k) = (self.rest(), self.out.x.clamp(0., 1.)); [-1., 1.].map(|s| pt(r.x + s * (44. + 54. * k) + self.lean.x * k, r.y + 34. + 4. * k)) }
    pub fn pouch(&self) -> CGPoint { let r = self.rest(); pt(r.x + self.pull[0].x, r.y + self.pull[1].x) }
    fn far(&self) -> f64 { self.pull[0].x.hypot(self.pull[1].x) }
    pub fn power(&self) -> f64 { (self.far() / FULL_PULL).min(LIMIT) }

    // MARK: Feeding it
    pub fn add(&mut self, new: &[PathBuf], quiet: bool) {
        let new: Vec<_> = new.iter().filter(|f| !self.files.contains(f)).cloned().collect(); if new.is_empty() { return }
        let n = new.len(); let ok: Vec<_> = new.into_iter().filter(|f| std::ffi::CString::new(f.as_os_str().as_encoded_bytes()).is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::R_OK) } == 0)).collect();
        if ok.len() < n { self.note(if ok.is_empty() { "Couldn't read that" } else { "Couldn't read some of those" }) } else { self.message.clear() }
        if ok.is_empty() { return } self.files.extend(ok); self.jelly.v += 7.; self.open.v += 2.5; if !quiet { play(Sound::Gulp); buzz() } self.weigh();
    }
    fn weigh(&mut self) { self.busy = now(); pile::preview(&self.files); self.reload() }
    /// Seals the files into the ball again: something about them changed.
    fn reload(&mut self) { self.balls = (0..art::TAKES).map(|k| pile::ball(&self.files, self.ammo, k)).collect(); still(|| show(&self.ball, Some(&self.balls[0]))) }
    fn note(&mut self, s: &str) { self.message = s.into(); self.noted = now() }
    fn choose(&mut self, i: usize) { let Some(a) = ALL.get(i) else { return }; self.ammo = *a; if !testing() { prefs::set_text("ammo", a.key()) } self.jelly.v += 6.; self.toys[i].s.v += 7.; self.busy = now(); play(Sound::Pop); buzz(); self.reload() }

    // MARK: Tucked in and pulled out
    /// The arms come right out and everyone you can throw at shows up.
    pub fn reach(&mut self) { if !self.full { self.full = true; self.refresh() } self.goal = 1.; self.busy = now() }
    fn collapse(&mut self) { self.full = false; self.phase = Phase::Idle; self.goal = 0.; self.near = now(); self.targets.clear(); self.busy = now() }
    /// After a pull too small to be a throw: stay out if they came nearly all the way.
    fn settle(&mut self) { if self.moving_in || (self.full && self.goal > 0.6) { self.goal = 1. } else { self.collapse() } }
    fn refresh(&mut self) {
        if self.fixed || !self.full { return } let friends: Vec<_> = app::peers().into_iter().map(Target::Friend).collect(); let none = friends.is_empty();
        self.targets = if self.practice { vec![Target::Me] } else { friends.into_iter().chain(none.then_some(Target::AirDrop)).chain(none.then_some(Target::Me)).collect() };
    }

    // MARK: Where things are
    pub fn ammo_spot(&self, i: usize) -> CGRect { let (x, d) = art::SPOTS[i]; rect(self.mouth.x + x as f64 - 33., self.mouth.y - d as f64 - 33., 66., 66.) }
    /// The word SPLAT and the cog next to it, at the bottom of the stall.
    pub fn cog(&self) -> CGRect { rect(self.mouth.x - 46., self.mouth.y - 185., 94., 30.) }
    fn goods_at(&self, p: CGPoint) -> Option<usize> { (0..ALL.len()).find(|i| holds(self.ammo_spot(*i), p)) }
    fn shown(&self) -> usize { if self.files.len() > 5 { 4 } else { self.files.len() } }
    pub fn row(&self, i: usize) -> CGRect { rect(self.mouth.x - HALF - 214., self.mouth.y - self.hang + 6. - i as f64 * 48., 196., 42.) }
    /// Over something of ours. Everywhere else clicks go to whatever is underneath.
    pub fn over(&self, p: CGPoint, slack: f64) -> bool { holds(rect(self.mouth.x - HALF - slack, self.mouth.y - DROP - slack, (HALF + slack) * 2., DROP + slack + 20.), p) || (0..self.files.len().min(5)).any(|i| { let r = self.row(i); holds(rect(r.origin.x - slack, r.origin.y - slack, r.size.width + slack * 2., r.size.height + slack * 2.), p) }) }

    // MARK: Choosing, placing, pulling
    fn key(&mut self, code: u16, c: &str) -> Act {
        if !matches!(self.phase, Phase::Idle | Phase::Pulling) { return Act::None } self.busy = now();
        if self.moving_in { return match code { 53 => Act::Quit, 36 | 49 | 76 if self.phase == Phase::Idle => self.release(), _ => Act::None } }
        if code == 53 { if self.phase == Phase::Pulling { self.phase = Phase::Idle; self.settle() } else if self.full && !self.practice { self.collapse() } else { self.closing = Some(now()) } }
        else if let (Phase::Idle, Ok(n @ 1..)) = (self.phase, c.parse::<usize>()) { self.choose(n - 1) } Act::None
    }
    fn down(&mut self, p: CGPoint) -> Act {
        if self.phase != Phase::Idle || self.closing.is_some() { return Act::None } self.pressing = true; self.busy = now();
        if !self.full {
            if holds(self.cog(), p) { self.pressing = false; return Act::Settings }
            if let Some(i) = self.goods_at(p) { self.choose(i); return Act::None }
            if let Some(i) = (0..self.shown()).find(|i| holds(self.row(*i), p)) {
                if p.x > self.row(i).origin.x + 160. { self.files.remove(i); play(Sound::Pop); self.weigh() } else { let k = format!("f:{}", self.files[i].display()); self.bits.poke(&k) } return Act::None
            }
        }
        if gap(p, self.pouch()) < if self.full { 85. } else { 56. } { self.phase = Phase::Pulling; self.grabbed = p; self.step = 0; self.strain = None; return Act::None }
        if !self.full || self.moving_in { return Act::None }
        if let Some(i) = (0..self.targets.len()).find(|i| self.targets[*i].seat().is_some() && gap(self.position(*i), p) < 65.) { self.moving = Some(i); self.moved = p } else { self.collapse() }
        Act::None
    }
    fn drag(&mut self, p: CGPoint) {
        if self.moving.is_some() { self.moved = p; return } if self.phase != Phase::Pulling { return } let loaded = !self.files.is_empty();
        // First the arms slide out with your hand, then the rubber starts to stretch.
        if loaded && (self.full || gap(p, self.grabbed) > 8.) { if !self.full { self.reach() } self.goal = ((self.mouth.y - self.hang - p.y) / REACH).clamp(0., 1.); self.out = Spring::at(self.goal) }
        let r = self.rest(); let (mut x, mut y) = (p.x - r.x, (p.y - r.y).min(0.)); let (l, most) = (x.hypot(y), if loaded { FULL_PULL * LIMIT } else { 46. });
        let give = if loaded { l - (l - 160.).max(0.) * 0.15 } else { l }; let k = give.min(most) / l.max(1.); x *= k; y *= k; // it fights back the further you go
        self.pull = [Spring::at(x), Spring::at(y)];
        let s = (self.power() * 10. + if loaded { self.goal * 3. } else { 0. }) as i32; if s != self.step { buzz() } if s > self.step { play(Sound::Stretch(s.clamp(0, 15) as u8)) } self.step = s;
    }
    fn up(&mut self) -> Act {
        self.busy = now();
        if let Some(i) = self.moving.take() { let w = self.size.width; if let Some(s) = self.targets.get(i).and_then(|t| t.seat()) { prefs::sit(s, if self.moved.x < w / 3. { Side::Left } else if self.moved.x > w * 2. / 3. { Side::Right } else { Side::Ahead }); play(Sound::Pop) } return Act::None }
        if self.phase == Phase::Pulling { self.release() } else { Act::None }
    }
    pub fn position(&self, i: usize) -> CGPoint {
        if self.moving == Some(i) { return self.moved } let side = self.targets[i].side(); let group: Vec<_> = (0..self.targets.len()).filter(|k| self.targets[*k].side() == side).collect();
        let (n, k, w, h) = (group.len() as f64, group.iter().position(|k| *k == i).unwrap_or(0) as f64, self.size.width, self.size.height); let off = k - (n - 1.) / 2.;
        // The first friend sits right over the notch, the others to either side of it.
        if side == Side::Ahead { let k = (k + 1.) / 2.; let k = if k.fract() > 0. { -k.floor() } else { k }; return pt(self.mouth.x + k * (w * 0.7 / n).min(190.), h - self.hang - 12.) } pt(if side == Side::Left { 100. } else { w - 100. }, h * 0.80 - off.max(-0.5) * (h * 0.6 / n).min(160.))
    }
    pub fn aimed(&self) -> Option<usize> {
        if self.phase != Phase::Pulling || self.power() < MIN_POWER || self.files.is_empty() { return None }
        let (a, r) = ((-self.pull[0].x).atan2(-self.pull[1].x), self.rest()); let off = |i: usize| { let p = self.position(i); ((p.x - r.x).atan2(p.y - r.y) - a).abs() };
        (0..self.targets.len()).min_by(|a, b| off(*a).total_cmp(&off(*b)))
    }
    fn release(&mut self) -> Act {
        let k = self.power().min(1.); self.lean.v += if self.pull[0].x < 0. { -260. } else { 260. } * k; self.phase = Phase::Idle;
        if self.files.is_empty() { if self.far() < 5. { return Act::Pick } play(Sound::Boing); self.note("Drop a file in first"); return Act::None }
        if self.moving_in && self.power() < MIN_POWER { self.pull = [Spring::at(0.), Spring::at(-0.7 * FULL_PULL)] } // a click will do: it can't miss
        if self.power() < 0.15 { self.settle(); return Act::None } play(Sound::Boing); buzz(); self.dust(self.pouch(), 3); let aimed = self.aimed_at_release(); self.from = self.pouch(); self.t0 = now();
        let Some(i) = aimed else { self.flop(); return Act::None };
        let hit = self.position(i); self.to = match self.targets[i].side() { // past the friend and right off the edge of the screen
            Side::Left => pt(-140., hit.y), Side::Right => pt(self.size.width + 140., hit.y), Side::Ahead => pt(hit.x, self.size.height + 140.) };
        self.phase = Phase::Flying; self.goal = TUCKED; let (t, id) = (self.targets[i].clone(), self.id); let (power, lean) = (self.power().min(1.3), (-self.pull[0].x / FULL_PULL).clamp(-1., 1.)); self.slack(); SHOT.set((power, lean));
        after(0.55, move || if with(|s| s.id) == Some(id) { act(|_| Act::Throw(t)) }); Act::None
    }
    fn aimed_at_release(&mut self) -> Option<usize> { self.phase = Phase::Pulling; let a = self.aimed(); self.phase = Phase::Idle; a }
    /// The band flies back and waggles, instead of swinging as far up as you pulled down.
    fn slack(&mut self) { for p in &mut self.pull { p.x *= 0.22 } }
    fn flop(&mut self) { let r = self.rest(); self.to = pt(r.x - self.pull[0].x * 0.4, r.y + 190.); self.phase = Phase::Flopping; self.slack() }
    /// Only words stay up while it travels, so you can keep working.
    fn show(&mut self, s: String) { self.message = s; self.phase = Phase::Result; self.goal = TUCKED; self.pull = Default::default(); self.busy = now() }

    // MARK: Every beat
    fn beat(&mut self, t: f64) -> Act {
        if self.phase == Phase::Idle && self.moving.is_none() { self.refresh() }
        self.strain = if !self.moving_in && self.phase == Phase::Pulling && self.power() >= 1.5 { self.strain.or(Some(t)) } else { None };
        if self.strain.is_some_and(|s| t - s > PATIENCE) { self.snapped = true; self.strain = None; play(Sound::Snap); self.lean.v += 500.; self.from = self.pouch(); self.t0 = t; self.flop() }
        if self.phase == Phase::Flopping && t - self.t0 > 0.75 { return if self.snapped { Act::Flop("It snapped!", 0.8) } else { Act::Flop("Pull harder!", 0.1) } }
        let p = self.hand(); if gap(p, self.seen) > 0.5 { self.seen = p; self.stirred = t } let near = t - self.stirred < 1.2 && self.over(p, 60.); let held = matches!(self.phase, Phase::Idle | Phase::Pulling);
        // Only ours to click where there's something of ours; walk away from an empty one and it goes back in.
        if self.picking { self.near = t; self.busy = t } let over = self.over(p, 14.) && !self.picking; if over { self.visited = true; self.near = t } else if !self.full { self.hovering = false }
        let solid = held && !self.picking && self.closing.is_none() && (if self.moving_in { gap(p, self.pouch()) < 95. || self.pressing } else { self.full || over || self.pressing }); if solid != self.solid { self.solid = solid; self.panel.setIgnoresMouseEvents(!solid) }
        if let Some(c) = self.closing { if t - c > 0.30 { return Act::Hide } }
        else if self.phase == Phase::Idle && !self.full && self.files.is_empty() && self.visited && !self.pressing && t - self.near > 0.45 && t - self.noted > 2. { self.closing = Some(t) }
        let quiet = !self.full && self.phase == Phase::Idle && self.closing.is_none() && !self.hovering && !near && t - self.busy > 1.6; let dt = t - self.last;
        if !quiet || dt > 1. / CALM - 0.004 { self.last = t; self.tick(dt.min(0.05)) } Act::None
    }
    fn dust(&mut self, at: CGPoint, n: usize) { for i in 0..n { let l = sprite(&self.top.layer().unwrap(), Some(&self.puffs[0]), 100., 100.); let a = fastrand::f64() * 6.283; self.sparks.push(Spark { l, born: now(), puff: true, at: pt(at.x + a.cos() * 26. * i as f64, at.y + a.sin() * 20. * i as f64), v: pt(a.cos() * 60., a.sin() * 40. + 20.), size: 0.6 + fastrand::f64() * 0.5 }) } }
    fn hand(&self) -> CGPoint { let (p, f) = (pointer(), self.panel.frame()); pt(p.x - f.origin.x, p.y - f.origin.y) }
    fn tick(&mut self, dt: f64) {
        MOVED.set(true); let (t, l, p) = (now(), lively(), self.hand()); let held = matches!(self.phase, Phase::Idle | Phase::Pulling); let pulling = self.phase == Phase::Pulling;
        let away = self.closing.is_some(); let tray = !away && !self.full && held;
        if away { self.goal = TUCKED } let g = self.goal; self.out.to(g, 190., 17., dt); self.pop.to(if away { 0. } else { 1. }, 260., 17., dt);
        self.open.to(if !tray { 0.1 } else if self.hovering { 1.06 } else { 1. }, 230., if tray { 15. } else { 24. }, dt);
        if !pulling { for s in &mut self.pull { s.to(0., 620., 14., dt) } }
        if self.moving_in && self.phase == Phase::Idle && l > 0. && (t - self.t0) % 2.4 > 1.9 { self.pull[1].to(-95., 900., 20., dt) } // tugs at itself, to show how
        self.lean.to(if pulling { -8. * (self.pull[0].x / 300.).clamp(-1., 1.) } else { 0. }, 700., 9., dt);
        self.jelly.to(if self.hovering { -0.10 } else { 0. }, 420., 11., dt);
        let r = self.rest(); let pull = if self.phase == Phase::Idle { ((190. - gap(p, r)) / 190.).max(0.) * 0.10 * l } else { 0. }; // the ball leans towards your hand
        self.lift[0].to((p.x - r.x) * pull, 120., 12., dt); self.lift[1].to((p.y - r.y) * pull + if self.phase == Phase::Idle { l * (t * 1.7).sin() * 4. } else { 0. }, 120., 12., dt);
        self.shade += (if !self.full || self.phase == Phase::Result { 0.012 } else { 0.30 * self.goal.clamp(0., 1.) } - self.shade) * (dt * 9.).min(1.);
        let down = self.pressing; still(|| { self.paint(t, dt, held, l); let want = self.want(t); self.bits.want(want); self.bits.tick(dt, p, down) });
    }
    /// Every sign there should be right now.
    fn want(&self, t: f64) -> Vec<Want> {
        let mut v = vec![]; let mut add = |key: &str, (look, at): (Look, CGRect)| v.push(Want { key: key.into(), look, at });
        let m = self.mouth; if self.closing.is_some() { return v }
        if self.phase == Phase::Result { add("say", Look::say(self.message.clone(), 22., 2).pill(pt(m.x, m.y - self.hang + 22.))); return v } // slides out of the notch, like the rest
        if !self.full {
            for (i, f) in self.files.iter().take(self.shown()).enumerate() { let mut k = Look::say(name(f), 13., 0); k.icon = Icon::File(f.clone()); k.cross = true; k.left = true; add(&format!("f:{}", f.display()), (k, self.row(i))) }
            if self.files.len() > 5 { let mut k = Look::say(format!("+ {} more", self.files.len() - 4), 13., 0); k.left = true; add("more", (k, self.row(4))) }
            if !self.message.is_empty() && t - self.noted < 2.5 { add("say", Look::say(self.message.clone(), 16., 1).pill(pt(m.x, m.y - DROP - 26.))) }
        } else if self.phase != Phase::Flopping {
            for (i, g) in self.targets.iter().enumerate() { let p = self.position(i); let n = g.name(); let n = if n.chars().count() > 14 { n.chars().take(13).collect::<String>() + "…" } else { n.into() }; add(&g.key(), Look::say(n, 14., 1).pill(pt(p.x, p.y - if self.aimed() == Some(i) { 84. } else { 70. }))) }
            let r = self.pouch(); let power = self.power(); // the words follow the ball, where you're looking
            if self.phase == Phase::Idle {
                if self.moving_in { add("how", Look::say("Pull me down and let go", 22., 1).pill(pt(self.rest().x, self.rest().y - 150.))); add("why", Look::say("I'll move into Applications and open myself.", 14., 0).pill(pt(self.rest().x, self.rest().y - 196.))); return v }
                let hint = match self.targets.iter().find(|g| matches!(g, Target::Friend(_)) && g.seat().is_some_and(|s| prefs::seat(s).is_none())) { Some(g) => format!("Drag {} to the side they're sitting on", g.name()), None if crate::bonjour::blocked() => "macOS is hiding your friends. Allow Splat under Privacy, Local Network.".into(), None if matches!(self.targets.first(), Some(Target::AirDrop)) => "Nobody nearby has Splat. AirDrop works without it.".into(), _ => String::new() };
                if !hint.is_empty() { add("hint", Look::say(hint, 14., 0).pill(pt(r.x, r.y - 104.))) }
            } else if self.phase == Phase::Pulling {
                let s = if self.moving_in { "" } else if power >= 1.5 { "IT'S GOING TO SNAP!!" } else if power > 1.25 { "Easy now…" } else if power >= 1. { "MEGA SPLAT" } else { "" };
                let k = self.strain.map_or(0., |s| ((t - s) / PATIENCE).min(1.)); let q = k * 26. + (power - 1.).max(0.) * 8.; let j = || (fastrand::f64() - 0.5) * q;
                if !s.is_empty() { add("say", Look::say(s, 32., 2).pill(pt(r.x + j(), r.y - 112. + j()))) }
            }
        }
        v
    }
    /// Which drawing of the ball it is, and whatever is flying off it.
    fn dress(&mut self, t: f64, at: CGPoint) {
        let live = self.phase != Phase::Idle || self.hovering; show(&self.ball, Some(&self.balls[if live { (t * 12.) as usize % art::TAKES * lively() as usize } else { 0 }]));
        if self.phase == Phase::Pulling && self.power() > 0.85 && t - self.wet > 0.13 && lively() > 0. { self.wet = t; let l = sprite(&self.top.layer().unwrap(), Some(&self.bead), 40., 40.); let a = 0.4 + fastrand::f64() * 2.3; self.sparks.push(Spark { l, born: t, puff: false, at: pt(at.x + a.cos() * 62., at.y + a.sin() * 62.), v: pt(a.cos() * 190., a.sin() * 190.), size: 0.7 + fastrand::f64() * 0.5 }) }
        let puffs = &self.puffs; self.sparks.retain(|s| { let k = ((t - s.born) * 12.).floor(); let u = k / 12.; if k > 5. { s.l.removeFromSuperlayer(); return false } if s.puff { show(&s.l, Some(&puffs[(k as usize / 2).min(2)])) }
            place(&s.l, pt(s.at.x + s.v.x * u, s.at.y + s.v.y * u - if s.puff { 0. } else { 420. * u * u }), s.size, s.size, if s.puff { 0. } else { (s.v.x - 0.).atan2(s.v.y - 840. * u) * -1. }); true });
    }
    fn arc(&self, a: CGPoint, b: CGPoint, t: f64) -> CGPoint { pt(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t + (t * std::f64::consts::PI).sin() * 60.) }
    fn paint(&mut self, t: f64, dt: f64, held: bool, l: f64) {
        if let Some(d) = self.dim.layer() { d.setBackgroundColor(Some(&color(PLUM, self.shade).CGColor())) }
        let hush = self.phase == Phase::Result; self.top.setHidden(hush); if hush { return }
        // The stall, then the arms: they slide straight out of the notch, lean into the pull and waggle after.
        let (m, z) = (self.mouth, self.open.x.max(0.05)); place(&self.tray, m, 1. - (z - 1.) * 0.4, z, 0.); self.tray.setHidden(z < 0.14); // drops like a shutter
        let [tl, tr] = self.tips(); for (l, (tip, s)) in self.arms.iter().zip([(tl, -1.), (tr, 1.)]) { let k = 0.76 + 0.24 * self.out.x.clamp(0., 1.); place(l, tip, k, k, -(m.x + s * (44. + 18. * self.out.x.clamp(0., 1.)) - tip.x).atan2((m.y - tip.y).max(60.))) }
        let power = self.power(); let strain = self.strain.map_or(0., |s| (t - s) / PATIENCE);
        let j = if self.phase == Phase::Pulling { (power - 0.85).max(0.) * 5. + strain * 7. } else { 0. }; let q = || (fastrand::f64() - 0.5) * 2. * j; let p = self.pouch();
        let seat = if held { pt(p.x + self.lift[0].x + q(), p.y + self.lift[1].x + q()) } else { p };
        let (w, size) = ((10. + 3. * self.out.x.clamp(0., 1.)) - 7. * (power / LIMIT).min(1.), 136. * (0.64 + 0.36 * self.out.x.clamp(0., 1.)) * self.pop.x.max(0.) * (1. + ((self.files.len().max(1) - 1) as f64 * 0.05).min(0.2)));
        if self.snapped { let g = self.pull[1].x * 0.5; self.back.set(tr, pt(tr.x + 26. + g, tr.y - 90.), 11.); self.front.set(tl, pt(tl.x - 26. - g, tl.y - 90.), 11.); self.front.hide(false) }
        else { // the patch cups the ball on the side you're pulling towards, and the rubber is tied to its ends
            let (u, v) = (self.pull[0].x, self.pull[1].x.min(0.) - 60.); let n = u.hypot(v); let (u, v, k) = (u / n, v / n, size / 136.); let end = |s: f64| pt(seat.x + (u * 23. - v * s * 43.) * k, seat.y + (v * 23. + u * s * 43.) * k);
            self.back.set(tr, end(1.), w); self.front.set(tl, end(-1.), w); self.front.hide(false); place(&self.patch, pt(seat.x + u * 36. * k, seat.y + v * 36. * k), k, k, u.atan2(-v));
        } self.patch.setHidden(self.snapped);
        // The ball: sealed files, squashed and stretched along the pull or the flight.
        let (at, size, pull) = if held { (seat, size, pt(self.pull[0].x, self.pull[1].x)) } else {
            let fly = self.phase == Phase::Flying; let k = ((t - self.t0) / if fly { 0.55 } else { 0.75 }).min(1.); let (f, g) = (self.from, self.to);
            if fly { (self.arc(f, g, k), size * (1. - 0.25 * k), pt((g.x - f.x) * (1. - k), (g.y - f.y) * (1. - k))) } else { (pt(f.x + (g.x - f.x) * k, f.y + (g.y - f.y) * k + (k * 3.1416).sin() * 120.), size * (1. + 0.6 * k), pt(0., 0.)) }
        };
        let n = pull.x.hypot(pull.y); let (k, d) = ((n / 400.).min(1.), if n < 1. { 0. } else { pull.y.atan2(pull.x) }); let (sx, sy, z) = (1. + 0.22 * k, 1. - 0.13 * k, size / 136.);
        let (c, s) = (d.cos(), d.sin()); let breathe = l * (t * 2.4).sin() * 0.012; let (qx, qy) = (z * (1. + self.jelly.x + breathe), z * (1. - self.jelly.x - breathe));
        let (m, o, r) = (c * c * sx + s * s * sy, c * s * (sx - sy), s * s * sx + c * c * sy); let tilt = if held { l * (t * 1.1).sin() * 0.035 } else { 0. }; let (tc, ts) = (tilt.cos(), tilt.sin());
        self.ball.setPosition(at); self.ball.setAffineTransform(CGAffineTransform { a: (m * tc + o * ts) * qx, b: (o * tc + r * ts) * qx, c: (o * tc - m * ts) * qy, d: (r * tc - o * ts) * qy, tx: 0., ty: 0. });
        let f = self.files.len(); self.count.setHidden(!held || f < 2); if f != self.counted {
            self.counted = f; let mut o = ink::Image::new(80, 80); o.ink(&[ink::ball(20., 20., 15.)], &ink::ink(art::SUN, 3.6), 2., false); let k = if f > 99 { 9. } else { 15. }; if let Some((v, w)) = ink::letters(&f.to_string(), k, 0.) { let v: Vec<Vec<P>> = v.iter().map(|m| m.iter().map(|p| (p.0 + 20. - w / 2., p.1 + 20. - k / 2.)).collect()).collect(); o.pen(&v.iter().map(|v| &v[..]).collect::<Vec<_>>(), 2.8, ink::LINE, 2., 0.) } show(&self.count, Some(&pic(&o))) }
        self.dress(t, at);
        self.count.setPosition(pt(at.x + size * 0.42, at.y - size * 0.36 + l * (t * 2.1).sin() * 2.));
        // Where it would go.
        let aimed = self.aimed(); for (i, d) in self.dots.iter().enumerate() { let r = self.rest(); let k = ((i as f64 + (t * 1.6).fract()) / 7. * 0.72).max(0.04); let q = aimed.map(|a| self.arc(r, self.position(a), k)); let (q, k) = if self.phase == Phase::Flying { let e = (t - self.t0) / 0.55 - (i + 1) as f64 * 0.055; ((e > 0. && e < 1.).then(|| self.arc(self.from, self.to, e)), i as f64 / 7.) } else { (q, k) }; // in the air they're its tail
            d.setHidden(q.is_none_or(|q| self.phase == Phase::Pulling && aimed.is_some_and(|a| gap(q, self.position(a)) < 100.))); if let Some(q) = q { place(d, q, 1.05 - 0.75 * k, 1.05 - 0.75 * k, 0.) } }
        // What to throw.
        let idle = self.phase == Phase::Idle; let p = self.hand(); let tray = idle && !self.full && self.closing.is_none(); let on = ALL.iter().position(|a| *a == self.ammo).unwrap_or(0); let home = pt(self.mouth.x, self.mouth.y - 14.);
        let spots: Vec<_> = (0..ALL.len()).map(|i| if tray { mid(self.ammo_spot(i)) } else { home }).collect();
        let take = (t * 8.) as usize % art::TAKES * lively() as usize; self.blob.tick(pt(spots[on].x, spots[on].y + 2.), if tray { 0.64 } else { 0. }, 0., 0., dt, t); for (i, k) in self.toys.iter_mut().enumerate() { let over = holds(rect(spots[i].x - 33., spots[i].y - 33., 66., 66.), p); if over || i == on { show(&k.l, Some(&self.takes[i][take])) } k.tick(if tray && i == on { pt(spots[i].x, spots[i].y + 3.) } else { spots[i] }, if !tray { 0. } else if over { 0.70 } else if i == on { 0.64 } else { 0.56 }, if over { 3. } else { 0. }, art::SPOTS[i].0.signum() as f64 * 0.09, dt, t) }
        // Who to throw at.
        let keys: Vec<_> = self.targets.iter().map(|g| g.key()).collect();
        for d in self.discs.iter_mut().filter(|d| !keys.contains(&d.0)) { d.1.tick(home, 0., 0., 0., dt, t) } self.discs.retain(|d| { let gone = !keys.contains(&d.0) && d.1.s.x < 0.06; if gone { d.1.l.removeFromSuperlayer() } !gone });
        for i in 0..self.targets.len() {
            let at = self.position(i); if !self.discs.iter().any(|d| d.0 == keys[i]) { let l = sprite(&self.top.layer().unwrap(), Some(&self.targets[i].disc()), 120., 120.); l.setZPosition(-1.); self.discs.push((keys[i].clone(), Toy::new(l, home))) }
            let over = gap(p, at) < 60. && idle; let d = self.discs.iter_mut().find(|d| d.0 == keys[i]).unwrap(); d.1.tick(at, if aimed == Some(i) { 1.16 } else if over { 1. } else { 0.86 }, 4., 0., dt, t);
        }
    }
}
thread_local!(static SHOT: Cell<(f64, f64)> = const { Cell::new((0., 0.)) });

fn throw(target: Target) {
    let Some((files, ammo, id)) = with(|s| (s.files.clone(), s.ammo, s.id)) else { return }; let (power, angle) = SHOT.get(); let side = target.side();
    match target {
        Target::Me => { // exactly what a friend would see, minus the network: a splat, the question, and a copy where their files would land
            hide(); let lost = |files: Vec<PathBuf>| { KEPT.set(Some((files, now()))); play(Sound::Fail); alert("That didn't land", &format!("Splat couldn't save a copy in {}. Check there's space and that Splat may use that folder.", name(&prefs::inbox())), &["OK"]); };
            std::thread::spawn(move || { let ready = parcel::prepare(&files); on_main(move || {
                let Some(ready) = ready else { return lost(files) }; let names: Vec<_> = ready.files().iter().map(|f| name(f)).collect(); let size = ready.files().iter().filter_map(|f| f.metadata().ok()).map(|m| m.len() as i64).sum();
                let (label, lines) = app::told(&names, names.len(), size); let answer = Box::new(move |yes| if yes { std::thread::spawn(move || { let r = net::keep(ready.files(), &prefs::inbox(), &prefs::my_name()); on_main(move || match r { Ok(f) => mess::deliver(f), Err(_) => { mess::shoo(); lost(files) } }) }); });
                mess::tease(ammo, power, angle, side.opposite(), "You splatted yourself!", mess::Gift { name: format!("From {} (you)", prefs::my_name()), lines, label, answer })
            }) });
        }
        Target::Home => { with(|s| s.show("Moving in…".into())); if let Some(a) = files.into_iter().next() { crate::install::go(a) } }
        Target::AirDrop => {
            hide(); come_forward(); let u: Vec<Retained<AnyObject>> = files.iter().map(|f| url(f).into()).collect(); let u = NSArray::from_retained_slice(&u);
            match NSSharingService::sharingServiceNamed(unsafe { NSSharingServiceNameSendViaAirDrop }) { Some(s) if unsafe { s.canPerformWithItems(Some(&u)) } => unsafe { s.performWithItems(&u) }, _ => { alert("AirDrop isn't available", "Turn on Wi-Fi and Bluetooth, then try again.", &["OK"]); } }
        }
        Target::Friend(peer) => {
            let packing = files.iter().any(|f| f.is_dir()); with(|s| s.show(if packing { "Packing…".into() } else { format!("Incoming for {}…", peer.name) }));
            std::thread::spawn(move || {
                let r = match parcel::prepare(&files) { None => Outcome::Failed("Couldn't pack that folder".into()), Some(f) => { if packing { say(format!("Incoming for {}…", peer.name)) } app::net().map_or(Outcome::Failed("Splat isn't ready yet".into()), |n| n.send(&peer, &Shot { files: f.files(), ammo: ammo.key(), power, angle, side })) } };
                on_main(move || match r {
                    Outcome::Hit => { play(Sound::splat(ammo)); mine(id, |s| s.show("Direct hit!".into())); after(1.4, move || if with(|s| s.id) == Some(id) { hide() }) }
                    Outcome::Ducked => fail(id, format!("{} ducked", peer.name)), Outcome::Failed(why) => fail(id, why),
                });
            });
        }
    }
}
fn mine(id: u64, f: impl FnOnce(&mut Sling)) { with(|s| if s.id == id { f(s) }); }
/// What's happening to the throw in the air.
pub fn say(s: String) { on_main(move || { with(|k| if k.phase == Phase::Result { k.show(s) }); }) }
/// It didn't arrive: say why, then come back out with the files still in it.
fn fail(id: u64, why: String) { mine(id, |s| s.show(why)); play(Sound::Fail); after(2.6, move || mine(id, |s| { s.collapse(); s.message.clear() })) }

