//! The Settings window. While it's open Splat has a normal menu at the top left; otherwise it's only the menu bar icon.
use crate::{app::{self, Delegate}, hotkey, mac::*, prefs, sling, sound::Sound};
use block2::RcBlock;
use objc2::{define_class, msg_send, rc::Retained, runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject, Sel}, sel, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::CGSize;
use objc2_foundation::*;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use std::{cell::{Cell, RefCell}, ptr::NonNull};

const WIDTH: f64 = 540.;
const MESS: [f64; 3] = [0.7, 1., 1.45];
thread_local! { static OPEN: RefCell<Option<(Retained<NSWindow>, Retained<Hand>)>> = const { RefCell::new(None) }; static EAR: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) }; static NOPE: Cell<bool> = const { Cell::new(false) }; static FIELD: RefCell<Option<Retained<NSButton>>> = const { RefCell::new(None) }; static LABELS: RefCell<Vec<Retained<NSTextField>>> = const { RefCell::new(vec![]) }; }

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SplatHand"]
    struct Hand;
    unsafe impl NSObjectProtocol for Hand {}
    unsafe impl NSWindowDelegate for Hand {
        #[unsafe(method(windowWillClose:))] fn closing(&self, _n: &NSNotification) { stop(); hotkey::apply(); app::rename(); on_main(|| { let old = OPEN.take(); app().setActivationPolicy(NSApplicationActivationPolicy::Accessory); drop(old) }) }
    }
    impl Hand {
        /// Ticks named after the setting they switch.
        #[unsafe(method(tick:))] fn tick(&self, b: &NSButton) { if let Some(k) = b.identifier() { prefs::set_on(&k.to_string(), b.state() == NSControlStateValueOn) } }
        #[unsafe(method(login:))] fn login(&self, b: &NSButton) { unsafe { let s = SMAppService::mainAppService(); let _ = if b.state() == NSControlStateValueOn { s.registerAndReturnError() } else { s.unregisterAndReturnError() }; b.setState(if s.status() == SMAppServiceStatus::Enabled { NSControlStateValueOn } else { NSControlStateValueOff }) } }
        #[unsafe(method(volume:))] fn volume(&self, s: &NSSlider) { prefs::set_num("volume", s.doubleValue()); play(Sound::Boing) }
        #[unsafe(method(melt:))] fn melt(&self, s: &NSSlider) { let v = s.doubleValue().round(); prefs::set_num("meltAfter", v); LABELS.with_borrow(|l| if let Some(l) = l.first() { l.setStringValue(&ns(&format!("{v} s"))) }) }
        #[unsafe(method(mess:))] fn mess(&self, s: &NSSegmentedControl) { if let Some(m) = MESS.get(s.selectedSegment() as usize) { prefs::set_num("messSize", *m) } }
        #[unsafe(method(name:))] fn name(&self, t: &NSTextField) { prefs::set_text("name", &t.stringValue().to_string()); app::rename() }
        #[unsafe(method(folder:))] fn folder(&self, _s: Option<&AnyObject>) { if let Some(f) = choose(true, Some(&prefs::inbox()), "Choose").pop() { prefs::set_text("inbox", &f.to_string_lossy()); LABELS.with_borrow(|l| if let Some(l) = l.get(1) { l.setStringValue(&ns(&name(&f))) }) } }
        /// Click it, press the keys you want. Esc keeps the old one, ⌫ removes it.
        #[unsafe(method(record:))] fn record(&self, _s: Option<&AnyObject>) { if EAR.with_borrow(|e| e.is_some()) { stop() } else { listen() } }
    }
);
fn shown() { FIELD.with_borrow(|f| if let Some(f) = f { let (on, k) = (EAR.with_borrow(|e| e.is_some()), hotkey::shown()); f.setTitle(&ns(if on { if NOPE.get() { "Add ⌘, ⌃ or ⌥" } else { "Press keys…" } } else if k.is_empty() { "Record shortcut" } else { &k })); f.setBezelColor(on.then(|| color(crate::art::RED, 1.)).as_deref()) }) }
fn listen() {
    hotkey::pause(); NOPE.set(false); // so the current one can be pressed again
    let b = RcBlock::new(|e: NonNull<NSEvent>| -> *mut NSEvent { heard(unsafe { e.as_ref() }); std::ptr::null_mut() }); EAR.set(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &b) }); shown()
}
fn heard(e: &NSEvent) { let plain = hotkey::plain(e); if plain && e.keyCode() == 53 { stop() } else if plain && e.keyCode() == 51 { hotkey::clear(); stop() } else if hotkey::record(e) { play(Sound::Pop); stop() } else { NOPE.set(true); hotkey::pause(); shown() } }
fn stop() { if let Some(m) = EAR.take() { unsafe { NSEvent::removeMonitor(&m) } hotkey::apply(); shown() } }

