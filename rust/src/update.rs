//! New versions fetch themselves in the background and are put in place when you say so, or the next time Splat starts. Only an app signed by us, and newer than this one, ever gets in.
use crate::{mac::*, prefs, web};
use objc2_foundation::NSBundle;
use serde::Deserialize;
use std::{fs, path::{Path, PathBuf}, process::Command, sync::Mutex, time::Duration};

#[derive(Deserialize)] struct Latest { version: String }
static READY: Mutex<Option<String>> = Mutex::new(None);
const ID: &str = match option_env!("SPLAT_ID") { Some(p) => p, None => "" };
const TEAM: &str = match option_env!("SPLAT_TEAM") { Some(p) => p, None => "" };

pub fn mine() -> &'static str { env!("CARGO_PKG_VERSION") }
fn parts(v: &str) -> Option<Vec<u32>> { let v: Option<Vec<u32>> = v.split('.').map(|p| p.parse().ok()).collect(); v.filter(|v| !v.is_empty() && v.len() <= 3).map(|mut v| { v.resize(3, 0); v }) }
pub fn newer(a: &str, b: &str) -> bool { matches!((parts(a), parts(b)), (Some(a), Some(b)) if a > b) }
fn staged() -> PathBuf { prefs::home().join("Update") }
pub fn ready() -> Option<String> { READY.lock().unwrap().clone() }
/// Signed with our Apple certificate, whole, and called what it should be.
fn ours(app: &Path) -> bool {
    let rule = format!("=anchor apple generic and identifier \"{ID}\" and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"{TEAM}\"");
    !ID.is_empty() && !TEAM.is_empty() && Command::new("/usr/bin/codesign").args(["--verify", "--strict", "--deep", "-R", &rule]).arg(app).output().is_ok_and(|o| o.status.success())
}
pub fn version(app: &Path) -> Option<String> { let o = Command::new("/usr/bin/plutil").args(["-extract", "CFBundleShortVersionString", "raw", "-o", "-"]).arg(app.join("Contents/Info.plist")).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string()) }
/// The version of a waiting app that's allowed in, checked again every time it matters.
fn good(app: &Path) -> Option<String> { if !ours(app) { return None } version(app).filter(|v| newer(v, mine())) }

fn look() -> Option<String> {
    let l: Latest = serde_json::from_slice(&web::get(&format!("{}/latest.json", web::SITE))?).ok()?; if !newer(&l.version, mine()) || ready().as_ref() == Some(&l.version) { return None }
    let d = staged(); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).ok()?; let zip = d.join("Splat.zip");
    let ok = web::download(&format!("{}/Splat-{}.zip", web::SITE, l.version), &zip) && Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(&zip).arg(&d).status().is_ok_and(|s| s.success()); let _ = fs::remove_file(&zip);
    let v = ok.then(|| good(&d.join("Splat.app"))).flatten().filter(|v| *v == l.version); if v.is_none() { let _ = fs::remove_dir_all(&d); } v
}
/// Looks a little after starting and then once a day.
pub fn start() {
    if web::SITE.is_empty() || TEAM.is_empty() { return }
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(20)); loop { if prefs::on("autoUpdate") { if let Some(v) = look() { *READY.lock().unwrap() = Some(v) } } std::thread::sleep(Duration::from_secs(86_400)) } });
}
/// Swaps the waiting app in. The old one is kept until the new one is in place.
pub fn swap(new: &Path, app: &Path, old: &Path) -> std::io::Result<()> {
    let _ = fs::remove_dir_all(old); fs::rename(app, old)?; if let Err(e) = fs::rename(new, app) { fs::rename(old, app)?; return Err(e) } Ok(())
}
/// Puts a waiting update in place and starts it. True means this copy should stop.
pub fn apply() -> bool {
    let (d, app) = (staged(), PathBuf::from(NSBundle::mainBundle().bundlePath().to_string())); let new = d.join("Splat.app"); if !new.exists() || app.extension().is_none_or(|e| e != "app") || app.to_string_lossy().contains("/AppTranslocation/") { return false }
    if good(&new).is_none() || swap(&new, &app, &d.join("Old.app")).is_err() { let _ = fs::remove_dir_all(&d); *READY.lock().unwrap() = None; return false }
    // Waits for this one to be gone, so there are never two.
    Command::new("/bin/sh").args(["-c", "while /bin/kill -0 \"$1\" 2>/dev/null; do /bin/sleep 0.1; done; /usr/bin/open \"$2\"", "splat", &std::process::id().to_string()]).arg(&app).spawn().is_ok()
}
pub fn restart() { if apply() { app().terminate(None) } else { open_page(web::SITE) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn versions() { for (a, b, want) in [("0.10", "0.9", true), ("0.9", "0.9.0", false), ("1.0", "0.9.9", true), ("0.8", "0.9", false), ("0.9.1", "0.9", true), ("9.9.9.9", "0.9", false), ("2;rm", "0.9", false), ("", "0.9", false)] { assert_eq!(newer(a, b), want, "{a} {b}") } }
    #[test] fn strangers_apps_stay_out() { assert!(!ours(Path::new("/System/Applications/Calculator.app"))); assert!(good(Path::new("/nowhere/Splat.app")).is_none()) }
    #[test] fn a_failed_swap_puts_the_old_one_back() {
        let t = tempfile::tempdir().unwrap(); let (app, old) = (t.path().join("Splat.app"), t.path().join("Old.app")); fs::create_dir(&app).unwrap(); fs::write(app.join("v"), "1").unwrap();
        assert!(swap(&t.path().join("missing"), &app, &old).is_err()); assert_eq!(fs::read_to_string(app.join("v")).unwrap(), "1");
        let new = t.path().join("New.app"); fs::create_dir(&new).unwrap(); fs::write(new.join("v"), "2").unwrap(); swap(&new, &app, &old).unwrap(); assert_eq!(fs::read_to_string(app.join("v")).unwrap(), "2");
    }
}
