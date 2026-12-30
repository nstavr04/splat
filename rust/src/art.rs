//! The things you throw, the mess they make, and the slingshot, all in ink: flat colours, one black line, a few loose marks.
use crate::ink::*;
use fastrand::f32 as rnd;
use std::f32::consts::TAU;

fn within(a: f32, b: f32) -> f32 { a + rnd() * (b - a) }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ammo { Snowball, Tomato, Egg, Slime }
pub const ALL: [Ammo; 4] = [Ammo::Snowball, Ammo::Tomato, Ammo::Egg, Ammo::Slime];

pub const RED: u32 = 0xFF5456;
pub const PINK: u32 = 0xFF9C98;
pub const LEAF: u32 = 0x5EC47A;
pub const SUN: u32 = 0xFFDB4D;
pub const SKY: u32 = 0xA6D4FF;
pub const BLUE: u32 = 0x5C86F0;
pub const CREAM: u32 = 0xFFF6DF;
pub const PALE: u32 = 0xA9C4FB;
const WOOD: u32 = 0xA9603F;
const GRAIN: u32 = 0x74391F;
const GOO: u32 = 0x86D545;
const MOSS: u32 = 0x5DB336;
/// How thick the line is on something the size of a splat.
pub const PEN: f32 = 4.5;
/// How many drawings there are of anything that's alive.
pub const TAKES: usize = 3;

fn oval(x: f32, y: f32, a: f32, b: f32, t: f32) -> Piece { Piece::Oval((x, y), a, b, t) }
fn moved(p: &[P], o: P, k: f32, t: f32) -> Vec<P> { let (s, c) = t.sin_cos(); p.iter().map(|p| (o.0 + (p.0 * c - p.1 * s) * k, o.1 + (p.0 * s + p.1 * c) * k)).collect() }
/// The tomato's green top: a lumpy little star and a bent stalk. `k` is its size.
fn top(o: &mut Image, at: P, k: f32, t: f32, pen: f32, ds: f32, seed: f32) {
    let mut s = vec![ball(at.0, at.1, 9. * k)]; for i in 0..6 { let a = i as f32 / 6. * TAU + t; let r = if i % 2 == 0 { 19. } else { 16. } * k; s.push(Piece::Cone(at, (at.0 + a.cos() * r, at.1 + a.sin() * r * 0.8), 5. * k, 7.5 * k)) }
    o.ink(&s, &Ink { seed, ..ink(LEAF, pen) }, ds, false); let stalk = moved(&[(0., 0.), (3., 11.), (12., 22.)], at, k, t * 0.3); let v: Vec<_> = line(&stalk, 9. * k); o.ink(&v, &Ink { seed, ..ink(LEAF, pen) }, ds, false);
    o.ink(&line(&stalk[..2], 6. * k), &flat(LEAF), ds, false);
}

impl Ammo {
    pub fn key(self) -> &'static str { ["snowball", "tomato", "egg", "slime"][self as usize] }
    pub fn from(s: &str) -> Option<Ammo> { ALL.into_iter().find(|a| a.key() == s) }
    /// What it's mostly made of.
    fn body(self) -> u32 { [0xFFFFFF, RED, 0xFFFFFF, GOO][self as usize] }

