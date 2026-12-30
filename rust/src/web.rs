//! The only thing Splat ever does on the internet: look for a newer Splat. macOS's own curl does the talking.
use std::{path::Path, process::{Command, Stdio}};
/// Where Splat lives. Set when the app is built.
pub const SITE: &str = match option_env!("SPLAT_SITE") { Some(p) => p, None => "" };

fn curl(more: &[&str], url: &str) -> Command { let mut c = Command::new("/usr/bin/curl"); c.args(["-q", "-sS", "--proto", if url.starts_with("http://127.0.0.1:") { "=http" } else { "=https" }]).args(more).arg(url).stderr(Stdio::null()); c }
pub fn get(url: &str) -> Option<Vec<u8>> { let o = curl(&["-f", "-m", "15", "--max-filesize", "65536"], url).output().ok()?; o.status.success().then_some(o.stdout) }
pub fn download(url: &str, to: &Path) -> bool { curl(&["-f", "-m", "300", "--max-filesize", "60000000", "-o", &to.to_string_lossy()], url).status().is_ok_and(|s| s.success()) }
