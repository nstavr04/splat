//! Ink, made from maths: flat colour inside, one even black line around it, and a wobble so it looks drawn by hand.
pub type P = (f32, f32);
type Box4 = (f32, f32, f32, f32);
/// The line colour: not quite black.
pub const LINE: u32 = 0x120E12;

/// Premultiplied RGBA, top row first.
#[derive(Clone)]
pub struct Image { pub w: usize, pub h: usize, pub px: Vec<u32> }

/// One simple piece of a shape, in points, y up. Pieces are merged. A cone is a line that can be thicker at one end.
pub enum Piece { Oval(P, f32, f32, f32), Cone(P, P, f32, f32), Rect(P, P, f32), Poly(Vec<P>) }
pub fn ball(x: f32, y: f32, r: f32) -> Piece { Piece::Oval((x, y), r, r, 0.) }

/// `line` is how thick the outline is, `wob` how far it strays, `wave` how long each stray is, `goo` how much the pieces run together, `seed` which drawing this is.
#[derive(Clone, Copy)]
pub struct Ink { pub fill: u32, pub edge: u32, pub line: f32, pub wob: f32, pub wave: f32, pub goo: f32, pub seed: f32 }
pub const fn ink(fill: u32, line: f32) -> Ink { Ink { fill, edge: LINE, line, wob: 1.6, wave: 26., goo: 0., seed: 0. } }
pub const fn flat(fill: u32) -> Ink { ink(fill, 0.) }

pub fn seg(p: P, a: P, b: P) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let k = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0., 1.);
    (p.0 - a.0 - dx * k).hypot(p.1 - a.1 - dy * k)
}
impl Piece {
    fn bounds(&self) -> Box4 {
        match self {
            Piece::Oval(c, a, b, _) => { let r = a.max(*b); (c.0 - r, c.1 - r, c.0 + r, c.1 + r) }
            Piece::Cone(a, b, r, q) => { let r = r.max(*q); (a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r) }
            Piece::Rect(a, b, _) => (a.0, a.1, b.0, b.1),
            Piece::Poly(v) => v.iter().fold((1e9, 1e9, -1e9, -1e9), |m, p| (p.0.min(m.0), p.1.min(m.1), p.0.max(m.2), p.1.max(m.3))),
        }
    }
    /// Distance to the outline: negative inside.
    fn dist(&self, x: f32, y: f32) -> f32 {
        match self {
            Piece::Cone(a, b, r, q) => {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1); let k = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0., 1.);
                (x - a.0 - dx * k).hypot(y - a.1 - dy * k) - r - (q - r) * k
            }
            Piece::Oval(c, a, b, t) => {
                let (dx, dy) = (x - c.0, y - c.1);
                if a == b { return dx.hypot(dy) - a }
                let (s, k) = t.sin_cos();
                let (u, v) = (dx * k + dy * s, dy * k - dx * s);
                let (k0, k1) = ((u / a).hypot(v / b), (u / (a * a)).hypot(v / (b * b)));
                if k1 < 1e-6 { -a.min(*b) } else { k0 * (k0 - 1.) / k1 }
            }
            Piece::Rect(a, b, r) => {
                let dx = (x - (a.0 + b.0) / 2.).abs() - (b.0 - a.0) / 2. + r;
                let dy = (y - (a.1 + b.1) / 2.).abs() - (b.1 - a.1) / 2. + r;
                dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - r
            }
            Piece::Poly(v) => {
                let (mut d, mut inside) = (f32::MAX, false);
                for i in 0..v.len() {
                    let (a, b) = (v[i], v[(i + 1) % v.len()]);
                    d = d.min(seg((x, y), a, b));
                    if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { inside = !inside }
                }
                if inside { -d } else { d }
            }
        }
    }
}