type View = Retained<NSView>;
fn up<T: objc2::Message + AsRef<NSView>>(v: Retained<T>) -> View { use objc2::Message; let v: &NSView = (*v).as_ref(); v.retain() }
fn label(s: &str) -> View { up(NSTextField::labelWithString(&ns(s), mtm())) }
fn quiet(s: &str) -> Retained<NSTextField> { let l = NSTextField::wrappingLabelWithString(&ns(s), mtm()); l.setPreferredMaxLayoutWidth(300.); l.setFont(Some(&NSFont::systemFontOfSize(11.))); l.setTextColor(Some(&NSColor::secondaryLabelColor())); l.setSelectable(false); l }
fn tick(t: &str, key: &str, h: &Hand) -> View { let b = unsafe { NSButton::checkboxWithTitle_target_action(&ns(t), Some(h), Some(sel!(tick:)), mtm()) }; b.setIdentifier(Some(&ns(key))); b.setState(if prefs::on(key) { NSControlStateValueOn } else { NSControlStateValueOff }); up(b) }
fn slider(v: f64, lo: f64, hi: f64, h: &Hand, a: Sel, live: bool) -> View { let s = unsafe { NSSlider::sliderWithValue_minValue_maxValue_target_action(v, lo, hi, Some(h), Some(a), mtm()) }; s.setContinuous(live); s.widthAnchor().constraintEqualToConstant(180.).setActive(true); up(s) }
fn row(v: &[View]) -> View { let v: Vec<&NSView> = v.iter().map(|v| &**v).collect(); up(NSStackView::stackViewWithViews(&NSArray::from_slice(&v), mtm())) }
fn button(t: &str, h: &Hand, a: Sel) -> Retained<NSButton> { unsafe { NSButton::buttonWithTitle_target_action(&ns(t), Some(h), Some(a), mtm()) } }
fn blank() -> View { up(NSGridCell::emptyContentView(mtm())) }

