//! Hand-painted signs: white boards with a black line round them, and big yellow shouting. Each hangs on its own springs, so it pops up, swells under the pointer and squashes when pressed.
use crate::{ink::{self, ink, letters, Image, Ink, Piece, P}, art::{PEN, SUN}, mac::*, pile};
use objc2::rc::Retained;
use objc2_app_kit::*;
use objc2_core_foundation::*;
use objc2_core_graphics::CGContext;
use objc2_quartz_core::*;
use std::{path::PathBuf, sync::Mutex};

#[derive(Clone, PartialEq, Debug)]
pub enum Icon { None, File(PathBuf) }
/// What a sign says. `weight` 0 is plain writing, 1 is painted capitals on a board, 2 is shouted without one. `cross` adds an × at the right.
#[derive(Clone, PartialEq, Debug)]
pub struct Look { pub text: String, pub size: f64, pub weight: u8, pub icon: Icon, pub cross: bool, pub left: bool }
impl Look {
    pub fn say(text: impl Into<String>, size: f64, weight: u8) -> Look { Look { text: text.into(), size, weight, icon: Icon::None, cross: false, left: false } }
    /// Painted by hand if it has all the letters, else in the nearest thing macOS has.
    fn painted(&self) -> Option<(Vec<Vec<P>>, f32)> { if self.weight == 0 { None } else { letters(&self.text, self.size as f32 * 0.80, 0.) } }
    /// A board just big enough for the words, centred on `at`.
    pub fn pill(self, at: CGPoint) -> (Look, CGRect) {
        let (w, h) = match self.painted() { Some((_, w)) => (w as f64, self.size * 0.8), None => { let z = words(&self.text, &font(self.size), &NSColor::blackColor()).size(); (z.width, z.height * 0.8) } };
        let (w, h) = (w + self.size * 1.5, h + self.size * 1.0); (self, rect(at.x - w / 2., at.y - h / 2., w, h))
    }
}
pub struct Want { pub key: String, pub look: Look, pub at: CGRect }