/// Splits rows between threads.
pub fn rows<T: Send>(data: &mut [T], w: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    if data.len() < 20_000 { for (y, r) in data.chunks_mut(w).enumerate() { f(y, r) } return }
    let n = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let each = (data.len() / w).div_ceil(n).max(1);
    std::thread::scope(|s| for (i, part) in data.chunks_mut(each * w).enumerate() {
        let f = &f;
        s.spawn(move || for (y, r) in part.chunks_mut(w).enumerate() { f(i * each + y, r) });
    });
}
pub fn hash(x: i32, y: i32) -> f32 {
    let h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)) as u32;
    let h = (h ^ h >> 13).wrapping_mul(1274126177);
    ((h ^ h >> 16) & 0xffff) as f32 / 65535.
}
/// Smooth lumps, 0 to 1.
pub fn lumps(x: f32, y: f32) -> f32 {
    let s = |t: f32| t * t * (3. - 2. * t);
    let (i, j) = (x.floor(), y.floor());
    let (u, v, i, j) = (s(x - i), s(y - j), i as i32, j as i32);
    let mix = |j| { let a = hash(i, j); a + (hash(i + 1, j) - a) * u };
    let a = mix(j); a + (mix(j + 1) - a) * v
}
/// Every channel times a/256.
#[inline] pub fn mul(c: u32, a: u32) -> u32 { ((c & 0xff00ff) * a >> 8 & 0xff00ff) | ((c >> 8 & 0xff00ff) * a & 0xff00ff00) }
#[inline] pub fn over(d: u32, s: u32) -> u32 { s.wrapping_add(mul(d, 256 - (s >> 24) - (s >> 31))) }

/// 0xRRGGBB, `a` of 0 to 1 solid, as a pixel.
fn dye(c: u32, a: f32) -> u32 { let k = (a * 256.) as u32; mul((c >> 16 & 255) | (c & 0xff00) | (c & 255) << 16 | 0xff000000, k) }

/// A smooth line through points, as pieces of width `w`.
pub fn line(p: &[P], w: f32) -> Vec<Piece> {
    let at = |i: isize| p[i.clamp(0, p.len() as isize - 1) as usize]; let mut v = vec![p[0]];
    if p.len() == 2 { v.push(p[1]) } else { for i in 0..p.len() as isize - 1 { let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2)); for k in 1..=8 { let t = k as f32 / 8.;
        let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2. * b + (c - a) * t + (2. * a - 5. * b + 4. * c - d) * t * t + (3. * b - a - 3. * c + d) * t * t * t); v.push((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1))) } } }
    if v.len() == 1 { return vec![ball(v[0].0, v[0].1, w / 2.)] } v.windows(2).map(|s| Piece::Cone(s[0], s[1], w / 2., w / 2.)).collect()
}

