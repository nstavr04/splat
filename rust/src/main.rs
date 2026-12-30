mod app; mod art; mod bonjour; mod checks; mod hello; mod hotkey; mod identity; mod ink; mod install; mod knock; mod mac; mod mess; mod net; mod parcel; mod pile; mod prefs; mod settings; mod signs; mod sheet;
mod sling;
mod stock; mod sound; mod uicheck; mod update; mod web;
/// The app, unless a check is asked for. `--art DIR` draws everything and writes every sound to a folder, so it can be looked at.
fn main() {
    prefs::start();
    if let Some(d) = checks::arg("--ui") { return uicheck::run(&d) }
    if let Some(d) = checks::arg("--site") { return site(&d) }
    if let Some(d) = checks::arg("--disk") { for (n, k) in [("disk.png", 1.), ("disk@2x.png", 2.)] { mac::save_png(&mac::pic(&art::disk(k)), &format!("{d}/{n}")) } return }
    let Some(d) = checks::arg("--art") else { return if checks::arg("--catch").or(checks::arg("--throw")).is_some() { checks::run() } else if install::loose().is_none() && update::apply() { return } else { app::run() } }; let mut sheet = ink::Image::new(1760, 1560);
    let mut stamp = |i: &ink::Image, x: f32, y: f32, s: f32| sheet.blit(i, x, y, s, s, 0., 1., false);
    for (k, a) in art::ALL.into_iter().enumerate() {
        stamp(&a.toy(5., 0), 110. + k as f32 * 210., 110., 0.5);
        let mut c = art::Canvas::new(1512., 982., 2.); let t = std::time::Instant::now(); c.splat(a, (756., 530.), 0.9, 240.); c.draw(); let paint = t.elapsed();
        stamp(&c.img, 220. + k as f32 * 440., 400., 0.143); let t = std::time::Instant::now(); c.wipe((300., 700.), (640., 640.)); c.draw(); let wipe = t.elapsed();
        let t = std::time::Instant::now(); for n in 0..36 { c.melt(n as f32 / 12.); c.draw(); } println!("{a:?}: paint {paint:?}, wipe {wipe:?}, melt {:?} a drawing, {:.0}% left", t.elapsed() / 36, c.left() * 100.); stamp(&c.img, 220. + k as f32 * 440., 700., 0.143);
        stamp(&a.crumb(), 900. + k as f32 * 60., 60., 0.6); stamp(&a.curl(), 1300. + k as f32 * 130., 1000., 0.4);
    }
    stamp(&art::stall(), 300., 1080., 0.6); stamp(&art::arm(0), 660., 1100., 0.6); stamp(&art::patch(), 800., 960., 0.7); for (k, c) in [art::RED, art::BLUE, art::SUN].into_iter().enumerate() { stamp(&art::sign(c, 0xFFFFFF), 800. + k as f32 * 150., 1100., 0.6) }
    for k in 0..3 { stamp(&art::puff(k), 780. + k as f32 * 120., 1260., 0.6) } stamp(&art::sweat(), 1130., 1260., 1.); stamp(&art::burst(art::SUN, 12, 5.), 1260., 1260., 0.5); stamp(&art::dot(), 1180., 1260., 1.); stamp(&art::icon(), 1560., 1260., 0.35);
    let mut o = ink::Image::new(1700, 200); for (n, s) in ["ABCDEFGHIJKLMNOPQRSTUVWXYZ", "0123456789!?.,'…-+: MEGA SPLAT"].into_iter().enumerate() { let (v, _) = ink::letters(s, 24., 0.).unwrap(); let v: Vec<Vec<ink::P>> = v.into_iter().map(|m| m.into_iter().map(|p| (p.0 + 10., p.1 + 60. - n as f32 * 44.)).collect()).collect(); o.pen(&v.iter().map(|v| &v[..]).collect::<Vec<_>>(), 3.6, ink::LINE, 2., 0.) } stamp(&o, 860., 1460., 1.);
    std::fs::write(format!("{d}/icon.rgba"), art::icon().px.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).unwrap(); std::fs::write(format!("{d}/sheet.rgba"), sheet.px.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).unwrap();
    for s in sound::Sound::every() { std::fs::write(format!("{d}/{s:?}.wav"), s.wav()).unwrap() }
}
/// `--site DIR` writes the pictures the website is made of, straight from the app's own drawings.
fn site(d: &str) {
    fastrand::seed(4); let out = |n: &str, i: &ink::Image| std::fs::write(format!("{d}/{n}-{}x{}.rgba", i.w, i.h), i.px.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).unwrap();
    for a in art::ALL { let k = a.key(); out(&format!("toy_{k}"), &a.toy(5., 0)); out(&format!("curl_{k}"), &a.curl()); let mut c = art::Canvas::new(760., 620., 2.); c.splat(a, (380., 330.), 0.9, 0.); c.draw(); out(&format!("splat_{k}"), &c.img) }
    out("arm", &art::arm(0)); out("patch", &art::patch()); out("dot", &art::dot()); out("burst", &art::burst(art::SUN, 12, 5.)); out("icon", &art::icon()); out("sign", &art::sign(art::RED, 0xFFFFFF)); out("stall", &art::stall());
    for (n, t) in [("logo", "SPLAT"), ("mega", "MEGA SPLAT"), ("splatted", "YOU GOT SPLATTED!")] {
        let (v, w) = ink::letters(t, 64., 1.).unwrap(); let mut o = ink::Image::new((w as usize + 60) * 2, 248); let v: Vec<Vec<ink::P>> = v.into_iter().map(|m| m.into_iter().map(|p| (p.0 + 30., p.1 + 30.)).collect()).collect(); let m: Vec<_> = v.iter().map(|v| &v[..]).collect(); o.pen(&m, 22., ink::LINE, 2., 0.); o.pen(&m, 13., art::SUN, 2., 0.); out(n, &o) }
}