const PAD: f64 = 8.;
/// Shouted words painted ahead of time, since the big ones take longer than a frame.
static AHEAD: Mutex<Vec<(Look, usize, Image)>> = Mutex::new(vec![]);
pub fn prepare(all: Vec<Look>) {
    let all: Vec<_> = all.into_iter().map(|k| k.pill(pt(0., 0.))).filter(|k| !AHEAD.lock().unwrap().iter().any(|a| a.0 == k.0)).collect(); if all.is_empty() { return }
    std::thread::spawn(move || for (k, at) in all { let i = board(&k, at.size); let mut a = AHEAD.lock().unwrap(); if a.len() > 7 { a.remove(0); } a.push((k, at.size.width as usize, i)) });
}
fn paint(k: &Look, z: CGSize) -> Pic {
    let ready = AHEAD.lock().unwrap().iter().find(|a| a.0 == *k && a.1 == z.width as usize).map(|a| pic(&a.2)); let done = k.painted().is_some();
    if let (Some(p), true, true) = (&ready, done, k.icon == Icon::None) { return p.clone() } let o = ready.unwrap_or_else(|| pic(&board(k, z))); if done && k.icon == Icon::None { return o } let (w, h) = (z.width + PAD * 2., z.height + PAD * 2.);
    draw(w, h, 2., |c| {
        CGContext::draw_image(Some(c), rect(0., 0., w, h), Some(&o)); if let Icon::File(f) = &k.icon { pile::icon(f).drawInRect(rect(PAD + 9., h / 2. - 13., 26., 26.)) } if done { return }
        let (f, black) = (font(k.size), color(ink::LINE, 1.)); let a = PAD + if k.icon != Icon::None { 42. } else { 8. }; let room = w - PAD - a - if k.cross { 32. } else { 4. };
        let all: Vec<char> = k.text.chars().collect(); let mut n = all.len(); let mut t = words(&k.text, &f, &black); while t.size().width > room && n > 4 { n -= 1; let s: String = all[..n / 2].iter().chain(['…'].iter()).chain(&all[all.len() - (n - n / 2 - 1)..]).collect(); t = words(&s, &f, &black) }
        let s = t.size(); t.drawAtPoint(pt(if k.left { a } else { (w - s.width) / 2. }, (h - s.height) / 2.))
    })
}
fn board(k: &Look, z: CGSize) -> Image {
    let (w, h) = (z.width + PAD * 2., z.height + PAD * 2.); let mut o = Image::new((w * 2.) as usize, (h * 2.) as usize); let done = k.painted(); let shout = k.weight == 2 && done.is_some(); let seed = k.text.len() as f32;
    if !shout { o.ink(&[Piece::Rect((PAD as f32, PAD as f32), ((w - PAD) as f32, (h - PAD) as f32), 8.)], &Ink { seed, wob: 1.8, wave: 40., ..ink(0xFFFFFF, 3.6) }, 2., false) }
    if let Some((v, long)) = &done {
        let (x, y) = ((w as f32 - long) / 2., (h as f32 - k.size as f32 * 0.8) / 2.); let v: Vec<Vec<P>> = v.iter().map(|m| m.iter().map(|p| (p.0 + x, p.1 + y)).collect()).collect();
        if shout { let s: Vec<_> = v.iter().flat_map(|m| ink::line(m, k.size as f32 * 0.29)).collect(); o.ink(&s, &Ink { seed, wob: 0.8, ..ink(SUN, PEN) }, 2., false); o.ink(&s, &Ink { seed, wob: 0.8, ..ink::flat(SUN) }, 2., true) }
        else { o.pen(&v.iter().map(|m| &m[..]).collect::<Vec<_>>(), (k.size as f32 * 0.13).max(2.2), ink::LINE, 2., seed) }
    }
    if k.cross { let (x, y) = ((w - PAD - 18.) as f32, h as f32 / 2.); o.pen(&[&[(x - 4.5, y - 4.5), (x + 4.5, y + 4.5)], &[(x - 4.5, y + 4.5), (x + 4.5, y - 4.5)]], 3., crate::art::RED, 2., 0.) }
    o
}
struct Bit { key: String, look: Look, l: Retained<CALayer>, home: CGRect, x: Spring, y: Spring, s: Spring, dying: bool }
/// All the signs in one window. Say what you want each beat; they move, pop in and pop out on their own.
pub struct Bits { pub view: Retained<NSView>, all: Vec<Bit> }
impl Bits {
    pub fn new(frame: CGRect) -> Bits { Bits { view: layered(frame), all: vec![] } }
    pub fn poke(&mut self, key: &str) { for b in self.all.iter_mut().filter(|b| b.key == key) { b.s.v -= 5. } }
    pub fn want(&mut self, want: Vec<Want>) {
        for b in &mut self.all { b.dying = !want.iter().any(|w| w.key == b.key) }
        for w in want {
            let (z, c) = (w.at.size, mid(w.at)); if !self.all.iter().any(|b| b.key == w.key) {
                let l = sprite(&self.view.layer().unwrap(), Some(&paint(&w.look, z)), z.width + PAD * 2., z.height + PAD * 2.);
                self.all.push(Bit { key: w.key.clone(), look: w.look.clone(), l, home: w.at, x: Spring::at(c.x), y: Spring::at(c.y), s: Spring::at(0.45), dying: false });
            }
            let b = self.all.iter_mut().find(|b| b.key == w.key).unwrap(); if b.look != w.look || (b.home.size.width - z.width).abs() > 0.5 { b.l.setBounds(rect(0., 0., z.width + PAD * 2., z.height + PAD * 2.)); show(&b.l, Some(&paint(&w.look, z))); b.look = w.look } b.home = w.at;
        }
    }
    pub fn tick(&mut self, dt: f64, p: CGPoint, down: bool) {
        for b in &mut self.all {
            let c = mid(b.home); let over = !b.dying && holds(b.home, p); let (k, z) = if lively() > 0. { (300., 17.) } else { (400., 40.) };
            b.x.to(c.x, k, z, dt); b.y.to(c.y, k, z, dt); b.s.to(if b.dying { 0. } else if over && down { 0.94 } else if over { 1.05 } else { 1. }, k * 1.4, z, dt);
            let j = (b.s.v * 0.03).clamp(-0.15, 0.15) * lively(); place(&b.l, pt(b.x.x, b.y.x), b.s.x.max(0.) * (1. + j), b.s.x.max(0.) * (1. - j), 0.);
        }
        self.all.retain(|b| { let gone = b.dying && b.s.x < 0.35; if gone { b.l.removeFromSuperlayer() } !gone });
    }
}