impl Image {
    pub fn new(w: usize, h: usize) -> Image { Image { w, h, px: vec![0; w * h] } }
    /// Draws `shape`. `ds` is this picture's pixels per point; `inside` keeps it to the colour that's already there.
    pub fn ink(&mut self, shape: &[Piece], i: &Ink, ds: f32, inside: bool) {
        let (w, h) = (self.w, self.h as f32 / ds); let m = i.line / 2. + i.wob + i.goo + 2. / ds; let near: Vec<_> = shape.iter().map(|s| { let b = s.bounds(); (s, (b.0 - m, b.1 - m, b.2 + m, b.3 + m)) }).collect();
        let (lo, hi) = near.iter().fold((1e9f32, -1e9f32), |a, n| (a.0.min(n.1.1), a.1.max(n.1.3))); let top = ((h - hi) * ds).max(0.) as usize; let bot = (((h - lo) * ds).max(0.) as usize + 1).min(self.h); if top >= bot { return }
        rows(&mut self.px[top * w..bot * w], w, |r, row| {
            let y = h - ((top + r) as f32 + 0.5) / ds; let here: Vec<_> = near.iter().filter(|n| y > n.1.1 && y < n.1.3).collect(); if here.is_empty() { return } let mut few = vec![];
            for (n, part) in row.chunks_mut(32).enumerate() {
                let (a, b) = ((n * 32) as f32 / ds, (n * 32 + 32) as f32 / ds); few.clear(); few.extend(here.iter().filter(|n| b > n.1.0 && a < n.1.2).map(|n| n.0)); if few.is_empty() { continue }
                for (x, px) in part.iter_mut().enumerate() {
                    let x = ((n * 32 + x) as f32 + 0.5) / ds; let (u, v) = (x / i.wave + i.seed * 7.3, y / i.wave - i.seed * 3.1);
                    let (x, y) = if i.wob > 0. { (x + i.wob * 2. * (lumps(u, v) - 0.5), y + i.wob * 2. * (lumps(u + 31., v + 17.) - 0.5)) } else { (x, y) };
                    let mut d = 1e9f32; for s in &few { let e = s.dist(x, y); d = if i.goo > 0. { let k = (i.goo - (d - e).abs()).max(0.) / i.goo; d.min(e) - k * k * i.goo * 0.25 } else { d.min(e) } }
                    let half = i.line * 0.5; let out = (0.5 - (d - half) * ds).clamp(0., 1.); if out <= 0. { continue } let core = if half > 0. { (0.5 - (d + half) * ds).clamp(0., 1.) } else { 1. };
                    let mut c = if core >= 1. { dye(i.fill, out) } else { dye(i.edge, out * (1. - core)).wrapping_add(dye(i.fill, out * core)) }; if inside { let lit = (*px & 255).max(*px >> 8 & 255).max(*px >> 16 & 255); c = mul(c, (((*px >> 24) + (*px >> 31)) * lit.saturating_sub(40).min(64)) >> 6) } *px = over(*px, c); // never over a line
                }
            }
        });
    }
    /// Loose pen marks.
    pub fn pen(&mut self, marks: &[&[P]], w: f32, c: u32, ds: f32, seed: f32) { self.scratch(marks, w, c, ds, seed, false) }
    /// The same, but `inside` keeps them on what's already there.
    pub fn scratch(&mut self, marks: &[&[P]], w: f32, c: u32, ds: f32, seed: f32, inside: bool) { let v: Vec<_> = marks.iter().flat_map(|m| line(m, w)).collect(); self.ink(&v, &Ink { seed, wob: 0.8, ..flat(c) }, ds, inside) }
    /// Draws a picture centred at (cx, cy) in pixels from the top left. `inside` keeps it within what's already there.
    #[allow(clippy::too_many_arguments)]
    pub fn blit(&mut self, s: &Image, cx: f32, cy: f32, sx: f32, sy: f32, rot: f32, alpha: f32, inside: bool) {
        let ((sn, cs), w, al) = (rot.sin_cos(), self.w, (alpha * 256.) as u32);
        let (hw, hh) = (s.w as f32 * sx / 2., s.h as f32 * sy / 2.);
        let (ex, ey) = (hw * cs.abs() + hh * sn.abs(), hw * sn.abs() + hh * cs.abs());
        let (top, bot) = ((cy - ey).floor().max(0.) as usize, ((cy + ey).ceil().max(0.) as usize).min(self.h));
        let (l, r) = ((cx - ex).floor().max(0.) as usize, ((cx + ex).ceil().max(0.) as usize).min(w));
        if top >= bot || l >= r || s.px.is_empty() { return }
        let at = |i: isize, j: isize| if i < 0 || j < 0 || i >= s.w as isize || j >= s.h as isize { 0 } else { s.px[j as usize * s.w + i as usize] };
        rows(&mut self.px[top * w..bot * w], w, |y, row| {
            let dy = (y + top) as f32 + 0.5 - cy;
            for (x, d) in row.iter_mut().enumerate().take(r).skip(l) {
                let dx = x as f32 + 0.5 - cx;
                let u = (dx * cs + dy * sn) / sx + s.w as f32 / 2. - 0.5;
                let v = (dy * cs - dx * sn) / sy + s.h as f32 / 2. - 0.5;
                if u < -1. || v < -1. || u > s.w as f32 || v > s.h as f32 { continue }
                let (i, j) = (u.floor(), v.floor());
                let (fu, fv, i, j) = (((u - i) * 256.) as u32, ((v - j) * 256.) as u32, i as isize, j as isize);
                let a = mul(at(i, j), 256 - fu) + mul(at(i + 1, j), fu);
                let b = mul(at(i, j + 1), 256 - fu) + mul(at(i + 1, j + 1), fu);
                let mut c = mul(mul(a, 256 - fv) + mul(b, fv), al);
                if inside { c = mul(c, (*d >> 24) + (*d >> 31)) }
                *d = over(*d, c);
            }
        });
    }
}


