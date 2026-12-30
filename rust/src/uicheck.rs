//! `--ui DIR --file F[,F2] --do practice|scrape|snap|notch|push|settings|shortcut|look`: plays the real windows with real events, over a painted backdrop and only its own windows are ever in a picture.
use crate::{app, checks::arg, hello, hotkey, install, knock, mac::*, mess, net::*, pile, settings, sling::{self, Target}};
use objc2::{rc::Retained, runtime::AnyObject, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::{CFArray, CFRetained, CGPoint};
use objc2_core_graphics::*;
use objc2_foundation::*;
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::atomic::Ordering::Relaxed};

fn mouse(t: NSEventType, p: CGPoint) {
    let Some(w) = sling::with(|s| s.panel.clone()) else { return println!("no slingshot to click") };
    let e = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(t, p, NSEventModifierFlags(0), NSProcessInfo::processInfo().systemUptime() + 0.01, w.windowNumber(), None, 0, 1, 1.).unwrap(); w.sendEvent(&e)
}
fn tap(p: CGPoint) { mouse(NSEventType::LeftMouseDown, p); mouse(NSEventType::LeftMouseUp, p) }
fn key(code: u16, s: &str, f: NSEventModifierFlags) -> Retained<NSEvent> { NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(NSEventType::KeyDown, pt(0., 0.), f, 0., 0, None, &ns(s), &ns(s), false, code).unwrap() }
fn quit() { FILM.with_borrow(|v| for (i, f) in v { save_png(i, f) }); std::process::exit(0) }
/// Stripes and blobs behind everything, dark or light, to check it reads on both.
fn backdrop(dark: bool) -> Retained<NSWindow> {
    let f = screen().unwrap().frame(); let w = unsafe { NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm()), f, NSWindowStyleMask::Borderless, NSBackingStoreType::Buffered, false) }; let v = layered(rect(0., 0., f.size.width, f.size.height));
    // A made-up wallpaper: dunes under a big sky.
    let sky = if dark { [0x171A3A, 0x3B2A63, 0x7A3F78, 0xC9627A] } else { [0xBFE0F5, 0xDDE9F2, 0xFBE3D0, 0xF7BFA0] }; let sand = if dark { [0x5B3568, 0x3D2756, 0x241A40, 0x141128] } else { [0xF2A98A, 0xE58A78, 0xC76B75, 0x9C5470] };
    let i = draw(f.size.width, f.size.height, 2., |_| { let (w, h) = (f.size.width, f.size.height); let c: Vec<_> = sky.iter().rev().map(|c| color(*c, 1.)).collect(); NSGradient::initWithColors(<NSGradient as objc2::AnyThread>::alloc(), &NSArray::from_retained_slice(&c)).unwrap().drawInRect_angle(rect(0., 0., w, h), 90.);
        color(if dark { 0xFFE9D0 } else { 0xFFFFFF }, 0.9).setFill(); NSBezierPath::bezierPathWithOvalInRect(rect(w * 0.76, h * 0.56, 120., 120.)).fill();
        for (k, c) in sand.iter().enumerate() { let p = NSBezierPath::bezierPath(); p.moveToPoint(pt(0., 0.)); for x in 0..=60 { let x = x as f64 / 60.; let k = k as f64; p.lineToPoint(pt(x * w, h * (0.44 - k * 0.11 + 0.055 * (x * (4. + k) + k * 1.9).sin() + 0.02 * (x * 9. + k).cos()))) } p.lineToPoint(pt(w, 0.)); p.closePath(); color(*c, 1.).setFill(); p.fill() } });
    show(&v.layer().unwrap(), Some(&i)); w.setContentView(Some(&v)); unsafe { w.setReleasedWhenClosed(false) } w.setLevel(100); w.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces); w.setIgnoresMouseEvents(true); w.orderFrontRegardless(); SKY.set(Some(w.clone())); w
}
// Pictures are saved at the end, so taking one doesn't hold up what's moving.
thread_local!(static FILM: RefCell<Vec<(CFRetained<CGImage>, String)>> = const { RefCell::new(vec![]) });
thread_local!(static SKY: RefCell<Option<Retained<NSWindow>>> = const { RefCell::new(None) });
/// A picture made of this check's own windows and nothing else. Whatever the person has open can't get in, even if they switch apps or spaces halfway.
#[allow(deprecated)]
fn shot(name: &str) {
    let d = arg("--ui").unwrap(); let sky = SKY.with_borrow(|w| w.clone()).expect("a backdrop"); let name = name.to_string();
    if arg("--offscreen").is_some() { // for when the screen is locked: our windows' layers, drawn straight to a picture
        let f = sky.frame(); let mut w: Vec<_> = app().windows().iter().filter(|w| w.isVisible()).collect(); w.sort_by_key(|w| w.level()); let i = draw(f.size.width, f.size.height, 2., |c| for w in &w { if let Some(l) = w.contentView().and_then(|v| v.layer()) { l.renderInContext(c) } }); return FILM.with_borrow_mut(|v| v.push((i, format!("{d}/{name}.png"))))
    }
    after(0.05, move || {
        let seen = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0); let me = std::process::id() as i64;
        let all: Retained<NSArray<NSDictionary<NSString, AnyObject>>> = unsafe { Retained::cast_unchecked(Retained::retain(CFRetained::as_ptr(&seen.expect("a window list")).as_ptr().cast::<NSArray>()).unwrap()) };
        let num = |d: &NSDictionary<NSString, AnyObject>, k: &str| d.objectForKey(&ns(k)).and_then(|n| n.downcast::<NSNumber>().ok()).map_or(0, |n| n.integerValue());
        let mine: Vec<*const std::ffi::c_void> = all.iter().filter(|w| num(w, "kCGWindowOwnerPID") as i64 == me).map(|w| num(&w, "kCGWindowNumber") as *const _).collect();
        if !mine.contains(&(sky.windowNumber() as *const _)) { return println!("{name}: the backdrop isn't up, no picture") }
        let list = unsafe { CFArray::new(None, mine.as_ptr() as *mut _, mine.len() as isize, std::ptr::null()) }.expect("a list"); let f = sky.frame();
        match unsafe { CGWindowListCreateImageFromArray(rect(0., 0., f.size.width, f.size.height), &list, CGWindowImageOption::BestResolution) } { Some(i) => FILM.with_borrow_mut(|v| v.push((draw(CGImage::width(Some(&i)) as f64, CGImage::height(Some(&i)) as f64, 1., |c| CGContext::draw_image(Some(c), rect(0., 0., CGImage::width(Some(&i)) as f64, CGImage::height(Some(&i)) as f64), Some(&i))), format!("{d}/{name}.png")))), None => println!("no picture of {name}") }
    })
}
fn grown() -> String { sling::with(|s| format!("open, friends showing {}", s.full)).unwrap_or("closed".into()) }