    /// 390 × 390 pixels. `pen` is the line's thickness out of 130; `take` is which of the drawings.
    pub fn toy(self, pen: f32, take: usize) -> Image {
        let (mut o, seed) = (Image::new(390, 390), take as f32 + self as usize as f32 * 4.); let thin = pen * 0.72; let i = |c| Ink { seed, ..ink(c, pen) };
        match self {
            Ammo::Snowball => {
                let mut p = vec![ball(65., 62., 40.)]; for k in 0..9 { let a = k as f32 / 9. * TAU + 0.3; p.push(ball(65. + a.cos() * 34., 62. + a.sin() * 33., [15., 18., 14.][k % 3])) }
                o.ink(&p, &i(0xFFFFFF), 3., false); o.ink(&[oval(72., 30., 34., 9., 0.1), oval(98., 48., 9., 20., -0.4)], &Ink { seed, ..flat(0xDCE7FF) }, 3., true);
                o.pen(&[&[(36., 74.), (42., 82.), (51., 80.)], &[(56., 58.), (63., 65.), (72., 60.)], &[(82., 78.), (89., 83.), (95., 77.)], &[(38., 46.), (44., 51.), (51., 46.)], &[(80., 42.), (87., 47.)]], thin, PALE, 3., seed);
            }
            Ammo::Tomato => {
                o.ink(&[oval(65., 54., 50., 41., 0.), oval(41., 68., 28., 27., 0.3), oval(90., 67., 27., 27., -0.3), oval(65., 73., 24., 24., 0.)], &i(RED), 3., false); o.ink(&[oval(31., 72., 8.5, 5.5, 0.9), oval(43., 85., 4., 3., 0.4)], &Ink { seed, ..flat(PINK) }, 3., true);
                o.pen(&[&[(100., 36.), (106., 45.), (105., 56.)], &[(24., 44.), (28., 35.)], &[(52., 24.), (60., 20.), (66., 21.)], &[(84., 66.), (88., 58.)]], thin, LINE, 3., seed); o.pen(&[&[(36., 56.)], &[(42., 50.)], &[(92., 28.)]], thin * 1.1, LINE, 3., seed);
                top(&mut o, (65., 92.), 1., 0.5, pen, 3., seed);
            }
            Ammo::Egg => {
                let v: Vec<P> = (0..48).map(|k| { let a = k as f32 / 48. * TAU; let y = a.sin(); (66. + a.cos() * 42. * (1. - 0.17 * y), 61. + y * 51.) }).collect();
                o.ink(&[Piece::Poly(v)], &i(CREAM), 3., false); o.ink(&[oval(47., 82., 6., 12., -0.45), ball(42., 62., 3.5)], &flat(0xFFFFFF), 3., true);
                o.pen(&[&[(92., 78.), (84., 72.), (87., 64.), (78., 58.)], &[(48., 20.), (58., 17.), (70., 18.)]], thin, LINE, 3., seed); o.pen(&[&[(60., 40.)], &[(66., 36.)], &[(90., 40.)], &[(72., 98.)]], thin * 1.1, LINE, 3., seed);
            }
            Ammo::Slime => {
                let mut p = vec![oval(65., 72., 45., 39., 0.), oval(65., 52., 47., 20., 0.)]; for (x, y, r) in [(27., 28., 7.5), (47., 15., 9.), (68., 27., 7.), (86., 17., 8.), (104., 32., 7.)] { p.push(Piece::Cone((x, 52.), (x, y), r * 0.9, r)) }
                o.ink(&p, &Ink { goo: 9., ..i(GOO) }, 3., false); o.ink(&[oval(96., 62., 10., 26., 0.5)], &Ink { seed, ..flat(MOSS) }, 3., true); o.ink(&[oval(36., 88., 10., 6., 0.8), oval(49., 100., 4.5, 3.2, 0.3)], &flat(0xE2F8B4), 3., true);
                o.ink(&[ball(58., 60., 7.)], &ink(0xB4E86F, thin), 3., false); o.ink(&[ball(75., 78., 4.5)], &ink(0xB4E86F, thin), 3., false);
            }
        } o
    }
    /// What piles up in front of your pointer as you scrape: a fat lumpy lip around the front of a 72 point circle. 200 × 200 points at 2×, front at the top.
    pub fn curl(self) -> Image {
        let mut o = Image::new(400, 400); let at = |a: f32, r: f32| (100. + r * a.sin(), 100. + r * a.cos()); let mut v = vec![];
        for i in 0..9 { let a = (i as f32 - 4.) / 4. * 1.25; let t = (1. - (a / 1.5).powi(2)) * within(20., 27.) + 3.; let c = at(a, 66.); v.push(ball(c.0, c.1, t)) }
        o.ink(&v, &Ink { goo: if self == Ammo::Snowball { 0. } else { 10. }, ..ink(self.body(), PEN) }, 2., false);
        let marks: Vec<Vec<P>> = (0..4).map(|i| { let a = i as f32 * 0.5 - 0.8; vec![at(a, 60.), at(a + 0.1, 70.), at(a + 0.22, 66.)] }).collect(); let m: Vec<&[P]> = marks.iter().map(|m| &m[..]).collect();
        match self { Ammo::Snowball => o.pen(&m, 3.5, PALE, 2., 0.), Ammo::Egg => { let s: Vec<_> = (0..5).map(|i| { let c = at(i as f32 * 0.2 - 0.2, 68.); ball(c.0, c.1, 10.) }).collect(); o.ink(&s, &Ink { goo: 6., ..ink(SUN, 3.5) }, 2., false) }
            Ammo::Tomato => for i in 0..4 { let a = i as f32 * 0.55 - 0.8; o.ink(&[Piece::Oval(at(a, 70.), 5.5, 3.6, a)], &ink(SUN, 3.), 2., false) }, Ammo::Slime => o.ink(&[Piece::Oval(at(-0.5, 74.), 9., 4.5, 0.6), Piece::Oval(at(-0.2, 80.), 4., 3., 0.)], &flat(0xE2F8B4), 2., true) } o
    }
    pub fn crumb(self) -> Image { let mut o = Image::new(96, 96); o.ink(&[ball(24., 24., 17.)], &ink([0xFFFFFF, RED, SUN, GOO][self as usize], 4.6), 2., false); if self != Ammo::Snowball { o.ink(&[oval(18., 30., 4., 2.6, 0.7)], &flat([0, PINK, 0xFFF3B0, 0xE2F8B4][self as usize]), 2., true) } o }

