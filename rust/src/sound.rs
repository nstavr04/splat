//! Cartoon sounds, worked out from maths, so there are no audio files or licences to track.
use std::f64::consts::{PI, TAU};
const RATE: f64 = 44100.;

fn make(seconds: f64, level: f64, mut f: impl FnMut(f64) -> f64) -> Vec<u8> {
    let n = (seconds * RATE) as usize;
    let v: Vec<f64> = (0..n).map(|i| f(i as f64 / RATE)).collect();
    let (peak, bytes) = (v.iter().fold(0.001f64, |a, b| a.max(b.abs())), (n * 2) as u32);
    let mut d = Vec::with_capacity(44 + n * 2);
    d.extend(b"RIFF"); d.extend((36 + bytes).to_le_bytes()); d.extend(b"WAVEfmt ");
    for x in [16u32, 1 | 1 << 16, 44100, 88200, 2 | 16 << 16] { d.extend(x.to_le_bytes()) }
    d.extend(b"data"); d.extend(bytes.to_le_bytes());
    for (i, x) in v.iter().enumerate() { // softened ends, so nothing clicks
        let edge = (i.min(n - 1 - i) as f64 / if i < n / 2 { 60. } else { 720. }).min(1.);
        d.extend(((x / peak * level * edge * 32000.) as i16).to_le_bytes());
    }
    d
}
/// A tone whose pitch can move without glitching.
struct Tone(f64);
impl Tone { fn at(&mut self, hz: f64) -> f64 { self.0 += TAU * hz / RATE; self.0.sin() } }
/// One round bubble pop that swoops upwards.
fn bloop(t: f64, start: f64, hz: f64, len: f64) -> f64 {
    let u = t - start; if u <= 0. || u >= len { return 0. }
    let k = u / len; (TAU * (hz * u + hz * 0.9 * u * k)).sin() * (k * PI).sin() * (1. - 0.4 * k)
}
fn noise() -> f64 { fastrand::f64() * 2. - 1. }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sound { Gulp, Stretch(u8), Boing, Incoming, Snow, Goo, Egg, Wipe(u8), Drip(u8), Tada, Snap, Fail, Pop }
use Sound::*;
impl Sound {
    pub fn splat(a: crate::art::Ammo) -> Sound { match a { crate::art::Ammo::Snowball => Snow, crate::art::Ammo::Egg => Egg, _ => Goo } }
    pub fn every() -> Vec<Sound> { [Snow, Goo, Egg, Incoming, Boing, Gulp, Tada, Snap, Fail, Pop].into_iter().chain((0..16).map(Stretch)).chain((0..5).map(Wipe)).chain((0..5).map(Drip)).collect() }
    pub fn wav(self) -> Vec<u8> {
        let (mut a, mut b) = (Tone(0.), Tone(0.));
        match self {
            Gulp => make(0.34, 0.8, |t| {
                let (hz, env) = if t < 0.13 { (330. - 1500. * t, (t / 0.13 * PI).sin()) } else { (135. + 1500. * (t - 0.13), (((t - 0.13) / 0.12).min(1.) * PI).sin()) };
                a.at(hz) * env * (1. - 0.9 * t) }),
            Stretch(i) => { let f = 210. * 2f64.powf(i as f64 / 7.5); make(0.11, 0.34, |t| { let k = t / 0.11; let x = a.at(f * (1. + 0.16 * k) + 14. * b.at(55.)); (x + 0.35 * x * x * x) * (k * PI).sin() }) }
            Boing => { let mut p = 0.; make(1.0, 0.8, |t| { // a jaw harp: the bright spot wobbles
                p += TAU * (104. + 34. * (-t * 9.).exp()) / RATE; let bright = 560. + 430. * (TAU * (6.5 * t + 3.5 * t * t)).sin() * (-t * 1.2).exp();
                let y: f64 = (1..=14).map(|k| { let g = (k as f64 * 104. - bright) / 210.; (k as f64 * p).sin() * (-g * g).exp() }).sum(); (y + 0.5 * p.sin()) * (-t * 3.4).exp() }) }
            Incoming => { let mut air = 0.; make(0.60, 0.34, |t| { let k = t / 0.60; air += (noise() - air) * 0.3; (a.at(1650. - 1050. * k * k + 26. * b.at(11.)) + 0.12 * air) * (0.3 + 0.7 * (k * PI).sin()) }) }
            Snow | Goo | Egg => {
                let (poof, crack) = (self == Snow, self == Egg); let (mut low, mut mid, mut grain) = (0., 0., 0.);
                let drops: Vec<_> = (0..if poof { 0 } else { 8 }).map(|i| (0.13 + i as f64 * 0.07 + fastrand::f64() * 0.03, 420. + 680. * fastrand::f64(), 0.05 + 0.04 * fastrand::f64(), 0.7 * 0.82f64.powi(i))).collect();
                make(if poof { 0.75 } else { 1.0 }, 0.97, |t| {
                    let n = noise(); low += (n - low) * 0.08; mid += (n - mid) * 0.35; let high = mid - low; // 0.5 to 3 kHz, where laptop speakers are loud
                    let mut y = high * 3.4 * (-t * 24.).exp() + a.at(240. * (-t * 14.).exp() + 90.) * (-t * 14.).exp() * 0.8;
                    if poof { if fastrand::f64() < 0.012 { grain = 1. } grain *= 0.985; y += high * (0.5 + 2.6 * grain) * (-t * 5.5).exp() * 1.3 } // snow crumbles
                    else { y += high * 2.6 * (0.5 + 0.5 * (TAU * (26. * t - 12. * t * t)).sin()) * (-t * 6.).exp() + bloop(t, 0.03, 380., 0.14) * 1.1 }
                    y += drops.iter().map(|d| bloop(t, d.0, d.1, d.2) * d.3).sum::<f64>();
                    if crack { for (s, g) in [(0., 1.), (0.018, 0.7), (0.041, 0.5)] { if t >= s { y += n * (-(t - s) * 260.).exp() * g * 1.6 } } }
                    (y * 2.4).tanh() })
            }
            Wipe(i) => { let f = 620. + i as f64 * 90.; make(0.13, 0.22, |t| { let k = t / 0.13; let x = a.at(f * if i % 2 == 0 { 1. + 0.45 * k } else { 1.45 - 0.45 * k }); (x + 0.25 * x * x * x) * (k * PI).sin() }) }
            Drip(i) => make(0.16, 0.3, |t| bloop(t, 0., 520. - i as f64 * 70., 0.15)),
            Pop => make(0.09, 0.28, |t| bloop(t, 0., 360., 0.08)),
            Tada => make(0.9, 0.5, |t| [(0., 784.), (0.09, 988.), (0.18, 1175.), (0.30, 1568.)].iter().map(|(s, f)| { let u: f64 = t - s; if u < 0. { 0. } else { ((TAU * f * u).sin() + 0.28 * (TAU * f * 3.01 * u).sin() * (-u * 18.).exp()) * (-u * 6.5).exp() } }).sum()),
            Snap => make(0.4, 0.8, |t| noise() * (-t * 130.).exp() + a.at(900. * (-t * 9.).exp() + 90.) * (-t * 9.).exp() * 0.8),
            Fail => { // wah, wah, wah, waaah
                let mut p = 0.; let notes = [(0., 0.24, 233.), (0.27, 0.24, 220.), (0.54, 0.24, 208.), (0.81, 0.75, 196.)];
                make(1.58, 0.5, |t| {
                    let n = notes.iter().rev().find(|n| t >= n.0).unwrap(); let u = t - n.0; if u >= n.1 { return 0. } let k = u / n.1;
                    p += TAU * (n.2 * (1. - 0.04 * k) + if n.1 > 0.5 { 7. * (TAU * 6. * u).sin() } else { 0. }) / RATE; let open = 0.35 + 0.65 * (k * PI).sin();
                    (1..=9).map(|h| (h as f64 * p).sin() / (h as f64).powf(1.9 - 1.2 * open)).sum::<f64>() * ((k * 6.).min(1.) * PI / 2.).sin() * (1. - k * k) })
            }
        }
    }
}