pub fn run(dir: &str) {
    TESTING.store(true, Relaxed); crate::stock::warm(); app().setActivationPolicy(NSApplicationActivationPolicy::Accessory); let what = arg("--do").unwrap_or_default(); let dir = dir.to_string();
    let files: Vec<PathBuf> = arg("--file").unwrap_or_default().split(',').filter(|f| !f.is_empty()).map(PathBuf::from).collect();
    after(0.2, move || match what.as_str() { "settings" => window_tabs(dir), "shortcut" => shortcut(), "look" => look(files), "notch" => door(files), "push" => push(files), "film" => film(files), "pick" => pick(files), "stranger" => stranger(), "cog" => cog(), "service" => service(files), "pace" => pace(files), "gift" => gifts(files), "movein" => move_in(files), "hello" => welcome(), _ => play_it(files, &what) }); app().run()
}
fn shortcut() {
    thread_local!(static N: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }); hotkey::FIRE.set(|| N.set(N.get() + 1)); let m = NSEventModifierFlags::Command | NSEventModifierFlags::Control | NSEventModifierFlags::Shift;
    let old = hotkey::shown(); println!("starts as {old}; recorded {} {}; plain letter refused {}, still {}", hotkey::record(&key(40, "k", m)), hotkey::shown(), !hotkey::record(&key(40, "k", NSEventModifierFlags(0))), hotkey::shown()); hotkey::press();
    after(0.4, || { println!("pressed: fired {}", N.get()); hotkey::clear(); println!("cleared {:?}", hotkey::shown()); for k in ["keyCode", "keyMods", "keyName"] { crate::prefs::d().removeObjectForKey(&ns(k)) } println!("back to {}", hotkey::shown()); quit() });
}
fn window_tabs(dir: String) {
    crate::prefs::meet("abcd", "Maria"); let d = app::Delegate::new(); app().setMainMenu(Some(&settings::menu_bar(&d))); std::mem::forget(d); settings::open(); let t = settings::window().unwrap().contentViewController().unwrap().downcast::<NSTabViewController>().unwrap();
    for i in 0..2 { let (t, dir) = (t.clone(), dir.clone()); after(0.6 + 1.2 * i as f64, move || { t.setSelectedTabViewItemIndex(i); after(0.8, move || { let w = settings::window().unwrap(); let v = unsafe { w.contentView().unwrap().superview() }.unwrap(); let b = v.bounds(); let r = v.bitmapImageRepForCachingDisplayInRect(b).unwrap(); v.cacheDisplayInRect_toBitmapImageRep(b, &r); save_png(&r.CGImage().unwrap(), &format!("{dir}/settings-{i}.png")); println!("tab {i}: {} {:?}", w.title(), w.frame().size) }) }) }
    after(4.8, || { let n = app().mainMenu().map(|m| m.itemArray().iter().map(|i| i.title().to_string()).collect::<Vec<_>>()); println!("menu {n:?}, regular {}", app().activationPolicy() == NSApplicationActivationPolicy::Regular); settings::window().unwrap().close(); after(0.5, || { println!("back to icon only {}", app().activationPolicy() == NSApplicationActivationPolicy::Accessory); quit() }) });
}
/// Pictures of every state, over both backdrops.
fn look(files: Vec<PathBuf>) {
    let f = screen().unwrap().frame(); HAND.set(Some(pt(5., 5.))); app().setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }).as_deref()); let sky = Rc::new(RefCell::new(backdrop(false))); let s2 = sky.clone();
    sling::present(vec![], false, true); after(1.2, || shot("1-empty")); let g = files.clone(); after(1.7, move || { sling::with(|s| s.add(&g, true)); }); after(2.6, move || { let m = sling::with(|s| mid(s.ammo_spot(3))).unwrap(); HAND.set(Some(m)) }); after(3.2, || shot("2-files"));
    after(3.7, move || { let w = backdrop(true); s2.borrow().orderOut(None); *s2.borrow_mut() = w; app().setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).as_deref()) }); after(4.5, || shot("3-dark"));
    after(5., || { let p = |n: &str, i: &str| Peer { id: i.into(), name: n.into(), place: Place::At(([127, 0, 0, 1], 1).into()) }; app::set_peers(vec![p("Maria", "aaaa1111"), p("Tom", "bbbb2222")]); crate::prefs::sit("aaaa1111", Side::Left); sling::with(|s| s.reach()); }); after(6.4, || shot("4-full"));
    after(6.9, || { let r = sling::with(|s| s.rest()).unwrap(); mouse(NSEventType::LeftMouseDown, r); mouse(NSEventType::LeftMouseDragged, pt(r.x + 220., r.y - 90.)) }); after(7.5, || shot("5-aim"));
    after(7.9, || { let r = sling::with(|s| s.rest()).unwrap(); mouse(NSEventType::LeftMouseDragged, pt(r.x + 40., r.y - 330.)) }); after(8.4, || shot("6-mega"));
    let g = files.clone(); after(8.9, move || { sling::hide(); HAND.set(Some(pt(f.size.width / 2., 5.))); mess::hit(crate::art::Ammo::Slime, 1.1, 0., Side::Left, g, Some("Maria splatted you!")) }); after(10.2, || shot("7-hit")); let _keep = sky; after(11., move || { let _ = &_keep; quit() });
}
/// A whole throw through the real windows: tray, pull that grows to full screen, mess, melt, files.
fn play_it(files: Vec<PathBuf>, what: &str) {
    let (snap, scrape) = (what == "snap", what == "scrape"); let f = screen().unwrap().frame(); let sky = backdrop(false); std::mem::forget(sky); let opened = Rc::new(RefCell::new(0)); let o = opened.clone(); mess::REVEAL.set(Some(Box::new(move |f| { *o.borrow_mut() = f.len(); println!("landed: {}", f.iter().map(|f| format!("{} {} bytes", f.strip_prefix(crate::prefs::inbox()).unwrap().display(), f.metadata().unwrap().len())).collect::<Vec<_>>().join(", ")) })));
    HAND.set(Some(pt(f.size.width / 2. - 500., f.size.height / 2. + 40.))); sling::present(vec![], false, true); println!("tray {}", grown()); let g = files.clone();
    after(0.4, move || { sling::with(|s| { s.add(&g, false); s.add(&g[..1], false); println!("fed {}", s.files.len()) }); });
    after(1., || { let s = sling::with(|s| mid(s.ammo_spot(2))).unwrap(); tap(s); let r = sling::with(|s| { println!("picked {:?}", s.ammo); s.rest() }).unwrap(); mouse(NSEventType::LeftMouseDown, r); mouse(NSEventType::LeftMouseDragged, pt(r.x + 6., r.y - 240.)); println!("pulled: {}", grown()) });
    after(2.2, move || { let r = sling::with(|s| { s.targets = vec![Target::Me]; s.fixed = true; s.rest() }).unwrap(); mouse(NSEventType::LeftMouseDragged, if snap { pt(r.x + 60., r.y - 600.) } else { pt(r.x + 170., r.y - 80.) });
        let p = sling::with(|s| { println!("power {:.2}, aimed at {:?}", s.power(), s.aimed().map(|i| s.targets[i].name().to_string())); s.pouch() }).unwrap(); if !snap { mouse(NSEventType::LeftMouseUp, p) } });
    let d = if snap { 2.6 } else { 0. }; after(5. + d, move || { println!("slingshot {}, mess (showing, bare, files) {:?}", grown(), mess::state()); if snap { sling::present(vec![], false, true); println!("files kept after the snap: {}", sling::with(|s| s.files.len()).unwrap_or(0)); sling::hide() } });
    std::mem::forget(every(0.7, || if knock::door().is_some() { shot("asked"); after(0.4, || press(true)) }));
    let stroke = move |dy: f64| for i in 0..13 { after(i as f64 / 60., move || HAND.set(Some(pt(f.origin.x + f.size.width / 2. - 300. + i as f64 * 50., f.origin.y + f.size.height * 0.54 + dy)))) };
    if scrape { let (a, b, c) = (opened.clone(), opened.clone(), opened.clone()); after(6., move || stroke(100.)); after(6.35, move || { println!("after one stroke: opened {}", a.borrow()); shot("scraped"); stroke(0.) }); after(6.9, move || println!("after two: opened {}", b.borrow())); after(10., move || { println!("after CATCH: opened {}, all clear {}", c.borrow(), !mess::state().0); quit() }); return }
    after(13.6 + d, || shot("melting")); let (a, b) = (opened.clone(), opened); after(20.4 + d, move || { println!("melted by itself {:?}, opened {}", mess::state(), a.borrow()); if snap { quit() } shot("bare"); stroke(0.) }); after(22.4 + d, move || { println!("touched them: opened {}, all clear {}", b.borrow(), !mess::state().0); quit() }); let _ = pile::title(&files);
}
/// The notch: rest on it and the slingshot comes out, walk away and it goes back in. Around it, clicks must reach what's underneath.
fn door(files: Vec<PathBuf>) {
    let f = screen().unwrap().frame(); let n = notch(&screen().unwrap()); let (door, away) = (mid(n), pt(f.size.width * 0.2, f.size.height * 0.4)); println!("notch {n:?}"); let say = |what: &str| println!("{what}: open {}, takes clicks {}", sling::is_open(), sling::with(|s| !s.panel.ignoresMouseEvents()).unwrap_or(false));
    HAND.set(Some(door)); app::hover(); HAND.set(Some(away)); after(0.4, move || { say("passed by"); HAND.set(Some(door)); app::hover() });
    after(1.2, move || { say("rested on it"); HAND.set(Some(pt(door.x, door.y - 120.))) }); after(1.6, move || { say("over the shelf"); HAND.set(Some(away)) }); after(1.75, move || say("just left")); after(2.8, move || { say("walked away"); HAND.set(Some(door)); app::hover() });
    after(3.4, move || { let g = files.clone(); sling::with(|s| s.add(&g, true)); HAND.set(Some(away)) }); after(5., move || { say("loaded, walked away"); let r = sling::with(|s| s.row(0)).unwrap(); HAND.set(Some(mid(r))) }); after(5.3, move || { say("over the file"); sling::fold() }); after(5.9, move || { say("folded"); quit() });
}
/// Right-click → Throw with Splat, as Finder sends it: with the slingshot away, then with it already out and empty.
fn service(files: Vec<PathBuf>) {
    let f = screen().unwrap().frame(); std::mem::forget(backdrop(false)); HAND.set(Some(pt(f.size.width * 0.2, f.size.height * 0.4))); let d = app::Delegate::new();
    let send = move || { let pb = NSPasteboard::pasteboardWithUniqueName(); pb.clearContents(); let u: Vec<_> = files.iter().map(|f| objc2::runtime::ProtocolObject::from_retained(url(f))).collect(); pb.writeObjects(&NSArray::from_retained_slice(&u)); let _: () = unsafe { objc2::msg_send![&*d, throwFiles: &*pb, userData: None::<&NSString>, error: std::ptr::null_mut::<*mut NSString>()] }; };
    let again = send.clone(); let say = |what: &str| println!("{what}: open {}, files {}", sling::is_open(), sling::with(|s| s.files.len()).unwrap_or(0));
    send(); after(2., move || { say("from nothing"); shot("service"); sling::hide(); sling::present(vec![], false, true) }); after(2.8, move || { say("empty one out"); again() }); after(4.6, move || { say("added to it"); quit() });
}
/// Fresh from the download: `--file` is the app and `--into` where it goes. One plain click is enough.
fn move_in(files: Vec<PathBuf>) {
    let f = screen().unwrap().frame(); std::mem::forget(backdrop(false)); HAND.set(Some(pt(f.size.width * 0.3, f.size.height * 0.4))); assert!(arg("--into").is_some(), "say where with --into"); install::offer(files[0].clone());
    after(1.4, || { println!("waiting: takes clicks {}", sling::with(|s| !s.panel.ignoresMouseEvents()).unwrap()); shot("movein-1") }); after(2.15, || shot("movein-2-tug"));
    after(2.6, || { let r = sling::with(|s| s.rest()).unwrap(); HAND.set(Some(r)); mouse(NSEventType::LeftMouseDown, r); mouse(NSEventType::LeftMouseDragged, pt(r.x + 30., r.y - 200.)) }); after(2.9, || shot("movein-3-pull")); after(3.1, || { mouse(NSEventType::LeftMouseDragged, sling::with(|s| s.rest()).unwrap()) });
    after(3.3, || { mouse(NSEventType::LeftMouseUp, sling::with(|s| s.rest()).unwrap()); }); after(3.65, || shot("movein-4-fly")); after(6., || { println!("away {}", !sling::is_open()); quit() });
}
/// The board a newcomer gets: a yes, then a no that's put right in System Settings.
fn welcome() {
    std::mem::forget(backdrop(false)); hello::open(); after(1.2, || { shot("hello-1"); after(0.3, || hello::press(220., 48.)) }); after(2.6, || { println!("asking {:?}", hello::state()); shot("hello-2-asking"); after(0.3, || hello::FAKE.set([Some(true), None])) });
    after(4., || { println!("friends allowed {:?}", hello::state()); hello::FAKE.set([Some(true), Some(false)]) }); after(4.8, || { println!("folder refused {:?}", hello::state()); shot("hello-3-no"); after(0.3, || hello::FAKE.set([Some(true), Some(true)])) });
    after(5.6, || { println!("put right {:?}", hello::state()); shot("hello-4-done"); after(0.2, || hello::press(404., 254.)) }); after(6.4, || { println!("gone {}", !hello::is_open()); quit() });
}
/// The cog on the stall opens Settings.
fn cog() {
    let f = screen().unwrap().frame(); std::mem::forget(backdrop(false)); HAND.set(Some(pt(f.size.width / 2., f.size.height - 120.))); sling::present(vec![], false, true); after(1.2, || shot("cog"));
    after(1.8, || { tap(sling::with(|s| mid(s.cog())).unwrap()); println!("settings open {}, slingshot away {}", settings::window().is_some_and(|w| w.isVisible()), !sling::is_open()); quit() });
}
/// Someone new throws while you're typing: Return, Space and Esc must not answer for you, and clicks only count after a second.
fn stranger() {
    app().setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }).as_deref());    std::mem::forget(backdrop(false)); let win = || app().modalWindow().expect("the question");
    let press = move |when: &'static str| { let w = win(); for (c, s) in [(36, "\r"), (49, " "), (53, "\u{1b}")] { let e = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(NSEventType::KeyDown, pt(0., 0.), NSEventModifierFlags(0), 0., w.windowNumber(), None, &ns(s), &ns(s), false, c).unwrap(); if !w.performKeyEquivalent(&e) { w.sendEvent(&e) } } println!("{when}: keys pressed, still asking {}", app().modalWindow().is_some()) };
    after(0.5, move || { press("half a second in") }); after(1.8, move || press("later"));
    for (t, name) in [(0.7, "stranger-early"), (2.2, "stranger")] { after(t, move || { let w = win(); let v = unsafe { w.contentView().unwrap().superview() }.unwrap(); let b = v.bounds(); let r = v.bitmapImageRepForCachingDisplayInRect(b).unwrap(); v.cacheDisplayInRect_toBitmapImageRep(b, &r); println!("{name}: visible {}, {:?}, level {}", w.isVisible(), w.frame(), w.level()); save_png(&r.CGImage().unwrap(), &format!("{}/{name}.png", arg("--ui").unwrap())) }) } after(2.6, || app().stopModalWithCode(NSAlertSecondButtonReturn));
    after(4., || { println!("never closed"); quit() }); println!("caught {}", app::stranger("Maria", "123 456", 3, 2_400_000)); after(0.2, quit);
}
/// Click the ball, take your time in the window that opens, then Load: the slingshot waits, and the file goes in. Then the same with Cancel.
fn pick(files: Vec<PathBuf>) {
    let f = screen().unwrap().frame(); std::mem::forget(backdrop(false)); let away = pt(f.size.width * 0.2, f.size.height * 0.4); HAND.set(Some(pt(f.size.width / 2., f.size.height - 120.))); sling::present(vec![], false, true);
    let say = |what: &str| println!("{what}: open {}, files {}, takes clicks {}", sling::is_open(), sling::with(|s| s.files.len()).unwrap_or(0), sling::with(|s| !s.panel.ignoresMouseEvents()).unwrap_or(false));
    let ball = || tap(sling::with(|s| s.rest()).unwrap()); let dialog = || app().modalWindow().and_then(|w| w.downcast::<NSSavePanel>().ok());
    let file = files[0].clone(); after(3.2, move || if let Some(d) = dialog() { d.setDirectoryURL(Some(&url(&file))) } else { println!("no window for choosing") });
    after(1.4, move || HAND.set(Some(away))); after(4.2, move || { say("choosing, 3 seconds away"); shot("pick") }); after(4.8, move || app().stopModalWithCode(NSModalResponseOK)); after(5.8, move || { say("after Load"); shot("loaded") });
    after(6.4, || { sling::hide(); HAND.set(None); let f = screen().unwrap().frame(); HAND.set(Some(pt(f.size.width / 2., f.size.height - 120.))); sling::present(vec![], false, true) });
    after(9., move || { HAND.set(Some(away)); app().stopModalWithCode(NSModalResponseCancel) }); after(9.15, move || say("just after Cancel")); after(11., move || { say("a bit later"); quit() });
    after(1., ball); after(7.4, ball);
}
/// The flight and the hit, a picture every twelfth of a second.
fn film(files: Vec<PathBuf>) {
    let f = screen().unwrap().frame(); std::mem::forget(backdrop(false)); let a = crate::art::Ammo::from(&arg("--ammo").unwrap_or_default()).unwrap_or(crate::art::Ammo::Tomato); HAND.set(Some(pt(f.size.width / 2., 5.)));
    after(0.5, move || { mess::hit(a, 0.85, 0., Side::Left, files, Some("Maria splatted you!")); for i in 0..12 { after(0.12 + i as f64 / 12., move || shot(&format!("film-{i:02}"))) } after(1.9, quit) });
}
/// The hit itself, then a slow scrape across each kind of mess. `--ammo NAME` picks one.
fn push(files: Vec<PathBuf>) {
    let f = screen().unwrap().frame(); std::mem::forget(backdrop(arg("--dark").is_some())); let a = crate::art::Ammo::from(&arg("--ammo").unwrap_or_default()).unwrap_or(crate::art::Ammo::Snowball); HAND.set(Some(pt(f.size.width * 0.30, f.size.height * 0.72))); mess::REVEAL.set(Some(Box::new(|_| {})));
    mess::hit(a, 0.85, 0., Side::Left, files, Some("Maria splatted you!")); let to = move |k: f64| pt(f.size.width * (0.30 + 0.34 * k), f.size.height * (0.72 - 0.05 * (k * 3.).sin()));
    for i in 0..90 { after(3.4 + i as f64 / 60., move || HAND.set(Some(to(i as f64 / 90.)))) } after(4.05, || shot("push")); after(5.6, quit);
}
/// How smooth it is: opening, picking, a pull, the hit, fast scrubbing, and scrubbing while it melts.
fn pace(files: Vec<PathBuf>) {
    let f = screen().unwrap().frame(); std::mem::forget(backdrop(false)); mess::REVEAL.set(Some(Box::new(|_| {}))); PACE.set(Some(vec![])); let away = pt(f.size.width / 2., f.size.height - 120.); HAND.set(Some(away));
    fn report(what: &str) {
        let v = PACE.replace(Some(vec![])).unwrap(); let shown: Vec<_> = v.iter().filter(|b| b.2).collect(); if shown.len() < 3 { return println!("{what:<26} nothing moved") }
        let mut gaps: Vec<f64> = shown.windows(2).map(|w| (w[1].0 - w[0].0) * 1000.).collect(); let secs = shown.last().unwrap().0 - shown[0].0; let mut work: Vec<f64> = shown.iter().map(|b| b.1 * 1000.).collect(); gaps.sort_by(f64::total_cmp); work.sort_by(f64::total_cmp); let at = |v: &[f64], q: f64| v[((v.len() - 1) as f64 * q) as usize];
        println!("{what:<26} {:>4.0} frames/s   gap: usual {:>5.1} ms, worst {:>5.1} ms, over 20 ms: {:>3}   work: usual {:>5.2} ms, slow {:>5.2} ms, worst {:>5.1} ms", (shown.len() - 1) as f64 / secs, at(&gaps, 0.5), at(&gaps, 1.), gaps.iter().filter(|g| **g > 20.).count(), at(&work, 0.5), at(&work, 0.95), at(&work, 1.));
    }
    let open = |n: &'static str| { let t = now(); sling::present(vec![], false, false); println!("{n}: ready in {:.1} ms", (now() - t) * 1000.) };
    after(0.5, move || { open("first open"); PACE.set(Some(vec![])) }); after(1.3, || { report("opening"); }); after(1.4, sling::hide); after(1.6, move || { open("second open"); PACE.set(Some(vec![])) }); after(2.4, || report("opening again"));
    let g = files.clone(); after(2.5, move || { let t = now(); sling::with(|s| s.add(&g, true)); println!("loading files: {:.1} ms", (now() - t) * 1000.); PACE.set(Some(vec![])) });
    let glide = every(1. / 240., move || if sling::is_open() { let k = (now() * 1.3).sin(); HAND.set(Some(pt(f.size.width / 2. + k * 115., f.size.height - 32. - 66. - 50. * k.abs()))) }); std::mem::forget(glide); after(4., || report("moving over the shelf"));
    let p = |n: &str, i: &str| Peer { id: i.into(), name: n.into(), place: Place::At(([127, 0, 0, 1], 1).into()) }; after(4.02, move || { app::set_peers(vec![p("Maria", "aaaa1111"), p("Tom", "bbbb2222")]); let r = sling::with(|s| s.rest()).unwrap(); mouse(NSEventType::LeftMouseDown, r); let t = now(); PACE.set(Some(vec![]));
        std::mem::forget(every(1. / 240., move || { let k = now() - t; if k < 1.5 { mouse(NSEventType::LeftMouseDragged, pt(r.x + (k * 3.).sin() * 160., r.y - 560. * (k / 1.2).min(1.))) } })) }); after(5.4, || report("pulling"));
    after(5.6, move || { sling::hide(); HAND.set(Some(pt(f.size.width / 2., 20.))); let t = now(); mess::hit(crate::art::Ammo::Tomato, 1., 0., Side::Left, vec![], Some("Maria splatted you!")); println!("painting the hit: {:.1} ms", (now() - t) * 1000.); PACE.set(Some(vec![])) }); after(6.08, || report("flying in")); after(7.1, || report("landing"));
    let scrub = move |t0: f64, wide: f64| every(1. / 240., move || { let t = now() - t0; HAND.set(Some(pt(f.size.width / 2. + (t * 9.).sin() * wide, f.size.height * 0.54 + (t * 1.7).sin() * 130.))) });
    after(7.2, move || { PACE.set(Some(vec![])); std::mem::forget(scrub(now(), 230.)) }); after(8.7, || report("scrubbing")); after(9.9, || { report("scrubbing on"); HAND.set(Some(pt(5., 5.))); mess::hit(crate::art::Ammo::Slime, 1., 0., Side::Left, vec![], None); }); after(11.1, || { mess::melt_now(); PACE.set(Some(vec![])) }); after(12.7, || { report("scrubbing while it melts"); quit() });
}
/// A splat with a surprise in it. Scrub a bit and it asks: catch one, duck one, and let one melt.
/// Clicks CATCH or DUCK.
fn press(yes: bool) { let Some((w, a, b)) = knock::door() else { return println!("nobody asked") }; let e = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(NSEventType::LeftMouseDown, if yes { a } else { b }, NSEventModifierFlags(0), 0., w.windowNumber(), None, 0, 1, 1.).unwrap(); w.sendEvent(&e) }
fn gifts(files: Vec<PathBuf>) {
    let f = screen().unwrap().frame(); std::mem::forget(backdrop(false)); mess::REVEAL.set(Some(Box::new(|f| println!("opened {}", f.len())))); let start = pt(f.size.width / 2. - 300., f.size.height * 0.54 + 100.); HAND.set(Some(start));
    let throw = move |g: Vec<PathBuf>| { HAND.set(Some(start)); mess::tease(crate::art::Ammo::Tomato, 0.9, 0., Side::Left, "Maria splatted you!", mess::Gift { name: "From Maria".into(), lines: ["holiday.png", "invoice.txt", "A very long name for a…tation.pptx", "and 4 more, 48 KB in all. Want them?"].map(String::from).into(), label: "7 files".into(), answer: Box::new(move |y| { println!("answer {y}"); if y { if mess::state().0 { after(0.5, || shot("coming")) } after(1., move || mess::deliver(g)) } }) }) };
    let stroke = move || for i in 0..13 { after(i as f64 / 60., move || HAND.set(Some(pt(start.x + i as f64 * 50., start.y - 60.)))) };
    let (a, b, c) = (files.clone(), files.clone(), files); after(0.4, move || throw(a)); after(2., || { println!("asked before scrubbing: {}", knock::door().is_some()); shot("gift") }); after(2.2, stroke); after(3.2, || shot("asked")); after(3.4, move || { println!("asked after: {}", knock::door().is_some()); press(true) }); after(6., || println!("all clear {}, board gone {}", !mess::state().0, knock::door().is_none()));
    after(6.2, move || throw(b)); after(8., stroke); after(9., move || press(false)); after(10.4, || println!("all clear {}, board gone {}", !mess::state().0, knock::door().is_none()));
    after(10.6, move || throw(c)); after(12., mess::melt_now); after(20.5, move || { println!("melted; asked: {}", knock::door().is_some()); press(true) }); after(22.5, || { println!("all clear {}", !mess::state().0); quit() });
}