// MARK: Hand lettering
/// Every letter as pen strokes on a grid 8 high. "~" strokes are curves.
fn glyph(c: char) -> Option<(f32, &'static str)> { Some(match c {
    'A' => (6., "003860 1353"), 'B' => (6., "0008 ~0848564404 ~0454623000"), 'C' => (6., "~57381704113051"), 'D' => (6., "0008 ~0847644100"), 'E' => (5., "58080050 0444"), 'F' => (5., "580800 0444"),
    'G' => (6., "~5738170411305163 6333"), 'H' => (6., "0008 6068 0464"), 'I' => (2., "1018"), 'J' => (5., "~5853413002"), 'K' => (6., "0008 5803 2460"), 'L' => (5., "080050"), 'M' => (8., "0018437880"), 'N' => (6., "00086068"), 'O' => (6., "~381704113051645738"),
    'P' => (6., "0008 ~0848564404"), 'Q' => (7., "~381704113051645738 4260"), 'R' => (6., "0008 ~0848564404 3460"), 'S' => (6., "~573816345230 ~523001"), 'T' => (6., "0868 3830"), 'U' => (6., "~080311305163 6368"), 'V' => (6., "083068"), 'W' => (8., "0820466088"),
    'X' => (6., "0860 6800"), 'Y' => (6., "083468 3430"), 'Z' => (6., "08680060"), '0' => (5., "~281704112041544728"), '1' => (3., "062820"), '2' => (6., "~063857552200 0060"), '3' => (6., "~0748563414 ~3454523001"), '4' => (6., "50580363"),
    '5' => (6., "581815 ~154553412001"), '6' => (6., "~583715031050534514"), '7' => (6., "086820"), '8' => (6., "~38575534151738 ~34535130111334"), '9' => (6., "~563415173857563210"), '!' => (2., "1813 1010"), '?' => (6., "~063857443332 3030"), '.' => (2., "1010"), ',' => (2., "1100"),
    '\'' | '\u{2019}' => (2., "1816"), '\u{2026}' => (5., "0000 2020 4040"), '-' => (4., "0434"), '+' => (5., "0444 2226"), ':' => (2., "1515 1111"), ' ' => (3., ""), _ => return None }) }
/// Words as pen strokes, capitals `size` high, starting at (0, 0). None if there's a letter it can't write.
pub fn letters(s: &str, size: f32, seed: f32) -> Option<(Vec<Vec<P>>, f32)> {
    let (mut x, mut v, k) = (0., vec![], size / 8.);
    for (i, c) in s.chars().flat_map(char::to_uppercase).enumerate() {
        let (w, d) = glyph(c)?; let j = |n: i32| hash(i as i32 * 5 + n, 40 + (seed * 9.) as i32) - 0.5; let (up, turn, big) = (j(0) * size * 0.10, j(1) * 0.12, 1. + j(2) * 0.10); // no two letters sit quite the same
        for m in d.split(' ').filter(|m| !m.is_empty()) {
            let round = m.starts_with('~'); let n: Vec<f32> = m.trim_start_matches('~').bytes().map(|b| (b - b'0') as f32).collect();
            let p: Vec<P> = n.chunks(2).map(|q| { let (a, b) = ((q[0] - w / 2.) * k * big * 0.92, q[1] * k * big); (x + w * k / 2. + a - b * turn, up + b + a * turn) }).collect();
            if round { v.push(p) } else if p.len() == 2 && p[0] == p[1] { v.push(vec![p[0]]) } else { for q in p.windows(2) { v.push(q.to_vec()) } }
        } x += (w + 2.3) * k;
    } Some((v, (x - 2.3 * k).max(0.)))
}
