//! The mess on the receiving Mac. It never takes clicks, so nobody is ever locked out.
use crate::{art::{Ammo, Canvas}, ink::{self, P}, knock, mac::*, net::Side, pile, prefs, sheet::Sheet, signs::*, sound::Sound, stock::Art};
use objc2::{rc::Retained, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::*;
use objc2_core_graphics::CGContext;
use objc2_foundation::*;
use objc2_quartz_core::*;
use std::{cell::RefCell, path::PathBuf, sync::mpsc::{channel, Receiver}};

/// Something loose in the air: where it is, how big, how turned and how solid, at each second.
struct Loose { l: Retained<CALayer>, born: f64, life: f64, at: Box<dyn Fn(f64) -> (CGPoint, (f64, f64), f64, f64)> }
/// What's piling up in front of the pointer: how much, which way it's being pushed, and how far since the last crumb.
struct Curl { l: Retained<CALayer>, much: f64, dir: (f64, f64), crumb: f64, fed: f64 }
/// It hits and is held flat for one drawing. Then the splat grows in three, a twelfth of a second each, and stays.
const FLY: f64 = 0.50;
const FREEZE: f64 = 1. / 12.;
const GROW: [f64; 4] = [0.42, 0.80, 1.07, 1.];
/// Drawings a second while it melts.
const RUNS: f64 = 30.;
/// The mess itself and where it's shown from. The heavy drawing (a new splat, melting) happens on another thread, which borrows this and hands it back.
struct Work { canvas: Canvas, sheet: Option<Sheet> }
impl Work {
    fn flush(&mut self) { if let (Some(b), Some(s)) = (self.canvas.draw(), &mut self.sheet) { s.put(&self.canvas.img, b) } }
    fn show(&self, l: &CALayer) { match &self.sheet { Some(s) => s.show(l), None => show(l, Some(&pic(&self.canvas.img))) } }
}
/// What someone threw, before you've said you want it. The files themselves are still on their Mac.
pub struct Gift { pub name: String, pub lines: Vec<String>, pub label: String, pub answer: Box<dyn FnOnce(bool)> }
struct Prize { files: Vec<PathBuf>, side: f64, spots: Vec<CGPoint>, hop: Spring }
struct Mess {
    window: Retained<NSPanel>, beat: Option<Beat>, frame: CGRect, work: Option<Work>, away: Option<Receiver<(Work, Option<f64>)>>, strokes: Vec<(P, P)>, dirt: bool, host: Retained<CALayer>, goo: Retained<CALayer>, card: Retained<CALayer>, bits: Bits, loose: Vec<Loose>,
    ammo: Ammo, power: f64, says: String, at: CGPoint, radius: f64, lands: f64, landed: bool, born: f64, tick: f64, last: Option<CGPoint>, gone: f64, frames: u32, drawn: i32,
    curl: Option<Curl>, melting: Option<f64>, hurry: f64, prize: Option<Prize>, bare: bool, leaving: Option<f64>,
    /// Still wrapped, with how much of the middle is left to scrape; said yes to and on its way; here, and handed over at this time.
    gift: Option<(Gift, Vec<CGPoint>)>, coming: bool, due: Option<f64>,
}
thread_local! {
    static MESS: RefCell<Option<Mess>> = const { RefCell::new(None) };
    pub static REVEAL: RefCell<Option<Box<dyn Fn(&[PathBuf])>>> = const { RefCell::new(None) }; // checks replace Finder
}
fn with<R>(f: impl FnOnce(&mut Mess) -> R) -> Option<R> { MESS.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f)) }
pub fn repaint() { with(|m| m.card()); }
pub fn melt_now() { with(|m| m.melting = Some(now())); }
/// For the checks: showing, only files left, how many files are inside.
pub fn state() -> (bool, bool, usize) { with(|m| (true, m.bare, m.prize.as_ref().map_or(0, |p| p.files.len()))).unwrap_or((false, false, 0)) }