    /// Covers `o` (`ds` pixels per point) in mess centred on `p`. Returns the splat's radius.
    fn paint(self, o: &mut Image, ds: f32, p: P, power: f32) -> f32 {
        let (w, h) = (o.w as f32 / ds, o.h as f32 / ds); let r = w.min(h) * (0.19 + 0.11 * power); let (turn, seed) = (within(0., 6.), within(0., 50.)); let big = |c, l| Ink { wave: r * 0.22, wob: r * 0.014, seed, ..ink(c, l) };
        let around = |lo: f32, hi: f32, a: f32| { let d = r * within(lo, hi); (p.0 + a.cos() * d, p.1 + a.sin() * d) };
        let mut fling = vec![]; for _ in 0..(9. + 13. * power) as usize { let (a, d, b) = (within(0., TAU), r * within(1.45, 2.7), r * within(0.022, 0.07)); let c = (p.0 + a.cos() * d * 1.25, p.1 + a.sin() * d); fling.push(oval(c.0, c.1, b * within(1., 1.7), b, a)) }
        if self == Ammo::Snowball {
            // One big cloud of it, puffs with a scallop each, and a drift along the bottom of the screen.
            let mut s = vec![ball(p.0, p.1, r * 0.9)]; for i in 0..14 { let a = turn + i as f32 / 14. * TAU; let c = around(0.84, 0.98, a); s.push(ball(p.0 + (c.0 - p.0) * 1.08, c.1, r * within(0.21, 0.31))) }
            let mut x = -30.; while x < w + 60. { let b = h * within(0.05, 0.085) * (0.6 + power * 0.8); s.push(ball(x, b * 0.05, b)); x += b * 1.35 }
            for f in &fling { if let Piece::Oval(c, _, b, _) = f { s.push(ball(c.0, c.1, *b)); s.push(ball(c.0 + b * 0.9, c.1 - b * 0.2, b * 0.75)) } }
            o.ink(&s, &big(0xFFFFFF, PEN), ds, false);
            let shade: Vec<_> = (0..7).map(|i| { let c = around(0.7, 0.95, -0.4 - i as f32 * 0.36); oval(c.0, c.1, r * 0.17, r * 0.10, i as f32) }).collect(); o.ink(&shade, &Ink { goo: r * 0.08, ..big(0xDCE7FF, 0.) }, ds, true);
            let puffs: Vec<Vec<P>> = (0..26).map(|i| { let (a, d) = (i as f32 * 2.4 + turn, 0.98 * ((i as f32 + 0.5) / 26.).sqrt()); let (c, k) = ((p.0 + a.cos() * d * r * 1.05, p.1 + a.sin() * d * r * 0.92), r * within(0.05, 0.10)); vec![(c.0 - k, c.1 - k * 0.2), (c.0 - k * 0.5, c.1 + k * 0.6), (c.0 + k * 0.3, c.1 + k * 0.6), (c.0 + k * 0.8, c.1), (c.0 + k * 1.2, c.1 + k * 0.4)] }).collect();
            o.pen(&puffs.iter().map(|v| &v[..]).collect::<Vec<_>>(), PEN * 0.9, PALE, ds, seed); return r;
        }
        // A fat middle with knobbly fingers all round it, a few drips, and drops flung off.
        let n = 11; let mut g = vec![ball(p.0, p.1, r * 0.76)];
        for i in 0..n {
            let a = turn + (i as f32 + within(-0.22, 0.22)) / n as f32 * TAU; let (reach, t) = (r * if i % 2 == 0 { within(1.10, 1.30) } else { within(0.90, 1.02) }, r * within(0.095, 0.14)); let at = |k: f32| (p.0 + a.cos() * reach * k * 1.06, p.1 + a.sin() * reach * k * 0.95);
            g.push(Piece::Cone(at(0.45), at(0.8), t * 1.9, t * 0.8)); g.push(Piece::Cone(at(0.8), at(1.), t * 0.8, t * 1.25));
        }
        for i in 0..3 { let (x, t) = (p.0 + r * (i as f32 * 0.42 - 0.42 + within(-0.1, 0.1)), r * within(0.05, 0.08)); let y = (p.1 - r * within(1.15, 1.5)).max(t * 2.); g.push(Piece::Cone((x, p.1 - r * 0.6), (x, y), t * 1.5, t)); g.push(ball(x, y, t * 1.35)) }
        o.ink(&g, &Ink { goo: r * 0.12, ..big(self.body(), PEN) }, ds, false); for f in fling { o.ink(&[f], &Ink { seed, ..ink(self.body(), PEN) }, ds, false) }
        // Loose marks, then what it's made of.
        let blobs = |n: usize, lo: f32, hi: f32, a: f32, b: f32| (0..n).map(|i| { let t = turn + i as f32 / n as f32 * TAU + within(-0.3, 0.3); let c = around(lo, hi, t); oval(c.0, c.1, r * within(a, b), r * within(a, b) * 0.7, t) }).collect::<Vec<_>>();
        let creases: Vec<Vec<P>> = (0..9).map(|i| { let a = turn + i as f32 / 9. * TAU + 0.2; vec![around(0.62, 0.64, a), around(0.70, 0.72, a + 0.05), around(0.80, 0.86, a - 0.02)] }).collect(); let creases: Vec<&[P]> = creases.iter().map(|v| &v[..]).collect();
        let shine = |o: &mut Image, c: u32| { let q = (p.0 - r * 0.50, p.1 + r * 0.46); o.ink(&[oval(q.0, q.1, r * 0.11, r * 0.06, 0.8), oval(q.0 + r * 0.15, q.1 + r * 0.12, r * 0.045, r * 0.032, 0.6)], &big(c, 0.), ds, true) };
        match self {
            Ammo::Tomato => {
                o.ink(&blobs(8, 0.52, 0.80, 0.08, 0.16), &big(0xFF7A74, 0.), ds, true); o.scratch(&creases, PEN * 0.8, LINE, ds, seed, true); shine(o, PINK);
                for i in 0..13 { let a = turn + i as f32 * 2.4; o.ink(&[Piece::Oval(around(0.48, 0.80, a), r * 0.042, r * 0.026, a)], &Ink { seed, ..ink(SUN, PEN * 0.75) }, ds, false) } top(o, (p.0 + r * 0.52, p.1 + r * 0.50), r / 105., -0.5, PEN, ds, seed);
            }
            Ammo::Egg => {
                o.ink(&blobs(7, 0.66, 0.92, 0.07, 0.15), &big(0xDCE7FF, 0.), ds, true); o.scratch(&creases[..5], PEN * 0.8, PALE, ds, seed, true);
                let mut y = vec![ball(p.0, p.1, r * 0.50)]; for i in 0..7 { let c = around(0.44, 0.54, turn + i as f32 / 7. * TAU); y.push(ball(c.0, c.1, r * within(0.09, 0.15))) } o.ink(&y, &Ink { goo: r * 0.05, ..big(SUN, PEN) }, ds, false); o.ink(&[oval(p.0 - r * 0.36, p.1 + r * 0.34, r * 0.09, r * 0.045, 0.8)], &big(0xFFF3B0, 0.), ds, true);
                for i in 0..5 { let a = turn + i as f32 * 1.3; let (c, s) = (around(0.72, 1.0, a), r * within(0.10, 0.17)); let v = [(-1., -0.4), (-0.7, 0.5), (0., 0.85), (0.75, 0.5), (1., -0.3), (0.55, 0.0), (0.25, -0.5), (-0.15, -0.05), (-0.5, -0.55)]; o.ink(&[Piece::Poly(moved(&v, c, s, a))], &Ink { seed, ..ink(CREAM, PEN * 0.9) }, ds, false) }
            }
            _ => {
                o.ink(&blobs(5, 0.62, 0.86, 0.05, 0.11), &big(MOSS, 0.), ds, true); shine(o, 0xE2F8B4);
                for b in blobs(7, 0.60, 0.84, 0.025, 0.055) { if let Piece::Oval(c, q, _, _) = b { o.ink(&[ball(c.0, c.1, q)], &Ink { seed, ..ink(0xB4E86F, PEN * 0.75) }, ds, false) } }
            }
        }
        r
    }
}

