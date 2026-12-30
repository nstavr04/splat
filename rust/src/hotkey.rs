//! The shortcut that works from any app, and what's selected in Finder.
//! Uses the system's own hot keys, so Splat never watches your typing.
use crate::{mac::*, prefs};
use objc2::AnyThread;
use objc2_app_kit::*;
use objc2_foundation::*;
use std::{cell::Cell, ffi::c_void, path::PathBuf, ptr::null_mut};

#[repr(C)] struct Kind { class: u32, kind: u32 }
#[repr(C)] struct Id { signature: u32, id: u32 }
type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;
#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(target: *mut c_void, f: Handler, n: usize, kinds: *const Kind, data: *mut c_void, out: *mut *mut c_void) -> i32;
    fn RegisterEventHotKey(code: u32, mods: u32, id: Id, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
    fn UnregisterEventHotKey(r: *mut c_void) -> i32;
    fn CreateEvent(a: *const c_void, class: u32, kind: u32, when: f64, flags: u32, out: *mut *mut c_void) -> i32;
    fn SendEventToEventTarget(e: *mut c_void, target: *mut c_void) -> i32;
    fn AEDeterminePermissionToAutomateTarget(target: *const c_void, class: u32, id: u32, ask: u8) -> i32;
}
const KEYBOARD: u32 = 0x6B657962; // 'keyb'
const PRESSED: u32 = 5;
thread_local! { static REF: Cell<*mut c_void> = const { Cell::new(null_mut()) }; static READY: Cell<bool> = const { Cell::new(false) }; pub static FIRE: Cell<fn()> = const { Cell::new(|| {}) }; }
extern "C" fn pressed(_: *mut c_void, _: *mut c_void, _: *mut c_void) -> i32 { on_main(|| FIRE.get()()); 0 }

const FLAGS: [(NSEventModifierFlags, u32, &str); 4] = [(NSEventModifierFlags::Control, 0x1000, "⌃"), (NSEventModifierFlags::Option, 0x800, "⌥"), (NSEventModifierFlags::Shift, 0x200, "⇧"), (NSEventModifierFlags::Command, 0x100, "⌘")];
fn mods() -> NSEventModifierFlags { NSEventModifierFlags(prefs::num("keyMods") as usize) }
/// Puts the saved shortcut into effect. False if macOS refused it.
pub fn apply() -> bool {
    pause(); let code = prefs::num("keyCode"); if code < 0. { return true }
    unsafe {
        if !READY.replace(true) { InstallEventHandler(GetApplicationEventTarget(), pressed, 1, &Kind { class: KEYBOARD, kind: PRESSED }, null_mut(), null_mut()); }
        let m = FLAGS.iter().filter(|f| mods().contains(f.0)).map(|f| f.1).sum(); let mut r = null_mut();
        let ok = RegisterEventHotKey(code as u32, m, Id { signature: 0x53504C54, id: 1 }, GetApplicationEventTarget(), 0, &mut r) == 0; REF.set(r); ok
    }
}
pub fn pause() { let r = REF.replace(null_mut()); if !r.is_null() { unsafe { UnregisterEventHotKey(r); } } }
pub fn shown() -> String { if prefs::num("keyCode") < 0. { return String::new() } FLAGS.iter().filter(|f| mods().contains(f.0)).map(|f| f.2).collect::<String>() + &prefs::text("keyName") }
pub fn clear() { pause(); prefs::set_num("keyCode", -1.) }

fn special(code: u16) -> Option<&'static str> {
    Some(match code { 49 => "Space", 36 => "↩", 48 => "⇥", 123 => "←", 124 => "→", 126 => "↑", 125 => "↓", 115 => "↖", 119 => "↘", 116 => "⇞", 121 => "⇟", 122 => "F1", 120 => "F2", 99 => "F3", 118 => "F4", 96 => "F5", 97 => "F6", 98 => "F7", 100 => "F8", 101 => "F9", 109 => "F10", 103 => "F11", 111 => "F12", 105 => "F13", 107 => "F14", 113 => "F15", 106 => "F16", 64 => "F17", 79 => "F18", 80 => "F19", _ => return None })
}
pub fn plain(e: &NSEvent) -> bool { FLAGS.iter().all(|f| !e.modifierFlags().contains(f.0)) }
/// Saves what was pressed. Needs ⌘, ⌃ or ⌥ (or an F key), or it would swallow normal typing.
pub fn record(e: &NSEvent) -> bool {
    let (f, code) = (e.modifierFlags(), e.keyCode()); let name = special(code).map(String::from).unwrap_or_else(|| e.charactersByApplyingModifiers(NSEventModifierFlags(0)).map(|c| c.to_string().to_uppercase()).unwrap_or_default());
    let is_f = name.len() > 1 && name.starts_with('F'); let strong = FLAGS.iter().any(|m| m.2 != "⇧" && f.contains(m.0)); if name.trim().is_empty() || !(is_f || strong) { return false }
    let old = (prefs::num("keyCode"), prefs::num("keyMods"), prefs::text("keyName")); let save = |c: f64, m: f64, n: &str| { prefs::set_num("keyCode", c); prefs::set_num("keyMods", m); prefs::set_text("keyName", n) };
    save(code as f64, FLAGS.iter().filter(|m| f.contains(m.0)).map(|m| m.0.0).sum::<usize>() as f64, &name); if apply() { return true }
    save(old.0, old.1, &old.2); apply(); false
}
/// For the checks: the same event macOS sends when the shortcut is pressed.
pub fn press() { unsafe { let mut e = null_mut(); CreateEvent(std::ptr::null(), KEYBOARD, PRESSED, 0., 0, &mut e); SendEventToEventTarget(e, GetApplicationEventTarget()); } }

/// What's selected in Finder, only when Finder is the app in front.
pub fn selection(done: impl FnOnce(Vec<PathBuf>) + Send + 'static) {
    let front = NSWorkspace::sharedWorkspace().frontmostApplication().and_then(|a| a.bundleIdentifier()).map(|b| b.to_string()); if front.as_deref() != Some("com.apple.finder") { return done(vec![]) }
    std::thread::spawn(move || { // macOS asks once, and waits for the answer
        let any = 0x2A2A2A2A; let t = NSAppleEventDescriptor::descriptorWithBundleIdentifier(&ns("com.apple.finder"));
        let ok = unsafe { { let d: *const c_void = objc2::msg_send![&t, aeDesc]; AEDeterminePermissionToAutomateTarget(d, any, any, 1) } } == 0; on_main(move || done(if ok { ask() } else { vec![] }))
    });
}
fn ask() -> Vec<PathBuf> {
    let s = "with timeout of 2 seconds\ntell application \"Finder\" to set picked to selection as alias list\nend timeout\nset out to {}\nrepeat with f in picked\nset end of out to POSIX path of f\nend repeat\nreturn out";
    let Some(s) = NSAppleScript::initWithSource(NSAppleScript::alloc(), &ns(s)) else { return vec![] }; let mut err = None; let r = unsafe { s.executeAndReturnError(Some(&mut err)) }; if err.is_some() { return vec![] }
    (1..=r.numberOfItems()).filter_map(|i| Some(PathBuf::from(r.descriptorAtIndex(i)?.stringValue()?.to_string()))).collect()
}