/// `files` is where the thrown files landed; none means it was your own misfire.
pub fn hit(ammo: Ammo, raw: f64, angle: f64, entry: Side, files: Vec<PathBuf>, says: Option<&str>) { land_on(ammo, raw, angle, entry, files, says, None) }
/// A splat with a surprise in it.
pub fn tease(ammo: Ammo, raw: f64, angle: f64, entry: Side, says: &str, gift: Gift) {
    if let Some(p) = with(|m| m.prize.take()).flatten() { reveal(&p.files) } // never lose the last ones
    land_on(ammo, raw, angle, entry, vec![], Some(says), Some(gift))
}
/// They said yes and it's arrived.
pub fn deliver(files: Vec<PathBuf>) {
    let here = with(|m| { if m.leaving.is_some() || m.gift.is_some() || !m.landed { return false } pile::preview(&files); m.coming = false; m.prize = Some(Prize { spots: vec![], files: files.clone(), side: m.side(), hop: Spring { x: 0., v: 420. } }); m.card(); m.due = Some(now() + 0.35); true }).unwrap_or(false);
    if !here { play(Sound::Tada); if prefs::on("openOnScrape") { reveal(&files) } }
}
/// Ducked, or it never came: off it slides.
pub fn shoo() { with(|m| if m.gift.is_none() && m.leaving.is_none() { m.coming = false; m.card.setHidden(true); m.drop_curl(); m.leaving = Some(now()) }); }
/// Asks about what's in the splat. The board is its own window, so this can't be done while the mess is busy.
fn unwrap(g: Gift, at: CGPoint) { knock::ask(&g.name, &g.lines, at, move |yes| { (g.answer)(yes); if yes { with(|m| m.coming = true); } else { shoo() } }) }
fn land_on(ammo: Ammo, raw: f64, angle: f64, entry: Side, files: Vec<PathBuf>, says: Option<&str>, gift: Option<Gift>) {
    let Some(screen) = screen() else { return }; let frame = screen.frame(); let power = raw * prefs::mess_size();
    if with(|m| m.leaving.is_some() || m.frame != frame).unwrap_or(false) { let keep = with(|m| m.prize.take()).flatten(); close(); if let Some(p) = keep { MESS.set(Some(Mess::open(frame))); with(|m| m.prize = Some(p)); } }
    if state() == (false, false, 0) { MESS.set(Some(Mess::open(frame))) }
    with(|m| m.throw(ammo, power, angle, entry, files, says.unwrap_or("Splat!").into(), gift));
}
/// A white tag with a black line round it.
fn label(t: &str, y: f64) {
    let w = words(t, &font(15.), &NSColor::whiteColor()).size(); let b = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect(210. - w.width / 2. - 11., y - 14., w.width + 22., 28.), 6., 6.);
    NSColor::whiteColor().setFill(); b.fill(); color(ink::LINE, 1.).setStroke(); b.setLineWidth(3.6); b.stroke(); put_words(t, pt(210., y), 15., &color(ink::LINE, 1.))
}
fn close() { if let Some(mut m) = MESS.with(|s| s.try_borrow_mut().ok()?.take()) { m.beat = None; m.window.orderOut(None) } }
fn reveal(f: &[PathBuf]) { if REVEAL.with_borrow(|r| r.as_ref().map(|r| r(f)).is_some()) { return } let u: Vec<_> = f.iter().map(|f| url(f)).collect(); NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&u)) }