type Rows = Vec<(View, View)>;
fn throwing(h: &Hand) -> Rows {
    let k = button("", h, sel!(record:)); k.widthAnchor().constraintGreaterThanOrEqualToConstant(130.).setActive(true); FIELD.set(Some(k.clone())); shown();
    let n = NSTextField::textFieldWithString(&ns(&prefs::text("name")), mtm()); unsafe { n.setTarget(Some(h)); n.setAction(Some(sel!(name:))) } if let Some(c) = n.cell() { c.setSendsActionOnEndEditing(true) } n.widthAnchor().constraintEqualToConstant(180.).setActive(true);
    let l = unsafe { NSButton::checkboxWithTitle_target_action(&ns("Open at login"), Some(h), Some(sel!(login:)), mtm()) }; if unsafe { SMAppService::mainAppService().status() } == SMAppServiceStatus::Enabled { l.setState(NSControlStateValueOn) }
    vec![(label("Shortcut:"), up(k)), (blank(), up(quiet("Select files in Finder and press it: they're already in the slingshot. macOS asks once if Splat may see what you've selected."))), (blank(), tick("Come out when my mouse is on the notch", "notchTrigger", h)), (blank(), tick("Come out when I drag a file near it", "dragTrigger", h)),
        (label("Name friends see:"), up(n)), (label("Silly noises:"), slider(prefs::num("volume"), 0., 1., h, sel!(volume:), false)), (blank(), up(l)), (blank(), tick("Keep Splat up to date", "autoUpdate", h))]
}
fn catching(h: &Hand) -> Rows {
    let f = NSTextField::labelWithString(&ns(&name(&prefs::inbox())), mtm()); let s = NSTextField::labelWithString(&ns(&format!("{} s", prefs::num("meltAfter").round())), mtm()); LABELS.set(vec![s.clone(), f.clone()]);
    let words = ["Tidy", "Normal", "Ridiculous"].map(ns); let m = unsafe { NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(&NSArray::from_retained_slice(&words), NSSegmentSwitchTracking::SelectOne, Some(h), Some(sel!(mess:)), mtm()) };
    let v = prefs::num("messSize"); m.setSelectedSegment((0..3).min_by(|a, b| (MESS[*a] - v).abs().total_cmp(&(MESS[*b] - v).abs())).unwrap_or(1) as isize);
    vec![(label("Files land in:"), row(&[up(f), up(button("Choose…", h, sel!(folder:)))])), (blank(), tick("Show it in Finder when I scrape it out", "openOnScrape", h)), (label("Mess:"), up(m)), (label("Starts melting after:"), row(&[slider(prefs::num("meltAfter"), 2., 30., h, sel!(melt:), true), up(s)])),
        (blank(), tick("Duck everything", "paused", h)), (blank(), up(quiet("Nobody can throw at you while this is on. Good for meetings.")))]
}
fn fill(v: &NSViewController, rows: Rows) {
    let g = NSGridView::gridViewWithNumberOfColumns_rows(2, 0, mtm()); g.setRowSpacing(12.); g.setColumnSpacing(10.); for (a, b) in &rows { g.addRowWithViews(&NSArray::from_slice(&[&**a, &**b])).setYPlacement(NSGridCellPlacement::Center); }
    g.columnAtIndex(0).setXPlacement(NSGridCellPlacement::Trailing); g.columnAtIndex(0).setWidth(130.);
    let z = CGSize { width: WIDTH, height: g.fittingSize().height + 48. }; let page = NSView::initWithFrame(NSView::alloc(mtm()), rect(0., 0., z.width, z.height)); page.addSubview(&g); g.setTranslatesAutoresizingMaskIntoConstraints(false);
    g.leadingAnchor().constraintEqualToAnchor_constant(&page.leadingAnchor(), 20.).setActive(true); g.topAnchor().constraintEqualToAnchor_constant(&page.topAnchor(), 24.).setActive(true); v.setView(&page); v.setPreferredContentSize(z);
}
pub fn open() {
    sling::hide();
    if OPEN.with_borrow(|o| o.is_none()) {
        let h: Retained<Hand> = unsafe { msg_send![Hand::alloc(mtm()), init] }; let tabs = NSTabViewController::new(mtm()); tabs.setTabStyle(NSTabViewControllerTabStyle::Toolbar);
        for (n, i, rows) in [("Throwing", "paperplane.fill", throwing(&h)), ("Catching", "tray.and.arrow.down.fill", catching(&h))] { let v = NSViewController::new(mtm()); v.setTitle(Some(&ns(n))); fill(&v, rows); let t = NSTabViewItem::tabViewItemWithViewController(&v); t.setLabel(&ns(n)); t.setImage(symbol(i, 15.).as_deref()); tabs.addTabViewItem(&t) }
        let w = NSWindow::windowWithContentViewController(&tabs); w.setStyleMask(NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable); w.setToolbarStyle(NSWindowToolbarStyle::Preference); unsafe { w.setReleasedWhenClosed(false) } w.setDelegate(Some(ProtocolObject::from_ref(&*h))); w.center(); OPEN.set(Some((w, h)));
    }
    app().setActivationPolicy(NSApplicationActivationPolicy::Regular); come_forward(); if let Some(w) = window() { w.makeKeyAndOrderFront(None) }
}
pub fn window() -> Option<Retained<NSWindow>> { OPEN.with_borrow(|o| o.as_ref().map(|o| o.0.clone())) }

pub fn menu_bar(me: &Delegate) -> Retained<NSMenu> {
    let bar = NSMenu::new(mtm()); type Item = Option<(&'static str, Sel, &'static str)>;
    let menu = |t: &str, items: &[Item]| {
        let m = NSMenu::initWithTitle(NSMenu::alloc(mtm()), &ns(t)); for i in items { match i { Some((t, a, k)) => { let i = unsafe { m.addItemWithTitle_action_keyEquivalent(&ns(t), Some(*a), &ns(k)) }; if *a == sel!(settings:) { unsafe { i.setTarget(Some(me)) } } } None => m.addItem(&NSMenuItem::separatorItem(mtm())) } }
        let h = NSMenuItem::new(mtm()); h.setTitle(&ns(t)); h.setSubmenu(Some(&m)); bar.addItem(&h)
    };
    menu("Splat", &[Some(("About Splat", sel!(orderFrontStandardAboutPanel:), "")), None, Some(("Settings…", sel!(settings:), ",")), None, Some(("Hide Splat", sel!(hide:), "h")), Some(("Quit Splat", sel!(terminate:), "q"))]);
    menu("Edit", &[Some(("Undo", sel!(undo:), "z")), None, Some(("Cut", sel!(cut:), "x")), Some(("Copy", sel!(copy:), "c")), Some(("Paste", sel!(paste:), "v")), Some(("Select All", sel!(selectAll:), "a"))]);
    menu("Window", &[Some(("Minimise", sel!(performMiniaturize:), "m")), Some(("Close", sel!(performClose:), "w"))]); bar
}