fn pens(m: &[Vec<P>]) -> Vec<&[P]> { m.iter().map(|v| &v[..]).collect() }
/// One arm of the slingshot, 80 × 380 points at 2×. Its end is at (40, 34) and it runs up from there, into the notch.
pub fn arm(take: usize) -> Image {
    let seed = take as f32 + 3.; let mut o = Image::new(160, 760); o.ink(&[Piece::Cone((40., 36.), (42., 200.), 19., 14.), Piece::Cone((42., 200.), (40., 380.), 14., 16.)], &Ink { seed, ..ink(WOOD, PEN) }, 2., false);
    o.pen(&[&[(34., 84.), (35., 110.), (32., 134.)], &[(46., 96.), (48., 128.), (45., 150.)], &[(37., 172.), (38., 204.)], &[(47., 226.), (46., 262.)], &[(35., 280.), (36., 320.)]], 3., GRAIN, 2., seed); o.pen(&[&[(42., 74.)], &[(38., 154.)], &[(44., 190.)]], 4., LINE, 2., seed);
    o.ink(&[Piece::Rect((15., 28.), (65., 58.), 10.)], &Ink { seed, ..ink(SUN, PEN) }, 2., false); o.pen(&[&[(19., 40.), (40., 36.), (61., 41.)], &[(20., 49.), (38., 47.), (60., 51.)]], 3., LINE, 2., seed); o
}
/// The patch the ball sits in, 120 × 60 points at 2×.
pub fn patch() -> Image { let mut o = Image::new(240, 120); let a = |k: f32, r: f32| { let t = (k - 0.5) * 2.1; (60. + (50. + r) * t.sin(), 66. - (46. + r) * t.cos()) }; let v: Vec<P> = (0..8).map(|i| a(i as f32 / 7., 0.)).collect(); o.ink(&line(&v, 20.), &ink(0x7A4632, PEN), 2., false); let s: Vec<Vec<P>> = (1..8).map(|i| vec![a(i as f32 / 9., 1.), a(i as f32 / 9. + 0.05, 1.)]).collect(); o.pen(&pens(&s), 2.6, CREAM, 2., 0.); o }
/// A round street sign, 120 × 120 points at 2×.
pub fn sign(rim: u32, face: u32) -> Image { let mut o = Image::new(240, 240); o.ink(&[ball(60., 60., 50.)], &ink(rim, PEN), 2., false); o.ink(&[ball(60., 60., 37.)], &ink(face, PEN * 0.75), 2., false); o.pen(&[&[(26., 82.)], &[(98., 48.)], &[(93., 40.)]], 3.6, LINE, 2., 0.); o }
/// The Applications folder, for the middle of a sign.
pub fn folder(o: &mut Image) { o.ink(&[Piece::Rect((38., 58.), (60., 82.), 4.), Piece::Rect((38., 42.), (82., 76.), 4.)], &ink(SKY, 3.6), 2., false); if let Some((v, w)) = letters("A", 17., 0.) { let v: Vec<Vec<P>> = v.into_iter().map(|m| m.into_iter().map(|p| (p.0 + 60. - w / 2., p.1 + 50.)).collect()).collect(); o.pen(&pens(&v), 3.4, LINE, 2., 0.) } }
/// What's behind Splat when you open the download, 560 × 400 points. The app itself sits in the middle, at (280, 215) from the top.
pub fn disk(ds: f32) -> Image {
    let (w, h) = (560., 400.); let mut o = Image::new((w * ds) as usize, (h * ds) as usize); o.px.fill(0xffFFD4A6); let c = (280., 178.);
    for i in 0..12 { let a = i as f32 / 12. * TAU + 0.1; let at = |a: f32| (c.0 + a.cos() * 600., c.1 + a.sin() * 600.); o.ink(&[Piece::Poly(vec![c, at(a), at(a + TAU / 24.)])], &flat(0xBBDFFF), ds, false) }
    let mut shout = |s: &str, size: f32, y: f32| if let Some((v, long)) = letters(s, size, 1.) { let v: Vec<Vec<P>> = v.into_iter().map(|m| m.into_iter().map(|p| (p.0 + (w - long) / 2., p.1 + y)).collect()).collect(); o.pen(&pens(&v), size * 0.34, LINE, ds, 0.); o.pen(&pens(&v), size * 0.2, SUN, ds, 0.) };
    shout("DOUBLE-CLICK ME", 34., 326.);
    for (x, k) in [(96., 1.), (464., -1.)] { let v: Vec<P> = [(0., 60.), (8., 22.), (44., 0.)].iter().map(|p| (x + p.0 * k, 200. + p.1)).collect(); let head = [(x + 28. * k, 217.), (x + 48. * k, 199.), (x + 26. * k, 186.)]; for (t, c) in [(17., LINE), (9., 0xFFFFFF)] { o.pen(&[&v, &head[..2], &head[1..]], t, c, ds, 1.) } }
    for (x, y, r) in [(40., 60., 13.), (70., 34., 7.), (520., 70., 11.), (492., 36., 16.), (36., 300., 8.), (528., 292., 9.)] { o.ink(&[ball(x, y, r)], &ink(RED, PEN), ds, false) } o
}
/// The dots that show where it's going, 24 × 24 points at 2×.
pub fn dot() -> Image { let mut o = Image::new(48, 48); o.ink(&[ball(12., 12., 8.)], &Ink { wob: 0.5, ..ink(0xFFFFFF, 3.4) }, 2., false); o }
/// A puff of dust in three drawings, 100 × 100 points at 2×: whole, breaking up, nearly gone.
pub fn puff(k: usize) -> Image {
    let mut o = Image::new(200, 200); let v: Vec<Piece> = match k { 0 => vec![ball(50., 50., 25.), ball(28., 46., 16.), ball(71., 44., 17.), ball(40., 68., 16.), ball(62., 68., 15.)], 1 => vec![ball(34., 40., 14.), ball(24., 48., 11.), ball(66., 38., 13.), ball(76., 46., 10.), ball(48., 74., 14.), ball(60., 78., 10.)], _ => vec![ball(22., 40., 7.), ball(78., 38., 6.), ball(48., 84., 7.)] };
    o.ink(&v, &Ink { seed: k as f32, ..ink(0xFFFFFF, PEN) }, 2., false); if k == 0 { o.pen(&[&[(38., 52.), (46., 58.), (54., 54.)]], 3.5, 0xD8D2C0, 2., 0.) } o
}
/// A bead of sweat, 40 × 40 points at 2×.
pub fn sweat() -> Image { let mut o = Image::new(80, 80); o.ink(&[Piece::Cone((20., 15.), (20., 31.), 9., 1.5)], &Ink { wob: 0.5, ..ink(SKY, 3.4) }, 2., false); o }
/// The flash behind a hit, or behind the ammo you've picked. 200 × 200 points at 2×.
pub fn burst(c: u32, points: usize, pen: f32) -> Image { let mut o = Image::new(400, 400); let n = points * 2; let v = (0..n).map(|i| { let a = i as f32 / n as f32 * TAU + 0.2; let r = if i % 2 == 0 { [94., 82., 90.][i / 2 % 3] } else { 60. }; (100. + a.cos() * r, 100. + a.sin() * r) }).collect(); o.ink(&[Piece::Poly(v)], &ink(c, pen), 2., false); o }