impl Mess {
    fn open(frame: CGRect) -> Mess {
        let (z, m) = (frame.size, mtm()); let all = rect(0., 0., z.width, z.height);
        let w = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(m), frame, NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel, NSBackingStoreType::Buffered, false);
        w.setOpaque(false); w.setBackgroundColor(Some(&NSColor::clearColor())); w.setHasShadow(false); w.setIgnoresMouseEvents(true); unsafe { w.setReleasedWhenClosed(false) } w.setHidesOnDeactivate(false); w.setLevel(NSScreenSaverWindowLevel);
        w.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Stationary);
        let (root, under, bits) = (layered(all), layered(all), Bits::new(all)); root.addSubview(&under); root.addSubview(&bits.view); w.setContentView(Some(&root));
        let host = under.layer().unwrap(); let card = sprite(&host, None, 420., 420.); let goo = sprite(&host, None, z.width, z.height); goo.setPosition(pt(z.width / 2., z.height / 2.)); let t = now();
        let s = screen().map_or(2., |s| s.backingScaleFactor()).min((6.6e6 / (z.width * z.height)).sqrt()); let canvas = Canvas::new(z.width, z.height, s); let sheet = if crate::checks::arg("--offscreen").is_some() { None } else { Sheet::new(canvas.img.w, canvas.img.h) }; let work = Some(Work { canvas, sheet });
        Mess { window: w, beat: Some(frames(|| { match with(Mess::beat) { Some(Next::Close) => close(), Some(Next::Open(f)) => reveal(&f), Some(Next::Ask(g, at, done)) => { if done { close() } unwrap(g, at) } _ => {} } })), frame, work, away: None, strokes: vec![], dirt: false, host, goo, card, bits, loose: vec![],
            ammo: Ammo::Snowball, power: 1., says: String::new(), at: pt(0., 0.), radius: 0., lands: 0., landed: true, born: t, tick: t, last: None, gone: 0., frames: 0, drawn: -1, curl: None, melting: None, hurry: 1., prize: None, bare: false, leaving: None, gift: None, coming: false, due: None }
    }
    fn throw(&mut self, ammo: Ammo, power: f64, angle: f64, entry: Side, files: Vec<PathBuf>, says: String, gift: Option<Gift>) {
        let z = self.frame.size; let p = pt(z.width * (0.5 + (angle * 0.22).clamp(-0.15, 0.15)), z.height * 0.54); self.window.orderFrontRegardless();
        // Painted while it flies, so it's ready when it lands.
        let mut all = self.prize.take().map(|p| p.files).unwrap_or_default(); for f in files { if !all.contains(&f) { all.push(f) } } // still in there from the last one
        self.power = power; let side = self.side(); let spots: Vec<_> = (0..49).map(|i| pt(p.x + side * (((i % 7) as f64 + 0.5) / 7. - 0.5), p.y + side * (((i / 7) as f64 + 0.5) / 7. - 0.5))).collect(); (self.coming, self.due) = (false, None); let win = if all.is_empty() && gift.is_none() { 0. } else { side as f32 * 1.34 }; self.home(true); self.strokes.clear(); self.lend(move |c| Some(c.splat(ammo, (p.x as f32, p.y as f32), power as f32, win) as f64)); self.drawn = -1; pile::preview(&all);
        let ball = sprite(&self.host, Some(&pile::ball(&all, ammo, 0)), 390., 390.); still(|| ball.setOpacity(0.));
        if !all.is_empty() { self.prize = Some(Prize { spots: spots.clone(), files: all, side, hop: Spring::default() }) } self.gift = gift.map(|g| (g, spots));
        (self.ammo, self.power, self.says, self.at, self.melting, self.bare) = (ammo, power, says, p, None, false); let t = now(); self.lands = t + FLY + FREEZE; self.landed = false; self.drop_curl(); let id = t; after(FLY, move || { with(|m| if m.lands == id + FLY + FREEZE { play(Sound::splat(m.ammo)) }); }); self.card();
        // Flies in from the side your friend is on, so there's a beat to see it coming.
        let from = match entry { Side::Left => pt(-160., z.height * 0.62), Side::Right => pt(z.width + 160., z.height * 0.62), Side::Ahead => pt(p.x, z.height + 160.) }; let top = pt((from.x + p.x) / 2., from.y.max(p.y) + if entry == Side::Ahead { 0. } else { 170. });
        let spin = if entry == Side::Left { 5.4 } else { -5.4 }; play(Sound::Incoming); prepare(vec![Look::say(self.says.clone(), 46., 2)]);
        self.loose.push(Loose { l: ball, born: t, life: FLY + FREEZE, at: Box::new(move |s| { let flat = if s >= FLY { 1. } else { 0. }; let k = (s / FLY).min(1.).powf(1.7); let u = 1. - k; (pt(u * u * from.x + 2. * u * k * top.x + k * k * p.x, u * u * from.y + 2. * u * k * top.y + k * k * p.y), { let z = 0.4 + 0.75 * k; (z * (1. + 0.42 * flat), z * (1. - 0.40 * flat)) }, spin * u, 1.) }) });
    }
    fn side(&self) -> f64 { (self.frame.size.height * (0.14 + 0.07 * self.power)).clamp(140., 200.) }
    /// The files, under the mess. Until you've said you want them, all you see is a parcel.
    fn card(&mut self) {
        let (side, at) = (self.side(), self.at);
        if let Some((g, _)) = &self.gift {
            let i = draw(420., 420., 2., |c| {
                let (z, black) = (side * 0.74, color(ink::LINE, 1.)); CGContext::save_g_state(Some(c)); CGContext::translate_ctm(Some(c), 210., 210.); CGContext::rotate_ctm(Some(c), -0.07);
                let b = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect(-z / 2., -z * 0.42, z, z * 0.84), 8., 8.); color(0xD9A566, 1.).setFill(); b.fill(); let tape = NSBezierPath::bezierPathWithRect(rect(-z * 0.09, -z * 0.42, z * 0.18, z * 0.84)); color(0xF3D7A6, 1.).setFill(); tape.fill();
                black.setStroke(); b.setLineWidth(4.5); b.stroke(); put_words("?", pt(0., 0.), z * 0.6, &black); CGContext::restore_g_state(Some(c)); label(&g.label, 206. - side * 0.42)
            });
            return still(|| { show(&self.card, Some(&i)); self.card.setHidden(!self.landed); place(&self.card, at, 1., 1., 0.); self.card.setOpacity(1.) })
        }
        let Some(p) = &self.prize else { return still(|| show(&self.card, None)) }; let files = &p.files;
        let i = draw(420., 420., 2., |c| {
            pile::draw_pile(files, c, 210., 210., side); label(&pile::title(files), 204. - side * 0.5)
        });
        still(|| { show(&self.card, Some(&i)); self.card.setHidden(!self.landed); place(&self.card, at, 1., 1., 0.); self.card.setOpacity(1.) })
    }
    /// Hands the mess to another thread to work on.
    fn lend(&mut self, f: impl FnOnce(&mut Canvas) -> Option<f64> + Send + 'static) {
        let Some(mut w) = self.work.take() else { return }; let (tx, rx) = channel(); self.away = Some(rx); std::thread::spawn(move || { let r = f(&mut w.canvas); w.flush(); if let (Some(s), true) = (&mut w.sheet, r.is_some()) { s.settle(&w.canvas.img) } let _ = tx.send((w, r)); });
    }
    /// Takes it back if it's done, or waits for it. Says whether something new came with it.
    fn home(&mut self, wait: bool) -> bool {
        let Some(rx) = &self.away else { return false }; let Some((w, r)) = (if wait { rx.recv().ok() } else { rx.try_recv().ok() }) else { return false }; self.work = Some(w); self.away = None; if let Some(r) = r { self.radius = r } true
    }
    fn land(&mut self) {
        self.landed = true; self.born = now(); self.last = None; self.goo.setHidden(false); self.goo.setOpacity(1.); self.goo.setPosition(pt(self.frame.size.width / 2., self.frame.size.height / 2.)); self.home(true); if let Some(w) = &self.work { w.show(&self.goo) } self.card.setHidden(false);
        let (img, p) = (Art::Crumb(self.ammo).pic(), self.at);
        let flash = sprite(&self.host, Some(&Art::Flash.pic()), 200., 200.); let big = self.radius / 58.; self.host.insertSublayer_atIndex(&flash, 0); place(&flash, p, big, big, 0.); self.loose.push(Loose { l: flash, born: self.born, life: 1. / 12., at: Box::new(move |_| (p, (big, big), 0., 1.)) });
        for _ in 0..(12. + 14. * self.power.min(1.6)) as usize {
            let r = 10. + fastrand::f64() * 24.; let l = sprite(&self.host, Some(&img), r * 2., r * 2.); let (a, v, s) = (fastrand::f64() * 6.283, (300. + fastrand::f64() * 650.) * (0.5 + self.power), fastrand::f64() * 8. - 4.); let (c, q) = (a.cos() * v, a.sin() * v); l.setOpacity(0.);
            self.loose.push(Loose { l, born: self.born, life: 1.1, at: Box::new(move |t| { let t = t + 0.04; (pt(p.x + c * t, p.y + q * t - 1000. * t * t), (1., 1.), s * t, 1.) }) });
        }
    }
    fn beat(&mut self) -> Next {
        MOVED.set(true); let t = now(); let dt = (t - self.tick).min(0.04); self.tick = t; self.frames += 1; let mut next = Next::Stay;
        CATransaction::begin(); CATransaction::setDisableActions(true);
        self.loose.retain(|o| { let s = t - o.born; if s >= o.life { o.l.removeFromSuperlayer(); return false } let (p, k, r, a) = (o.at)(s); place(&o.l, p, k.0, k.1, r); o.l.setOpacity(a as f32); true });
        if !self.landed && t >= self.lands { self.land() }
        if self.landed { let c = mid(rect(0., 0., self.frame.size.width, self.frame.size.height));
            if let Some(s) = self.leaving { let k = ((t - s) / 0.45).min(1.); place(&self.goo, pt(c.x, c.y - k * k * self.frame.size.height), 1., 1., 0.); next = self.leave(t - s) }
            else { let n = ((t - self.born) * 12.) as usize; let k = if lively() > 0. { GROW[n.min(3)] } else { 1. }; self.card.setHidden((n < 2 && lively() > 0.) || (self.prize.is_none() && self.gift.is_none())); place(&self.goo, pt(self.at.x + (c.x - self.at.x) * k, self.at.y + (c.y - self.at.y) * k), k, k, 0.); next = self.step(t) }
            if let Some(p) = &mut self.prize { p.hop.to(0., 260., 9., dt); let l = lively() * if self.bare { 1. } else { 0. }; place(&self.card, pt(self.at.x, self.at.y + p.hop.x + l * (t * 1.8).sin() * 5.), 1., 1., l * (t * 1.2).sin() * 0.03) }
        }
        let age = t - self.born; let want = if self.landed && age < 2.1 && self.leaving.is_none() { let (look, at) = Look::say(self.says.clone(), 46., 2).pill(pt(self.at.x, (self.at.y + self.radius * 0.98).min(self.frame.size.height - 100.))); vec![Want { key: "says".into(), look, at }] } else if self.coming && self.leaving.is_none() { let (look, at) = Look::say("Catching…", 26., 1).pill(self.at); vec![Want { key: "coming".into(), look, at }] } else { vec![] };
        self.bits.want(want); self.bits.tick(dt, pt(-999., -999.), false); CATransaction::commit(); next
    }
    fn step(&mut self, t: f64) -> Next {
        let (m, age) = (pointer(), t - self.born); let p = pt(m.x - self.frame.origin.x, m.y - self.frame.origin.y); let mut fresh = self.home(false); let mut out = false;
        if let (Some(l), true) = (self.last, age > 0.3) { let d = gap(p, l); if d > 0.5 {
            let f = |p: CGPoint| (p.x as f32, p.y as f32); let n = pt((p.x - l.x) / d, (p.y - l.y) / d);
            if !self.bare { if let Some(w) = &self.work { self.dirt = w.canvas.dirty(f(pt(p.x + n.x * 66., p.y + n.y * 66.))) } let dirt = self.dirt; if dirt { self.gone += d } self.strokes.push((f(l), f(p))); self.push(p, n, d, dirt, t) } if self.gone > 190. { self.gone = 0.; play(Sound::Wipe(fastrand::u8(0..5))) }
            if let Some(g) = &mut self.gift { g.1.retain(|q| ink::seg(f(*q), f(l), f(p)) >= 58.) } // a bit is enough to find there's something in it
            if let (Some(z), None) = (&mut self.prize, self.due) { // counts as out once most of it has been rubbed, or touched if nothing covers it
                z.spots.retain(|q| ink::seg(f(*q), f(l), f(p)) >= 58.); let h = z.side / 2.; out = z.spots.len() < 18 || (self.bare && holds(rect(self.at.x - h, self.at.y - h, h * 2., h * 2.), p));
            }
        } }
        // Rubbed out right here, so it keeps up with your hand. While it's away melting the strokes wait, a few thousandths of a second.
        if let Some(w) = &mut self.work { let mut rubbed = false; for (a, b) in self.strokes.drain(..) { rubbed |= w.canvas.wipe(a, b) } if rubbed { w.flush(); fresh = true } if fresh { w.show(&self.goo) } }
        if out || self.due.is_some_and(|d| t > d) { self.due = None; return self.collect(t) }
        if self.gift.as_ref().is_some_and(|g| g.1.len() < 34) { return self.wonder(false) }
        if self.curl.as_ref().is_some_and(|c| t - c.fed > 0.16) { self.drop_curl() }
        self.last = Some(p); if self.bare { return Next::Stay }
        if let Some(s) = self.melting {
            let k = (t - s) * self.hurry; let n = ((t - s) * RUNS) as i32; if n != self.drawn && self.work.is_some() { self.drawn = n; self.lend(move |c| { c.melt(k as f32); None }) }
            if self.frames % 68 == 0 && k < 4.5 { play(Sound::Drip(fastrand::u8(0..5))) }
            if k > 5.2 { self.goo.setOpacity((1. - (k - 5.2) / 1.4).max(0.) as f32) }
            if k > 6.6 || (self.frames % 30 == 0 && self.left() < 0.01) { // all melted; files nobody scraped out stay until the pointer touches them
                if self.gift.is_some() { return self.wonder(true) } if self.coming { self.melting = None; self.bare = true; self.goo.setHidden(true); return Next::Stay }
                let Some(z) = &mut self.prize else { return Next::Close }; z.hop.v = 420.; self.melting = None; self.bare = true; self.goo.setHidden(true); play(Sound::Tada); return Next::Stay
            }
        } else if age > prefs::melt_after() { self.melting = Some(t); self.hurry = 1. }
        else if self.frames % 40 == 0 && self.left() < 0.35 { self.melting = Some(t); self.hurry = 2.2 } // mostly wiped: the rest gives up
        Next::Stay
    }
    fn left(&self) -> f32 { self.work.as_ref().map_or(1., |w| w.canvas.left()) }
    /// The scraped stuff doesn't vanish: it piles up in front of the pointer, sheds crumbs, and drops off when there's too much of it.
    fn push(&mut self, p: CGPoint, n: CGPoint, d: f64, dirt: bool, t: f64) {
        if !dirt && self.curl.is_none() { return } if self.curl.as_ref().is_some_and(|c| c.much > 1. || c.dir.0 * n.x + c.dir.1 * n.y < -0.2) { self.drop_curl() }
        if self.curl.is_none() { if !dirt { return } let l = sprite(&self.host, Some(&Art::Curl(self.ammo).pic()), 200., 200.); self.curl = Some(Curl { l, much: 0., dir: (n.x, n.y), crumb: 0., fed: t }) }
        let Some(c) = &mut self.curl else { return }; let k = (d / 40.).min(1.); c.dir = (c.dir.0 + (n.x - c.dir.0) * k, c.dir.1 + (n.y - c.dir.1) * k); let turn = (-c.dir.0).atan2(c.dir.1); let dir = c.dir;
        if dirt { c.much += d / 520.; c.crumb += d; c.fed = t } let much = c.much; let shed = c.crumb > if self.ammo == Ammo::Snowball { 26. } else { 60. }; if shed { c.crumb = 0. }
        place(&c.l, p, 0.88 + 0.14 * much, 0.80 + 0.34 * much, turn);
        if shed { let l = sprite(&self.host, Some(&Art::Crumb(self.ammo).pic()), 0., 0.); let r = 14. + fastrand::f64() * 20.; l.setBounds(rect(0., 0., r, r)); let (a, v) = ((fastrand::f64() - 0.5) * 1.6, 160. + fastrand::f64() * 260.); let (x, y) = (dir.0 * a.cos() - dir.1 * a.sin(), dir.0 * a.sin() + dir.1 * a.cos()); let o = pt(p.x + x * 76., p.y + y * 76.);
            self.loose.push(Loose { l, born: t, life: 1.1, at: Box::new(move |t| { (pt(o.x + x * v * t, o.y + y * v * t - 1000. * t * t), (1., 1.), a * 6. * t, 1.) }) }) }
    }
    fn drop_curl(&mut self) {
        let Some(c) = self.curl.take() else { return }; let (p, m) = (c.l.position(), 0.88 + 0.14 * c.much); let turn = (-c.dir.0).atan2(c.dir.1); let (x, y, s) = (c.dir.0 * 130., c.dir.1 * 130., if c.dir.0 > 0. { -1.6 } else { 1.6 });
        self.loose.push(Loose { l: c.l, born: now(), life: 1.3, at: Box::new(move |t| { (pt(p.x + x * t, p.y + y * t - 1100. * t * t), (m, m * (1. - 0.2 * t)), turn + s * t, 1.) }) });
    }
    /// There's something in here. Do you want it?
    fn wonder(&mut self, done: bool) -> Next { let Some((g, _)) = self.gift.take() else { return Next::Stay }; self.drop_curl(); self.card.setHidden(true); Next::Ask(g, pt(self.frame.origin.x + self.at.x, self.frame.origin.y + self.at.y), done) }
    /// Scraped out: straight to the files, and the rest of the mess gets out of the way.
    fn collect(&mut self, t: f64) -> Next { let f = self.prize.take().map(|p| p.files).unwrap_or_default(); self.leaving = Some(t); self.drop_curl(); play(Sound::Tada); if prefs::on("openOnScrape") { Next::Open(f) } else { Next::Stay } }
    fn leave(&mut self, s: f64) -> Next {
        let open = prefs::on("openOnScrape"); let life = if open { 0.45 } else { 0.7 }; if s > life { return Next::Close } let k = s / life;
        let (size, y, a) = if k < 0.45 { (1. + 0.25 * (k / 0.45 * 1.57).sin(), 40. * k, 1.) } else { let q = (k - 0.45) / 0.55; if open { (1.25 - 1.05 * q * q, 18., 1. - q) } else { (1.25 - 0.25 * q, 18. - q * q * (self.at.y + 260.), 1.) } };
        place(&self.card, pt(self.at.x, self.at.y + y), size, size, 0.); self.card.setOpacity(a as f32); Next::Stay
    }
}
enum Next { Stay, Close, Open(Vec<PathBuf>), /** And whether the mess is over with. */ Ask(Gift, CGPoint, bool) }
