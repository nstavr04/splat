//! Opened straight from the download, Splat moves itself in: you throw it at Applications, and it opens again from there.
use crate::{checks, mac::*, sling, update};
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSBundle;
use std::{ffi::CString, fs, path::{Path, PathBuf}, process::Command, time::{Duration, Instant}};

fn stat(p: &Path) -> Option<libc::statfs> { let c = CString::new(p.as_os_str().as_encoded_bytes()).ok()?; let mut s: libc::statfs = unsafe { std::mem::zeroed() }; (unsafe { libc::statfs(c.as_ptr(), &mut s) } == 0).then_some(s) }
/// This app, if it's somewhere it can't stay: the disk image, or the read-only place macOS runs fresh downloads from.
pub fn loose() -> Option<PathBuf> {
    if moved() { return None } // never twice in a row, whatever macOS does
    let app = PathBuf::from(NSBundle::mainBundle().bundlePath().to_string()); if app.extension().is_none_or(|e| e != "app") { return None }
    stat(&app).is_some_and(|s| s.f_flags & libc::MNT_RDONLY as u32 != 0).then_some(app)
}
/// Applications, or your own Applications folder if this account may not touch the shared one.
fn place() -> PathBuf {
    if let Some(d) = checks::arg("--into") { return d.into() }
    if unsafe { libc::access(c"/Applications".as_ptr(), libc::W_OK) } == 0 { "/Applications".into() } else { PathBuf::from(objc2_foundation::NSHomeDirectory().to_string()).join("Applications") }
}
/// Puts a copy of `app` in `dir`. One that's already there is only replaced by the same version or a newer one, and stays if anything goes wrong.
fn put(app: &Path, dir: &Path) -> std::io::Result<PathBuf> {
    let (to, new, old) = (dir.join("Splat.app"), dir.join(".Splat-new.app"), dir.join(".Splat-old.app")); fs::create_dir_all(dir)?;
    if let (Some(a), Some(b)) = (update::version(&to), update::version(app)) { if update::newer(&a, &b) { return Ok(to) } }
    let _ = fs::remove_dir_all(&new); let ok = Command::new("/usr/bin/ditto").arg("--noqtn").arg(app).arg(&new).status()?.success();
    // You've already told macOS to open this very app. With the download mark still on the copy, macOS would run it from a read-only place again.
    let ok = ok && Command::new("/usr/bin/xattr").args(["-dr", "com.apple.quarantine"]).arg(&new).status()?.success();
    let r = if !ok { Err(std::io::Error::other("the copy didn't finish")) } else if to.exists() { update::swap(&new, &to, &old) } else { fs::rename(&new, &to) };
    let _ = fs::remove_dir_all(&new); r?; let _ = fs::remove_dir_all(&old); Ok(to)
}
/// Any Splat that's already running makes room, so there are never two.
fn alone() {
    let Some(id) = NSBundle::mainBundle().bundleIdentifier() else { return }; let me = std::process::id() as i32; let end = Instant::now() + Duration::from_secs(4);
    let all: Vec<_> = NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).iter().map(|a| (a.processIdentifier(), a)).filter(|a| a.0 > 0 && a.0 != me).collect();
    for a in &all { a.1.terminate(); }
    for (pid, _) in &all { while unsafe { libc::kill(*pid, 0) } == 0 { if Instant::now() > end { unsafe { libc::kill(*pid, libc::SIGTERM) }; break } std::thread::sleep(Duration::from_millis(50)) } }
}
pub fn offer(app: PathBuf) {
    sling::move_in(app); if checks::arg("--into").is_some() && !testing() { after(2.5, sling::let_go) } // the check: `open Splat.app --args --into DIR` plays the real thing without touching the installed one
}
/// It's been thrown. In it goes, and the new one takes over with a splat.
pub fn go(app: PathBuf) {
    std::thread::spawn(move || {
        if !testing() && checks::arg("--into").is_none() { alone() }
        let r = put(&app, &place()).and_then(|to| { if testing() { println!("moved in: {}", to.display()); return Ok(()) } if Command::new("/usr/bin/open").arg("-n").arg(&to).args(["--args", "--moved"]).status()?.success() { Ok(()) } else { Err(std::io::Error::other("macOS wouldn't open it")) } });
        on_main(move || match r {
            Ok(()) => if !testing() { app_quit() } else { sling::hide() },
            Err(e) => { sling::hide(); if alert("Splat couldn't move in", &format!("{e}. You can drag Splat into your Applications folder yourself and open it there."), &["Try again", "Quit"]) { offer(app) } else { app_quit() } }
        })
    });
}
fn app_quit() { crate::mac::app().terminate(None) }
/// Was this one just moved in?
pub fn moved() -> bool { std::env::args().any(|a| a == "--moved") }
/// Puts the disk away once the copy on it has stopped.
pub fn eject() {
    std::thread::spawn(|| for d in fs::read_dir("/Volumes").into_iter().flatten().flatten().map(|d| d.path()).filter(|d| name(d).starts_with("Splat") && d.join("Splat.app").exists() && stat(d).is_some_and(|s| s.f_flags & libc::MNT_RDONLY as u32 != 0)) {
        for _ in 0..10 { std::thread::sleep(Duration::from_secs(1)); if Command::new("/usr/bin/hdiutil").args(["detach", "-quiet"]).arg(&d).status().is_ok_and(|s| s.success()) { break } }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fake(at: &Path, v: &str) { fs::create_dir_all(at.join("Contents")).unwrap(); fs::write(at.join("Contents/Info.plist"), format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleShortVersionString</key><string>{v}</string></dict></plist>")).unwrap() }
    #[test] fn moves_in_and_never_goes_back() {
        let t = tempfile::tempdir().unwrap(); let (disk, dir) = (t.path().join("disk/Splat.app"), t.path().join("Apps")); let there = || update::version(&dir.join("Splat.app"));
        fake(&disk, "1.0"); assert_eq!(put(&disk, &dir).unwrap(), dir.join("Splat.app")); assert_eq!(there().as_deref(), Some("1.0"));
        fake(&disk, "1.1"); put(&disk, &dir).unwrap(); assert_eq!(there().as_deref(), Some("1.1"));
        fake(&disk, "1.0"); put(&disk, &dir).unwrap(); assert_eq!(there().as_deref(), Some("1.1"));
        assert!(put(&t.path().join("missing.app"), &dir).is_err()); assert_eq!(there().as_deref(), Some("1.1")); assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "nothing left lying around");
    }
}