/// The stall the slingshot hangs in, `W` × `H` points at 2×, its top edge along the top of the screen: a striped awning, a blue back wall, and two little shelves on each side for the ammo.
pub const W: f32 = 328.;
pub const H: f32 = 212.;
/// Where each kind of ammo stands: how far from the middle and how far down. The lower ones sit closer in, so they curve round the ball.
pub const SPOTS: [P; 4] = [(-113., 82.), (-98., 150.), (113., 82.), (98., 150.)];
pub fn stall() -> Image {
    let mut o = Image::new((W * 2.) as usize, (H * 2.) as usize); let (y, m) = (|d: f32| H - d, W / 2.);
    let wall = |x: f32, d: f32| { let mut v: Vec<P> = (0..=16).map(|i| { let k = i as f32 / 8. - 1.; (m + x * k, y(d) + 26. * k.powi(4)) }).collect(); v.extend([(m + x, H + 20.), (m - x, H + 20.)]); Piece::Poly(v) };
    o.ink(&[wall(142., 200.)], &ink(0xCFE7FF, PEN), 2., false); o.ink(&[wall(129., 189.)], &Ink { edge: BLUE, ..ink(SKY, 3.) }, 2., false);
    // Scribbles on the wall, in a blue line so they stay behind.
    if let Some((v, w)) = letters("SPLAT", 12., 1.) { let v: Vec<Vec<P>> = v.into_iter().map(|v| v.into_iter().map(|p| (p.0 + m - 11. - w / 2., p.1 + y(176.))).collect()).collect(); o.pen(&pens(&v), 2.6, BLUE, 2., 1.) }
    // The little cog next to it opens Settings.
    let cog = |r: f32, a: f32| (m + 33. + r * a.cos(), y(170.) + r * a.sin()); let ring: Vec<P> = (0..=20).map(|i| cog(5.2, i as f32 * 0.31416)).collect(); let teeth: Vec<[P; 2]> = (0..8).map(|i| { let a = i as f32 * 0.7854 + 0.2; [cog(6.6, a), cog(8.4, a)] }).collect();
    o.pen(&std::iter::once(&ring[..]).chain(teeth.iter().map(|t| &t[..])).collect::<Vec<_>>(), 2.8, BLUE, 2., 0.);
    o.pen(&[&[(m - 66., y(66.)), (m - 58., y(58.))], &[(m - 58., y(70.)), (m - 50., y(62.))], &[(m + 54., y(66.)), (m + 61., y(59.)), (m + 68., y(65.))]], 3., BLUE, 2., 1.);
    for (x, d) in SPOTS { // each plank tips up a little at its outer end
        let plank = |k: f32, r: f32| { let v: Vec<P> = (0..=6).map(|i| { let q = i as f32 / 3. - 1.; let e = q * x.signum(); (m + x + q * 31., y(d + 29. + k) + 3. * e + 3. * e * e) }).collect(); v.windows(2).map(|s| Piece::Cone(s[0], s[1], r, r)).collect::<Vec<_>>() };
        o.ink(&plank(9., 6.), &ink(0x7A4632, PEN), 2., false); o.ink(&plank(2., 7.), &ink(WOOD, PEN), 2., false); o.pen(&[&[(m + x - 18., y(d + 31.)), (m + x + 8., y(d + 30.))]], 2.6, GRAIN, 2., x);
    }
    // The awning: stripes that end in scallops.
    let n = 11; let s = (W - 12.) / n as f32; for pass in 0..2 { for i in 0..n { if i % 2 != pass { continue } let x = 6. + s * i as f32; o.ink(&[Piece::Rect((x, y(35.)), (x + s, H + 20.), 0.), Piece::Oval((x + s / 2., y(35.)), s / 2., 12., 0.)], &Ink { wob: 1., ..ink(if pass == 0 { RED } else { 0xFFFFFF }, PEN) }, 2., false) } }
    o.pen(&[&[(8., y(34.)), (m, y(35.)), (W - 8., y(34.))]], 3., LINE, 2., 1.); o
}
/// The app's icon, 1024 pixels square with the usual gap round it.
pub fn icon() -> Image {
    fastrand::seed(11); let mut plate = Image::new(1024, 1024); plate.ink(&[Piece::Rect((100., 100.), (924., 924.), 186.)], &flat(SKY), 1., false); let mut o = Image::new(1024, 1024); let (p, seed) = ((512., 520.), 2.); let i = |c, l| Ink { seed, wave: 70., wob: 5., ..ink(c, l) };
    let mut g = vec![ball(p.0, p.1, 205.)]; for k in 0..11 { let a = k as f32 / 11. * TAU + 0.35; let (d, t) = (if k % 2 == 0 { 312. } else { 252. }, if k % 2 == 0 { 40. } else { 32. }); let at = |q: f32| (p.0 + a.cos() * d * q, p.1 + a.sin() * d * q); g.push(Piece::Cone(at(0.45), at(0.8), t * 1.9, t * 0.8)); g.push(Piece::Cone(at(0.8), at(1.), t * 0.8, t * 1.25)) }
    o.ink(&g, &Ink { goo: 40., ..i(RED, 22.) }, 1., false); for (x, y, r) in [(226., 800., 26.), (820., 250., 30.), (806., 826., 20.), (196., 300., 18.)] { o.ink(&[ball(x, y, r)], &i(RED, 20.), 1., false) } o.ink(&[oval(400., 640., 46., 26., 0.8), oval(462., 690., 19., 14., 0.6)], &i(PINK, 0.), 1., true);
    o.pen(&[&[(352., 440.), (330., 474.), (336., 514.)], &[(610., 352.), (650., 372.)], &[(672., 560.), (690., 590.)]], 18., LINE, 1., seed); for (x, y, a) in [(430., 400., 0.4), (560., 440., 1.4), (660., 470., 2.4), (390., 540., 2.9)] { o.ink(&[oval(x, y, 24., 15., a)], &i(SUN, 14.), 1., false) }
    top(&mut o, (572., 640.), 4.4, 0.5, 20., 1., seed); plate.blit(&o, 512., 512., 1., 1., 0., 1., true); plate
}

