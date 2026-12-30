//! Everything in Settings, plus who sits where and who you've met. Same keys as the Swift version, so nothing is lost.
use crate::{mac::{ns, testing}, net::Side};
use objc2::{rc::Retained, runtime::AnyObject};
use objc2_foundation::*;
use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

type Book = BTreeMap<String, String>;
static PRETEND: Mutex<BTreeMap<String, Book>> = Mutex::new(BTreeMap::new()); // used by checks instead of the real thing

pub fn d() -> Retained<NSUserDefaults> { NSUserDefaults::standardUserDefaults() }
fn set(k: &str, v: &AnyObject) { unsafe { d().setObject_forKey(Some(v), &ns(k)) } }
pub fn start() {
    let name = NSFullUserName().to_string(); let name = name.split(' ').next().filter(|n| !n.is_empty()).unwrap_or("Someone").to_string();
    let n = |v: f64| -> Retained<AnyObject> { NSNumber::new_f64(v).into() }; let b = |v: bool| -> Retained<AnyObject> { NSNumber::new_bool(v).into() }; let s = |v: &str| -> Retained<AnyObject> { ns(v).into() };
    let all = [("volume", n(0.8)), ("meltAfter", n(8.)), ("messSize", n(1.)), ("openOnScrape", b(true)), ("dragTrigger", b(true)), ("notchTrigger", b(true)), ("autoUpdate", b(true)), ("NSStatusItem Preferred Position Splat", n(0.)) /* on the right, or a full menu bar hides it behind the notch */, ("keyCode", n(1.)), ("keyMods", n(((1 << 18) | (1 << 19)) as f64)), ("keyName", s("S")), ("name", s(&name)), ("inbox", s(&downloads().to_string_lossy()))];
    let keys: Vec<_> = all.iter().map(|a| ns(a.0)).collect(); let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect(); let vals: Vec<&AnyObject> = all.iter().map(|a| &*a.1).collect();
    unsafe { d().registerDefaults(&NSDictionary::from_slices(&keys, &vals)) }
}
pub fn num(k: &str) -> f64 { d().doubleForKey(&ns(k)) }
pub fn set_num(k: &str, v: f64) { set(k, NSNumber::new_f64(v).as_ref()) }
pub fn on(k: &str) -> bool { d().boolForKey(&ns(k)) }
pub fn set_on(k: &str, v: bool) { set(k, NSNumber::new_bool(v).as_ref()) }
pub fn text(k: &str) -> String { d().stringForKey(&ns(k)).map(|s| s.to_string()).unwrap_or_default() }
pub fn set_text(k: &str, v: &str) { set(k, ns(v).as_ref()) }
pub fn melt_after() -> f64 { num("meltAfter").max(2.) }
pub fn mess_size() -> f64 { num("messSize").clamp(0.6, 1.5) }
pub fn my_name() -> String { let n: String = text("name").trim().chars().take(30).collect(); if n.is_empty() { "Someone".into() } else { n } }
fn downloads() -> PathBuf { PathBuf::from(NSHomeDirectory().to_string()).join("Downloads") }
/// Splat's own folder: the security key, the pass, and an update that's waiting.
pub fn home() -> PathBuf { if testing() { let d = std::env::temp_dir().join(format!("splat-home-{}", std::process::id())); let _ = std::fs::create_dir_all(&d); return d } PathBuf::from(NSHomeDirectory().to_string()).join("Library/Application Support/Splat") }
/// Falls back to Downloads if the chosen folder has gone.
pub fn inbox() -> PathBuf { if testing() { let d = std::env::temp_dir().join(format!("splat-check-{}", std::process::id())); let _ = std::fs::create_dir_all(&d); return d } let p = PathBuf::from(text("inbox")); if p.is_absolute() && p.is_dir() { p } else { downloads() } }

pub fn book(k: &str) -> Book {
    if testing() { return PRETEND.lock().unwrap().get(k).cloned().unwrap_or_default() }
    let Some(b) = d().dictionaryForKey(&ns(k)) else { return Book::new() };
    b.keys().filter_map(|k| Some((k.to_string(), b.objectForKey(&k)?.downcast::<NSString>().ok()?.to_string()))).collect()
}
fn write(k: &str, b: Book) {
    if testing() { PRETEND.lock().unwrap().insert(k.into(), b); return }
    let (keys, vals): (Vec<_>, Vec<_>) = b.iter().map(|(k, v)| (ns(k), ns(v))).unzip();
    let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect(); let vals: Vec<&NSString> = vals.iter().map(|k| &**k).collect();
    set(k, NSDictionary::from_slices(&keys, &vals).as_ref())
}
/// Which way a friend is sitting. Macs can't sense direction, so you place each friend once and Splat remembers.
fn short(id: &str) -> &str { &id[..id.char_indices().nth(8).map_or(id.len(), |(i, _)| i)] }
pub fn seat(id: &str) -> Option<Side> { book("seats").get(short(id)).and_then(|s| Side::from(s)) }
pub fn sit(id: &str, s: Side) { let mut b = book("seats"); b.insert(short(id).into(), s.key().into()); write("seats", b) }
/// Macs you've matched a code with, so it isn't needed again: fingerprint to name. They still have to ask.
pub fn meet(print: &str, name: &str) { let mut b = book("people"); b.insert(print.into(), name.into()); write("people", b) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn seat_keys_handle_unicode() {
        for (id, key) in [("0123456789abcdef", "01234567"), ("me", "me"), ("", ""), ("aaaaaaaéaaaaaaa", "aaaaaaaé"), ("🦀🦀🦀", "🦀🦀🦀")] { assert_eq!(short(id), key) }
    }
}