/// The mess on screen. Scraping rubs it out and melting lets it run, and either way the line is drawn again around whatever's left.
pub struct Canvas { pub img: Image, pub s: f32, mask: Vec<u8>, col: Vec<u32>, body: u32, start: usize, drip: Vec<f32>, grown: Vec<i32>, slid: i32, dirty: Option<[usize; 4]> }
/// Where to look around a pixel to know how close the edge is.
const RING: [(f32, f32); 12] = [(1., 0.), (0., 1.), (-1., 0.), (0., -1.), (0.87, 0.5), (0.5, 0.87), (-0.5, 0.87), (-0.87, 0.5), (-0.87, -0.5), (-0.5, -0.87), (0.5, -0.87), (0.87, -0.5)];
impl Canvas {
    /// `w` × `h` points at `s` pixels each.
    pub fn new(w: f64, h: f64, s: f64) -> Canvas { let (a, b) = (((w * s) as usize).max(1), ((h * s) as usize).max(1)); Canvas { img: Image::new(a, b), s: s as f32, mask: vec![0; a * b], col: vec![0; a * b], body: 0, start: 0, drip: vec![], grown: vec![], slid: 0, dirty: None } }
    /// The window is a gap in the middle where the files show through, `win` points across; 0 for none.
    pub fn splat(&mut self, a: Ammo, p: P, power: f32, win: f32) -> f32 {
        self.drip.clear(); let (w, h) = (self.img.w, self.img.h); let mut t = Image { w, h, px: std::mem::take(&mut self.col) }; let r = a.paint(&mut t, self.s, p, power); self.body = 0xff000000 | { let b = a.body(); (b >> 16 & 255) | (b & 0xff00) | (b & 255) << 16 };
        let (col, mask) = (&t.px, &mut self.mask); rows(mask, w, |y, row| for (x, m) in row.iter_mut().enumerate() { *m = (*m).max((col[y * w + x] >> 24) as u8) });
        // Slits too narrow for the line to go round are closed up.
        let was = self.mask.clone(); let ring = self.ring(1.1); let mut fat = vec![0u8; w * h]; { let m = &self.mask; rows(&mut fat, w, |y, row| for (x, f) in row.iter_mut().enumerate() { *f = m[y * w + x]; if *f == 255 { continue } for q in ring.chunks_exact(2) { let (i, j) = (x as isize + q[0], y as isize + q[1]); if i >= 0 && j >= 0 && i < w as isize && j < h as isize { *f = (*f).max(m[j as usize * w + i as usize]) } } }) }
        let fat = &fat; rows(&mut self.mask, w, |y, row| for (x, m) in row.iter_mut().enumerate() { if *m < 255 && fat[y * w + x] > 0 { *m = (*m).max(thin(fat, w, h, x, y, &ring)) } });
        // The outermost line isn't kept: it's worked out afresh each time, so it can follow the edge as that moves.
        let (mask, was, body, ring) = (&self.mask, &was, self.body, self.ring(1.7)); rows(&mut t.px, w, |y, row| for (x, c) in row.iter_mut().enumerate() { let i = y * w + x; if mask[i] > 0 && (was[i] < 250 || thin(was, w, h, x, y, &ring) < 250) { *c = body } });
        if win > 0. { self.window(&mut t, a, p, win) } self.col = t.px; self.touch([0, 0, w, h]); self.start = self.cells(); r
    }
    /// Only a smear is left over the files, with a line round it and a few blobs still hanging over their corners.
    fn window(&self, t: &mut Image, a: Ammo, p: P, win: f32) {
        let (s, w, h) = (self.s, t.w, t.h as f32 / self.s); let hole = |x: f32, y: f32| { let n = (x - p.0).atan2(y - p.1); (x - p.0).hypot((y - p.1) * 1.08) - win * (0.5 + 0.030 * (n * 5. + 1.).sin() + 0.022 * (n * 9.).sin()) };
        rows(&mut t.px, w, |y, row| { let py = h - (y as f32 + 0.5) / s; if (py - p.1).abs() > win { return } for (x, c) in row.iter_mut().enumerate() { let px = (x as f32 + 0.5) / s; if (px - p.0).abs() > win { continue }
            let d = hole(px, py); let (k, l) = ((0.5 - (d + PEN / 2.) * s).clamp(0., 1.), (0.5 - (d.abs() - PEN / 2.) * s).clamp(0., 1.)); if k > 0. { *c = mul(*c, 256 - (k * 226.) as u32) } if l > 0. { *c = over(*c, mul(0xff120E12, (l * 256.) as u32)) } } });
        for (i, (x, y, b)) in [(-0.42, 0.30, 0.115), (0.44, 0.16, 0.10), (0.30, -0.42, 0.12), (-0.34, -0.40, 0.085)].into_iter().enumerate() { let c = (p.0 + x * win, p.1 + y * win); let b = b * win; t.ink(&[ball(c.0, c.1, b), ball(c.0 + b * 0.9, c.1 + b * 0.3, b * 0.7), Piece::Cone(c, (c.0 - b * 0.2, c.1 - b * 1.7), b * 0.5, b * 0.42)], &Ink { goo: b * 0.4, seed: i as f32, ..ink(a.body(), PEN) }, s, false); if a != Ammo::Snowball { t.ink(&[oval(c.0 - b * 0.35, c.1 + b * 0.35, b * 0.26, b * 0.15, 0.8)], &flat(match a { Ammo::Tomato => PINK, Ammo::Slime => 0xE2F8B4, _ => 0xDCE7FF }), s, true) } }
    }
    fn ring(&self, k: f32) -> [isize; 24] { let mut r = [0; 24]; for (i, q) in RING.iter().enumerate() { r[i * 2] = (q.0 * PEN * self.s * k).round() as isize; r[i * 2 + 1] = (q.1 * PEN * self.s * k).round() as isize } r }
    fn touch(&mut self, b: [usize; 4]) { self.dirty = Some(self.dirty.map_or(b, |d| [d[0].min(b[0]), d[1].min(b[1]), d[2].max(b[2]), d[3].max(b[3])])) }
    /// Draws whatever changed, line and all. Says where, in pixels from the top left.
    pub fn draw(&mut self) -> Option<[usize; 4]> {
        let b = self.dirty.take()?; let (w, h, ring) = (self.img.w, self.img.h, self.ring(1.)); let (mask, col) = (&self.mask, &self.col); if b[1] >= b[3] || b[0] >= b[2] { return None }
        rows(&mut self.img.px[b[1] * w..b[3] * w], w, |y, row| { let y = y + b[1]; for x in b[0]..b[2] { let m = mask[y * w + x] as u32; row[x] = if m == 0 { 0 } else { let e = thin(mask, w, h, x, y, &ring) as u32; let c = col[y * w + x]; let c = if e == 255 { c } else { mul(0xff120E12, 256 - e).wrapping_add(mul(c, e)) }; if m == 255 { c } else { mul(c, m) } } } }); Some(b)
    }
    fn at(&self, p: P) -> Option<usize> { let (x, y) = (p.0 * self.s, self.img.h as f32 - p.1 * self.s); (x >= 0. && y >= 0. && (x as usize) < self.img.w && (y as usize) < self.img.h).then(|| y as usize * self.img.w + x as usize) }
    /// Says whether there was anything there to rub off.
    pub fn wipe(&mut self, a: P, b: P) -> bool {
        let mut hit = false;
        const R: f32 = 72.; let (s, w, h, m) = (self.s, self.img.w, self.img.h, R + 6.); let hp = h as f32 / s; let c = |v: f32, n: usize| ((v * s).max(0.) as usize).min(n);
        let (x0, x1, y0, y1) = (c(a.0.min(b.0) - m, w), c(a.0.max(b.0) + m, w), c(hp - a.1.max(b.1) - m, h), c(hp - a.1.min(b.1) + m, h));
        for y in y0..y1 { let py = hp - (y as f32 + 0.5) / s; for x in x0..x1 { let q = &mut self.mask[y * w + x]; if *q == 0 { continue } let px = (x as f32 + 0.5) / s; let d = seg((px, py), a, b) - R; if d > 5. { continue } let d = if d < -5. { d } else { d + 7. * (lumps(px / 17., py / 17.) - 0.5) }; let k = ((d * s + 0.5).clamp(0., 1.) * 255.) as u8; if k < *q { *q = k; hit = true } } } if !hit { return false }
        let e = (PEN * s) as usize + 2; self.touch([x0.saturating_sub(e), y0.saturating_sub(e), (x1 + e).min(w), (y1 + e).min(h)]); true
    }
    pub fn dirty(&self, p: P) -> bool { self.at(p).is_some_and(|i| self.mask[i] > 70) }
    fn cells(&self) -> usize { let k = (24. * self.s) as usize; (k / 2..self.img.h).step_by(k).map(|y| (k / 2..self.img.w).step_by(k).filter(|x| self.mask[y * self.img.w + x] > 70).count()).sum() }
    pub fn left(&self) -> f32 { if self.start == 0 { 0. } else { self.cells() as f32 / self.start as f32 } }
    /// Fat fingers grow out of every lower edge, then the whole lot slides down. `t` is seconds since it began.
    pub fn melt(&mut self, t: f32) {
        let (w, h) = (self.img.w, self.img.h);
        if self.drip.is_empty() {
            while self.drip.len() < w {
                let n = (within(46., 104.) * self.s) as usize; let a = 0.22 + 0.78 * rnd().powf(1.4);
                for i in 0..n { let u = i as f32 / (n - 1) as f32 * 2. - 1.; self.drip.push(a * (1. - u * u).max(0.).powf(0.36)) }
                for _ in 0..(within(12., 40.) * self.s) as usize { self.drip.push(0.) }
            }
            self.grown = vec![0; w]; self.slid = 0;
        }
        let k = h as f32 / 982.; let (all, reach) = (((8. * t + 17. * t.powf(2.5)) * k) as i32, 270. * (1. - (-t * 0.6).exp()) * k);
        let down = (all - self.slid).max(0) as usize; self.slid = all;
        let more: Vec<usize> = (0..w).map(|x| { let g = ((reach * self.drip[x]) as i32).max(self.grown[x]); let m = g - self.grown[x]; self.grown[x] = g; m as usize }).collect();
        let (mask, col, body) = (&mut self.mask, &mut self.col, self.body);
        for y in (0..h).rev() {
            if y < down { mask[y * w..(y + 1) * w].fill(0); continue }
            let s = y - down; mask.copy_within(s * w..(s + 1) * w, y * w); col.copy_within(s * w..(s + 1) * w, y * w);
            for (x, &m) in more.iter().enumerate() { let i = y * w + x; if m > 0 && s >= m && mask[i] < 255 && mask[(s - m) * w + x] >= 150 { mask[i] = 255; col[i] = body } } // empty, but goo just above: it runs down
        } self.touch([0, 0, w, h]);
    }
}
/// The least there is anywhere on a ring around this pixel: 255 well inside, 0 at the edge.
#[inline] fn thin(mask: &[u8], w: usize, h: usize, x: usize, y: usize, ring: &[isize; 24]) -> u8 { let mut e = 255; for q in ring.chunks_exact(2) { let (i, j) = (x as isize + q[0], y as isize + q[1]); if i < 0 || j < 0 || i >= w as isize || j >= h as isize { continue } e = e.min(mask[j as usize * w + i as usize]); if e == 0 { break } } e }
