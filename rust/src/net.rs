//! Moves files between Macs over TLS 1.3 with a certificate on both ends. No server, no internet.
//!
//! First meeting: both Macs show the same six-digit code and both people confirm it. The sender commits to a random number
//! before seeing the receiver's, so someone sitting in the middle can't steer the two codes into matching.
//! After that each side only accepts the exact certificate it met.
//!
//! Inside TLS: sender's commitment (32) → receiver's nonce (32) → sender's Hello → receiver's yes/no byte → Header, files → done byte.
use crate::{bonjour, identity::{fingerprint, hexed, random, Identity}};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rustls::{client::danger::{HandshakeSignatureValid as Signed, ServerCertVerified, ServerCertVerifier}, crypto::{ring, verify_tls13_signature, CryptoProvider}, pki_types::{CertificateDer, ServerName, UnixTime},
    server::danger::{ClientCertVerified, ClientCertVerifier}, version::TLS13, ClientConfig, ClientConnection, DigitallySignedStruct, DistinguishedName, Error as TlsError, ServerConfig, ServerConnection, SignatureScheme, StreamOwned};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{ffi::CString, fs, io::{self, ErrorKind, Read, Write}, net::{SocketAddr, TcpStream}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering}, mpsc::{Receiver, TryRecvError}, Arc, Mutex}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

/// The answer when they said yes but it doesn't fit. Older Splats take it for a duck.
const FULL: u8 = 2;
pub const MAX_FILES: usize = 200;
pub const MAX_SIZE: i64 = 100_000_000_000;
const CHUNK: usize = 262_144;
const MAX_RECEIVERS: usize = 16;

/// A slot is owned by its worker closure, so finishing or failing to spawn releases it.
#[derive(Default)]
struct Receivers { active: Arc<AtomicUsize> }
struct Receiving(Arc<AtomicUsize>);
impl Drop for Receiving { fn drop(&mut self) { self.0.fetch_sub(1, Ordering::Relaxed); } }
impl Receivers {
    fn spawn(&self, work: impl FnOnce() + Send + 'static) -> io::Result<Option<thread::JoinHandle<()>>> {
        let mut active = self.active.load(Ordering::Relaxed);
        loop {
            if active >= MAX_RECEIVERS { return Ok(None) }
            match self.active.compare_exchange_weak(active, active + 1, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => break, Err(n) => active = n,
            }
        }
        let slot = Receiving(self.active.clone());
        thread::Builder::new().name("splat-receive".into()).spawn(move || { let _slot = slot; work() }).map(Some)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Place { At(SocketAddr), Bonjour(Vec<bonjour::Service>) }
#[derive(Clone, Debug, PartialEq)]
pub struct Peer { pub id: String, pub name: String, pub place: Place }
/// Which way a friend is sitting. Macs can't sense direction, so you place each friend once.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Side { Left, Ahead, Right }
impl Side {
    /// Side by side, my left is your right. Facing each other, it comes over the top for both.
    pub fn opposite(self) -> Side { match self { Side::Left => Side::Right, Side::Right => Side::Left, Side::Ahead => Side::Ahead } }
    pub fn key(self) -> &'static str { ["left", "ahead", "right"][self as usize] }
    pub fn from(s: &str) -> Option<Side> { [Side::Left, Side::Ahead, Side::Right].into_iter().find(|x| x.key() == s) }
}
#[derive(Serialize, Deserialize)] struct Hello { name: String, nonce: String, #[serde(default)] files: usize, #[serde(default)] size: i64, #[serde(default)] ammo: Option<String>, #[serde(default)] power: f64, #[serde(default)] angle: f64, #[serde(default)] entry: Option<Side>, #[serde(default)] names: Vec<String> }
/// How many file names are told up front.
const TOLD: usize = 4;
/// What someone you've met has for you. Enough to make a splat with; the files stay on their Mac until you say yes.
pub struct Offer { pub name: String, pub from: String, pub files: usize, pub size: i64, pub ammo: Option<String>, pub power: f64, pub angle: f64, pub entry: Option<Side>, /** The first few. */ pub names: Vec<String> }
#[derive(Serialize, Deserialize)] struct Item { name: String, size: i64 }
#[derive(Serialize, Deserialize)] struct Header { files: Vec<Item>, power: f64, angle: f64, entry: Option<Side>, ammo: Option<String> }
pub struct Caught { pub name: String, pub from: String, pub files: Vec<PathBuf>, pub ammo: Option<String>, pub power: f64, pub angle: f64, pub entry: Option<Side>, /** They were asked first, so there's already a splat. */ pub offered: bool }
pub struct Shot<'a> { pub files: &'a [PathBuf], pub ammo: &'a str, pub power: f64, pub angle: f64, pub side: Side }
#[derive(Debug, PartialEq)]
pub enum Outcome { Hit, Ducked, Failed(String) }
fn failed(s: impl Into<String>) -> Outcome { Outcome::Failed(s.into()) }
fn short<E>(_: E) -> Outcome { failed("It fell short. Try again") }

/// What sending needs from the rest of the app. Called from background threads.
pub trait Host: Send + Sync + 'static {
    fn name(&self) -> String;
    fn inbox(&self) -> PathBuf;
    fn paused(&self) -> bool { false }
    fn knows(&self, print: &str) -> bool;
    fn add(&self, print: &str, name: &str);
    /// Shows the person the code and returns their answer later. `what` is how many files and how big, when they're coming here.
    fn ask(&self, what: Option<(usize, i64)>, name: &str, code: &str) -> Receiver<bool>;
    /// Someone they've matched codes with threw something. Asked every time.
    fn offer(&self, o: Offer) -> Receiver<bool>;
    /// They said yes, and then it couldn't be saved (`here`) or never came.
    fn lost(&self, _name: &str, _here: bool) {}
    fn status(&self, _s: String) {}
    fn caught(&self, c: Caught);
    fn peers(&self, p: Vec<Peer>);
}

// Self-made certificates have no authority to check. What is checked here: the other side really holds the key for the
// certificate it shows. Who that is gets settled by fingerprint, before anything is sent.
#[derive(Debug)] struct AnyCert(Arc<CryptoProvider>);
macro_rules! proof { () => {
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<Signed, TlsError> { Err(TlsError::General("TLS 1.3 only".into())) }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<Signed, TlsError> { verify_tls13_signature(m, c, d, &self.0.signature_verification_algorithms) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { self.0.signature_verification_algorithms.supported_schemes() }
} }
impl ServerCertVerifier for AnyCert { fn verify_server_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, TlsError> { Ok(ServerCertVerified::assertion()) } proof!(); }
impl ClientCertVerifier for AnyCert { fn root_hint_subjects(&self) -> &[DistinguishedName] { &[] } fn verify_client_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: UnixTime) -> Result<ClientCertVerified, TlsError> { Ok(ClientCertVerified::assertion()) } proof!(); }

fn code(sender: &str, receiver: &str, a: &[u8], b: &[u8]) -> String {
    let h = Sha256::new().chain_update("splat-pair-1").chain_update(sender).chain_update(receiver).chain_update(a).chain_update(b).finalize();
    let n = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) % 1_000_000; format!("{:03} {:03}", n / 1000, n % 1000)
}
fn write_frame(s: &mut impl Write, v: &impl Serialize) -> io::Result<()> { let j = serde_json::to_vec(v)?; s.write_all(&(j.len() as u32).to_be_bytes())?; s.write_all(&j)?; s.flush() }
fn read_frame<T: for<'a> Deserialize<'a>>(s: &mut impl Read) -> io::Result<T> {
    let mut n = [0; 4]; s.read_exact(&mut n)?; let n = u32::from_be_bytes(n) as usize;
    if n == 0 || n > CHUNK { return Err(ErrorKind::InvalidData.into()) }
    let mut b = vec![0; n]; s.read_exact(&mut b)?; Ok(serde_json::from_slice(&b)?)
}
/// Bonjour IDs use the same lowercase ASCII hex as our advertised names.
fn advertised_peer(s: &str) -> Option<(&str, &str)> {
    let (name, id) = s.rsplit_once('|')?;
    (id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).then_some((name, id))
}
/// Characters nobody sees that can make text read as something else. Emoji keep the one that joins them.
fn sly(c: char) -> bool { c.is_control() || matches!(c, '\u{061C}' | '\u{200B}' | '\u{200C}' | '\u{200E}' | '\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}') }
fn clean(s: &str) -> String { s.chars().filter(|c| !sly(*c)).take(30).collect() }
/// A file's name as it's safe to show: without the invisible characters that can make "exe.gpj" read as something else.
fn tidy(s: &str) -> String { s.chars().filter(|c| !sly(*c) && *c != '\u{200D}').take(255).collect() }
/// Someone who hasn't said a proper hello yet gets this long in all, however slowly they talk. Otherwise a few silent strangers could fill every slot.
const HELLO: Duration = Duration::from_secs(15);
/// How long strangers are kept quiet after the first no, the second, and so on. Short at first: it may have been a friend and a slip.
const WAIT: [Duration; 4] = [Duration::from_secs(10), Duration::from_secs(60), Duration::from_secs(300), Duration::from_secs(1800)];
const FORGOTTEN: Duration = Duration::from_secs(3600);
/// A connection that runs out of time as a whole, not only between two bytes.
struct Timed { tcp: TcpStream, until: Option<Instant> }
impl Timed { fn settle(&mut self, read: u64) { self.until = None; patience(&self.tcp, read) } }
impl Read for Timed { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
    if let Some(u) = self.until { let left = u.saturating_duration_since(Instant::now()); if left.is_zero() { return Err(ErrorKind::TimedOut.into()) } self.tcp.set_read_timeout(Some(left))? } self.tcp.read(b)
} }
impl Write for Timed { fn write(&mut self, b: &[u8]) -> io::Result<usize> { self.tcp.write(b) } fn flush(&mut self) -> io::Result<()> { self.tcp.flush() } }
fn patience(s: &TcpStream, read: u64) { let _ = s.set_nodelay(true); let _ = s.set_read_timeout(Some(Duration::from_millis(read))); let _ = s.set_write_timeout(Some(Duration::from_secs(30))); }

pub struct Net { me: Identity, host: Arc<dyn Host>, out: Arc<ClientConfig>, inn: Arc<ServerConfig>, asking: AtomicBool, /** How many times in a row strangers got a no, and when last. */ turned_away: Mutex<Option<(usize, Instant)>>, port: Mutex<u16>, ad: Mutex<Option<(bonjour::Ad, String)>> }
impl Net {
    pub fn new(me: Identity, host: Arc<dyn Host>) -> Arc<Net> {
        let p = Arc::new(ring::default_provider()); let any = Arc::new(AnyCert(p.clone())); let (c, k) = me.tls();
        let mut out = ClientConfig::builder_with_provider(p.clone()).with_protocol_versions(&[&TLS13]).unwrap().dangerous().with_custom_certificate_verifier(any.clone()).with_client_auth_cert(c.clone(), k.clone_key()).expect("our own key");
        out.resumption = rustls::client::Resumption::disabled(); out.enable_sni = false;
        let mut inn = ServerConfig::builder_with_provider(p).with_protocol_versions(&[&TLS13]).unwrap().with_client_cert_verifier(any).with_single_cert(c, k).expect("our own key");
        inn.send_tls13_tickets = 0;
        Arc::new(Net { me, host, out: Arc::new(out), inn: Arc::new(inn), asking: AtomicBool::new(false), turned_away: Mutex::new(None), port: Mutex::new(0), ad: Mutex::new(None) })
    }
    /// Starts listening and looking around. Returns the port.
    pub fn start(self: &Arc<Net>) -> io::Result<u16> {
        let l = bonjour::listen()?; let port = l.local_addr()?.port(); *self.port.lock().unwrap() = port;
        let me = self.clone(); thread::Builder::new().name("splat-listen".into()).spawn(move || {
            let receivers = Receivers::default();
            for s in l.incoming() {
                let s = match s { Ok(s) => s, Err(e) => { eprintln!("Splat could not accept: {e}"); thread::sleep(Duration::from_millis(100)); continue } };
                let me = me.clone();
                if let Err(e) = receivers.spawn(move || { let _ = me.receive(s); }) {
                    eprintln!("Splat could not start a receiver: {e}"); thread::sleep(Duration::from_millis(100));
                }
            }
        })?;
        self.advertise();
        let me = self.clone(); thread::spawn(move || { let mine = me.me.print[..16].to_string(); bonjour::browse(move |seen| {
            let mut v: Vec<Peer> = vec![];
            for s in seen {
                let Some((name, id)) = advertised_peer(&s.name) else { continue };
                if id == mine { continue }
                // One entry a network: the same friend can be on the Wi-Fi and on direct Mac-to-Mac Wi-Fi.
                if let Some(Peer { place: Place::Bonjour(all), .. }) = v.iter_mut().find(|p| p.id == id) { all.push(s.clone()); continue }
                v.push(Peer { id: id.into(), name: if name.is_empty() { "Someone".into() } else { clean(name) }, place: Place::Bonjour(vec![s.clone()]) });
            }
            v.sort_by(|a, b| a.name.cmp(&b.name)); me.host.peers(v);
        }) });
        Ok(port)
    }
    /// Tells everyone nearby this Mac's name. Call again after renaming.
    pub fn advertise(&self) {
        let mut name = clean(&self.host.name()); while name.len() > 46 { name.pop(); } // Bonjour allows 63 bytes
        let (full, mut ad) = (format!("{name}|{}", &self.me.print[..16]), self.ad.lock().unwrap());
        if ad.as_ref().is_none_or(|a| a.1 != full) { *ad = None; *ad = bonjour::advertise(&full, *self.port.lock().unwrap()).map(|a| (a, full)) }
    }

    /// Throws. Blocks until it's over, so call it from a background thread.
    pub fn send(&self, to: &Peer, shot: &Shot) -> Outcome { self.try_send(to, shot).unwrap_or_else(|e| e) }
    fn try_send(&self, to: &Peer, shot: &Shot) -> Result<Outcome, Outcome> {
        let host = &self.host; let mut open = vec![];
        for f in shot.files {
            let h = fs::File::open(f).map_err(|_| failed("Couldn't read that file"))?; let m = h.metadata().map_err(|_| failed("Couldn't read that file"))?;
            if !m.is_file() { return Err(failed("Couldn't read that file")) }
            open.push((h, Item { name: f.file_name().unwrap_or_default().to_string_lossy().into(), size: m.len() as i64 }));
        }
        if open.is_empty() { return Err(failed("Couldn't read that file")) }
        if open.len() > MAX_FILES { return Err(failed(format!("{MAX_FILES} files at most. Put them in a folder"))) }
        if open.iter().map(|o| o.1.size).sum::<i64>() > MAX_SIZE { return Err(failed("Too heavy to throw (100 GB max)")) }
        // A route only counts once the encrypted hello went through. Nothing of yours has left by then, so a dropped one is simply tried again.
        let dial = |a: &SocketAddr| { for _ in 0..2 {
            let mut tcp = match bonjour::connect(a, Duration::from_secs(4)) { Ok(t) => t, Err(e) => { if std::env::var_os("SPLAT_LOG").is_some() { eprintln!("no way in: {a} {e:?}") } return None } }; patience(&tcp, 5_000);
            let mut tls = ClientConnection::new(self.out.clone(), ServerName::try_from("splat").unwrap()).ok()?;
            let r = loop { if !tls.is_handshaking() { break Ok(()) } if let Err(e) = tls.complete_io(&mut tcp) { break Err(e) } };
            match r { Ok(()) => return Some((tcp, tls)), Err(e) => { if std::env::var_os("SPLAT_LOG").is_some() { eprintln!("hello dropped: {a} {e:?}") } thread::sleep(Duration::from_millis(80)) } }
        } None };
        let way = match &to.place { Place::At(a) => dial(a), Place::Bonjour(s) => {
            // Ask every network at once. The first answers usually do; slower ones get their turn if those lead nowhere.
            let (tx, rx) = std::sync::mpsc::channel(); for s in s.clone() { let tx = tx.clone(); thread::spawn(move || tx.send(bonjour::resolve(&s))); } drop(tx); let mut got = None;
            while let (None, Ok(mut v)) = (&got, rx.recv()) { while let Ok(w) = rx.recv_timeout(Duration::from_millis(200)) { v.extend(w) } v.sort_by_key(|a| (bonjour::direct(a), a.is_ipv6())); got = v.iter().find_map(dial) }
            got
        } };
        let Some((tcp, tls)) = way else { return Err(failed(format!("Can't reach {}", to.name))) };
        patience(&tcp, 10_000);
        let them = tls.peer_certificates().and_then(|c| c.first()).map(|c| fingerprint(c)).ok_or_else(|| short(()))?;
        if !them.starts_with(&to.id) { return Err(failed(format!("That isn't really {}", to.name))) }

        let (mut s, a, mut b) = (StreamOwned::new(tls, tcp), random::<32>(), [0; 32]);
        s.write_all(&Sha256::digest(a)).and_then(|_| s.flush()).and_then(|_| s.read_exact(&mut b)).map_err(short)?;
        write_frame(&mut s, &Hello { name: host.name(), nonce: B64.encode(a), files: open.len(), size: open.iter().map(|o| o.1.size).sum(), ammo: Some(shot.ammo.into()), power: shot.power, angle: shot.angle, entry: Some(shot.side.opposite()), names: if host.knows(&them) { open.iter().take(TOLD).map(|o| o.1.name.clone()).collect() } else { vec![] } }).map_err(short)?; // nobody hears a file's name before the codes have matched
        let ask = if host.knows(&them) { None } else { host.status(format!("Checking it's really {}…", to.name)); Some(host.ask(None, &to.name, &code(&self.me.print, &them, &a, &b))) };
        if ask.is_none() { host.status(format!("Splat! Now {} has to scrape it out…", to.name)) }
        // Two people may be deciding at once, so watch both.
        let (mut mine, mut theirs, end) = (ask.is_none(), false, Instant::now() + Duration::from_secs(300)); patience(&s.sock, 100);
        while !(mine && theirs) {
            if Instant::now() > end { return Err(failed("Nobody answered")) }
            if let (false, Some(q)) = (mine, &ask) { match q.try_recv() {
                Ok(true) => { mine = true; if !theirs { host.status(format!("Waiting for {} to say yes…", to.name)) } }
                Ok(false) | Err(TryRecvError::Disconnected) => return Err(failed("Cancelled")),
                Err(TryRecvError::Empty) => {}
            } }
            if theirs { thread::sleep(Duration::from_millis(50)); continue }
            let mut r = [0];
            match s.read(&mut r) {
                Ok(1) if r[0] == 1 => theirs = true, Ok(1) if r[0] == FULL => return Err(failed(format!("No room for it on {}'s Mac", to.name))), Ok(1) => return Err(Outcome::Ducked), Ok(_) => return Err(short(())),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {} Err(e) => return Err(short(e)),
            }
        }
        host.add(&them, &to.name); host.status(format!("Incoming for {}…", to.name)); patience(&s.sock, 60_000);
        let (files, items): (Vec<_>, Vec<_>) = open.into_iter().unzip(); let sizes: Vec<_> = items.iter().map(|i| i.size as usize).collect();
        write_frame(&mut s, &Header { files: items, power: shot.power, angle: shot.angle, entry: Some(shot.side.opposite()), ammo: Some(shot.ammo.into()) }).map_err(short)?;
        let mut buf = vec![0; CHUNK];
        for (mut f, mut left) in files.into_iter().zip(sizes) { while left > 0 { // exactly as many bytes as promised
            let n = f.read(&mut buf[..left.min(CHUNK)]).unwrap_or(0); if n == 0 { return Err(failed("That file changed mid-air")) }
            s.write_all(&buf[..n]).map_err(short)?; left -= n;
        } }
        patience(&s.sock, 600_000); let mut done = [0]; s.flush().and_then(|_| s.read_exact(&mut done)).map_err(short)?;
        if done[0] == 1 { Ok(Outcome::Hit) } else { Err(failed("It fell apart on the way")) }
    }

    fn receive(&self, tcp: TcpStream) -> io::Result<()> { self.receive_within(tcp, HELLO) }
    fn receive_within(&self, tcp: TcpStream, hello: Duration) -> io::Result<()> {
        patience(&tcp, 10_000); let _ = tcp.set_write_timeout(Some(Duration::from_secs(10))); let mut tcp = Timed { tcp, until: Some(Instant::now() + hello) }; let (host, bad) = (&self.host, || io::Error::from(ErrorKind::InvalidData));
        let mut tls = ServerConnection::new(self.inn.clone()).map_err(io::Error::other)?;
        while tls.is_handshaking() { if let Err(e) = tls.complete_io(&mut tcp) { let _ = tls.write_tls(&mut tcp); return Err(e) } }
        let them = tls.peer_certificates().and_then(|c| c.first()).map(|c| fingerprint(c)).ok_or_else(bad)?;
        let (mut s, mut commit, b) = (StreamOwned::new(tls, tcp), [0; 32], random::<32>());
        s.read_exact(&mut commit)?; s.write_all(&b)?; s.flush()?;
        let hello: Hello = read_frame(&mut s)?; let a = B64.decode(&hello.nonce).map_err(|_| bad())?;
        if a.len() != 32 || Sha256::digest(&a)[..] != commit || hello.files == 0 || hello.files > MAX_FILES || !(0..=MAX_SIZE).contains(&hello.size) { return Err(bad()) }
        s.sock.settle(10_000); let name = clean(&hello.name); let known = host.knows(&them); let fine = |v: f64| if v.is_finite() { v } else { 0. };
        // Nothing is ever taken without a yes, not even from someone they know. Knowing them only skips the code.
        // A stranger who was turned away can't just keep knocking, under this name or another.
        let hush = !known && self.turned_away.lock().unwrap().is_some_and(|(n, t)| t.elapsed() < WAIT[n.min(WAIT.len()) - 1]);
        let yes = if host.paused() || hush || self.asking.swap(true, Ordering::SeqCst) { false } else {
            let r = if known { host.offer(Offer { name: name.clone(), from: them.clone(), files: hello.files, size: hello.size, ammo: hello.ammo, power: fine(hello.power), angle: fine(hello.angle), entry: hello.entry, names: hello.names.iter().take(TOLD).map(|n| safe_name(n)).collect() }) } else { host.ask(Some((hello.files, hello.size)), &name, &code(&them, &self.me.print, &a, &b)) }.recv_timeout(Duration::from_secs(290)).unwrap_or(false); self.asking.store(false, Ordering::SeqCst); if !known { let mut t = self.turned_away.lock().unwrap(); *t = if r { None } else { Some((t.filter(|t| t.1.elapsed() < FORGOTTEN).map_or(1, |t| t.0 + 1), Instant::now())) } } r };
        let fits = !yes || roomy(hello.size, &[std::env::temp_dir(), host.inbox()]); if !fits { host.lost(&name, true) } let yes = yes && fits;
        s.write_all(&[if fits { yes as u8 } else { FULL }])?; s.flush()?;
        if !yes { s.conn.send_close_notify(); return s.flush() }
        s.sock.settle(300_000); let h: Header = read_frame(&mut s).inspect_err(|_| if known { host.lost(&name, false) })?;
        if h.files.is_empty() || h.files.len() > MAX_FILES || total(&h.files).is_none_or(|t| t > MAX_SIZE || !roomy(t, &[std::env::temp_dir(), host.inbox()])) || !h.power.is_finite() || !h.angle.is_finite() { return Err(bad()) }
        // What arrives has to be what they said yes to.
        if h.files.len() != hello.files || total(&h.files) != Some(hello.size) || h.files.iter().zip(&hello.names).any(|(f, n)| f.name != *n) { if known { host.lost(&name, false) } return Err(bad()) }
        host.add(&them, &name); s.sock.settle(60_000); // only now: their side has confirmed the code too
        let tmp = std::env::temp_dir().join(format!("splat-{}", hexed(&random::<8>()))); let got = self.save(&mut s, &h, &name, &tmp); let _ = fs::remove_dir_all(&tmp);
        s.write_all(&[got.is_ok() as u8])?; s.conn.send_close_notify(); let _ = s.flush();
        match got { Ok(files) => host.caught(Caught { name, from: them, files, ammo: h.ammo, power: h.power, angle: h.angle, entry: h.entry, offered: known }), Err(e) => { eprintln!("Splat could not save: {e}"); host.lost(&name, true) } }
        Ok(())
    }
    fn save(&self, s: &mut impl Read, h: &Header, name: &str, tmp: &Path) -> io::Result<Vec<PathBuf>> {
        fs::create_dir(tmp)?; let mut buf = vec![0; CHUNK]; let part = |i: usize| tmp.join(i.to_string());
        for (i, f) in h.files.iter().enumerate() {
            let (mut out, mut left) = (fs::File::create_new(part(i))?, f.size as usize);
            while left > 0 { let n = s.read(&mut buf[..left.min(CHUNK)])?; if n == 0 { return Err(ErrorKind::UnexpectedEof.into()) } out.write_all(&buf[..n])?; left -= n }
        }
        let mut home = self.host.inbox(); // several files get a folder of their own, so they arrive together
        if h.files.len() > 1 { home = free(&home, &format!("{}'s files", safe_name(name)), |p| fs::create_dir(p))? }
        h.files.iter().enumerate().map(|(i, f)| place(&part(i), &f.name, &home)).collect()
    }
}
/// Everything together. None if the numbers can't be real.
fn total(f: &[Item]) -> Option<i64> { f.iter().try_fold(0i64, |t, f| if f.size < 0 { None } else { t.checked_add(f.size) }) }
/// Whether that much fits in all of these, with a little left for the Mac. If macOS won't say, trying is the only way to know.
fn roomy(size: i64, places: &[PathBuf]) -> bool { places.iter().all(|p| crate::mac::room(p).is_none_or(|r| r.saturating_sub(500_000_000) >= size)) }
/// Lands copies of your own files, the same way a friend's would.
pub fn keep(files: &[PathBuf], inbox: &Path, name: &str) -> io::Result<Vec<PathBuf>> {
    let tmp = tempfile::Builder::new().prefix("splat-").tempdir()?;
    let home = if files.len() > 1 { free(inbox, &format!("{}'s files", safe_name(name)), |p| fs::create_dir(p))? } else { inbox.into() };
    files.iter().enumerate().map(|(i, f)| { let part = tmp.path().join(i.to_string()); fs::copy(f, &part)?; place(&part, &f.file_name().unwrap_or_default().to_string_lossy(), &home) }).collect()
}
/// Tries `take` on names nothing else is using until one sticks.
fn free(dir: &Path, raw: &str, take: impl Fn(&Path) -> io::Result<()>) -> io::Result<PathBuf> {
    let (stem, ext) = match raw.rfind('.') { Some(i) if i > 0 && i + 1 < raw.len() && !raw[i..].contains(' ') => raw.split_at(i), _ => (raw, "") };
    for i in 1..10_000 {
        let p = dir.join(if i == 1 { raw.to_string() } else { format!("{stem} {i}{ext}") });
        match take(&p) { Err(e) if e.kind() == ErrorKind::AlreadyExists => continue, r => return r.map(|_| p) }
    }
    Err(ErrorKind::AlreadyExists.into())
}
fn safe_name(raw: &str) -> String {
    let n = raw.replace(':', "-"); let n = n.split('/').rfind(|s| !s.is_empty()).unwrap_or("");
    let mut n = tidy(n); while n.len() > 200 { n.remove(0); }
    let n = n.trim_start_matches('.'); if n.is_empty() { "surprise".into() } else { n.into() }
}
fn quarantine(p: &Path) -> io::Result<()> {
    let p = CString::new(p.as_os_str().as_encoded_bytes()).map_err(io::Error::other)?;
    let mark = format!("0083;{:08x};Splat;", SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    if unsafe { libc::setxattr(p.as_ptr(), c"com.apple.quarantine".as_ptr(), mark.as_ptr().cast(), mark.len(), 0, 0) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let c = |p: &Path| CString::new(p.as_os_str().as_encoded_bytes()).map_err(io::Error::other);
    let (from, to) = (c(from)?, c(to)?);
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}
/// Copy on the destination volume, then publish a complete, quarantined file without replacing anything.
fn copy_landing(tmp: &Path, raw: &str, dir: &Path, tag: impl FnOnce(&Path) -> io::Result<()>, copy: impl FnOnce(&mut fs::File, &mut fs::File) -> io::Result<u64>) -> io::Result<PathBuf> {
    let stage = tempfile::Builder::new().prefix(".splat-").tempdir_in(dir)?;
    let ready = stage.path().join("file"); let mut out = fs::File::create_new(&ready)?;
    tag(&ready)?; // Filesystems that cannot store quarantine fail before any content is copied.
    copy(&mut fs::File::open(tmp)?, &mut out)?; out.sync_all()?; drop(out);
    free(dir, &safe_name(raw), |p| match rename_new(&ready, p) {
        Err(e) if e.raw_os_error() == Some(libc::ENOTSUP) => fs::hard_link(&ready, p),
        r => r,
    })
}
/// Never overwrites, and marks the file as coming from someone else so macOS checks it on opening.
fn place(tmp: &Path, raw: &str, dir: &Path) -> io::Result<PathBuf> {
    quarantine(tmp)?;
    match free(dir, &safe_name(raw), |p| rename_new(tmp, p)) {
        Err(e) if matches!(e.raw_os_error(), Some(libc::EXDEV | libc::ENOTSUP)) => copy_landing(tmp, raw, dir, quarantine, |from, to| io::copy(from, to)),
        r => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn discovery_rejects_malformed_ids() {
        for service in ["someone|aaaaaaaéaaaaaaa", "someone|0123456789abcdeg", "someone|0123456789abcde", "someone|0123456789abcdef0", "someone|0123456789ABCDEF", "someone"] { assert_eq!(advertised_peer(service), None, "{service}") }
        assert_eq!(advertised_peer("name|with|0123456789abcdef"), Some(("name|with", "0123456789abcdef")));
        assert_eq!(advertised_peer("|0123456789abcdef"), Some(("", "0123456789abcdef")));
    }

    #[test] fn receivers_limit_connections_and_reuse_finished_slots() {
        let receivers = Receivers::default(); let mut workers = vec![];
        for _ in 0..MAX_RECEIVERS {
            let (tx, rx) = std::sync::mpsc::channel();
            let worker = receivers.spawn(move || { let _ = rx.recv(); }).unwrap().unwrap(); workers.push((tx, worker));
        }
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap(); let socket = listener.accept().unwrap().0;
        client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        assert!(receivers.spawn(move || { drop(socket); panic!("overloaded receiver ran") }).unwrap().is_none());
        assert_eq!(client.read(&mut [0]).unwrap(), 0); // the rejected connection is closed immediately
        for (tx, worker) in workers { tx.send(()).unwrap(); worker.join().unwrap(); }
        assert_eq!(receivers.active.load(Ordering::Relaxed), 0);
        receivers.spawn(|| {}).unwrap().unwrap().join().unwrap();
    }

    fn landing_fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let root = tempfile::tempdir().unwrap(); let source = root.path().join("source"); let inbox = root.path().join("inbox");
        fs::write(&source, "complete contents").unwrap(); fs::create_dir(&inbox).unwrap();
        (root, source, inbox)
    }

    #[test] fn destination_copy_is_quarantined_and_published_without_overwriting() {
        use std::os::fd::AsRawFd;
        let (_root, source, inbox) = landing_fixture(); fs::write(inbox.join("a.txt"), "existing").unwrap();
        let mut staged = PathBuf::new();
        let landed = copy_landing(&source, "a.txt", &inbox, |p| { staged = p.to_path_buf(); quarantine(p) }, |from, to| {
            assert!(!inbox.join("a 2.txt").exists());
            assert!(unsafe { libc::fgetxattr(to.as_raw_fd(), c"com.apple.quarantine".as_ptr(), std::ptr::null_mut(), 0, 0, 0) } > 0);
            io::copy(from, to)
        }).unwrap();
        assert_eq!(landed, inbox.join("a 2.txt")); assert_eq!(fs::read_to_string(&landed).unwrap(), "complete contents");
        assert_eq!(fs::read_to_string(inbox.join("a.txt")).unwrap(), "existing"); assert!(!staged.parent().unwrap().exists());
        let p = CString::new(landed.as_os_str().as_encoded_bytes()).unwrap();
        assert!(unsafe { libc::getxattr(p.as_ptr(), c"com.apple.quarantine".as_ptr(), std::ptr::null_mut(), 0, 0, 0) } > 0);
        assert_eq!(fs::read_dir(inbox).unwrap().count(), 2);
    }

    #[test] fn failed_destination_copy_removes_partial_content() {
        let (_root, source, inbox) = landing_fixture();
        let error = copy_landing(&source, "a.txt", &inbox, quarantine, |_, to| { to.write_all(b"partial")?; Err(io::Error::from_raw_os_error(libc::ENOSPC)) }).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::ENOSPC)); assert_eq!(fs::read_dir(inbox).unwrap().count(), 0);
        assert_eq!(fs::read_to_string(source).unwrap(), "complete contents");
    }

    #[test] fn failed_quarantine_never_copies_content_or_publishes_a_file() {
        let (_root, source, inbox) = landing_fixture();
        let error = copy_landing(&source, "a.txt", &inbox, |_| Err(ErrorKind::PermissionDenied.into()), |_, _| panic!("copied before quarantine")).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PermissionDenied); assert_eq!(fs::read_dir(inbox).unwrap().count(), 0);
        assert_eq!(fs::read_to_string(source).unwrap(), "complete contents");
    }

    #[test] fn sizes_add_up() {
        let f = |s: &[i64]| total(&s.iter().map(|s| Item { name: "f".into(), size: *s }).collect::<Vec<_>>());
        assert_eq!(f(&[1, 5_000_000_000]), Some(5_000_000_001)); assert_eq!(f(&[3, -1]), None); assert_eq!(f(&[i64::MAX, 1]), None);
        let here = [std::env::temp_dir()]; assert!(roomy(1, &here)); assert!(!roomy(i64::MAX, &here));
    }
    #[test] fn names() { for (a, b) in [("../../etc/passwd", "passwd"), ("...", "surprise"), (".hidden", "hidden"), ("a:b.txt", "a-b.txt"), ("a/b/", "b"), ("x\n.txt", "x.txt"), ("", "surprise"), ("é.txt", "é.txt")] { assert_eq!(safe_name(a), b, "{a}") } }
    #[test] fn never_overwrites() {
        let d = std::env::temp_dir().join(format!("splat-test-{}", hexed(&random::<4>()))); fs::create_dir(&d).unwrap();
        let put = |s: &str| { let t = d.join("tmp"); fs::write(&t, s).unwrap(); place(&t, "a.txt", &d).unwrap() }; let all = [put("1"), put("2"), put("3")];
        assert_eq!(all.each_ref().map(|p| fs::read_to_string(p).unwrap()), ["1", "2", "3"]); assert_eq!(all[1].file_name().unwrap(), "a 2.txt"); fs::remove_dir_all(d).unwrap();
    }
    #[test] fn codes() { let (a, b) = ([1; 32], [2; 32]); let c = code("x", "y", &a, &b); assert_eq!(c.len(), 7); assert_ne!(c, code("y", "x", &a, &b)); assert_ne!(c, code("x", "y", &b, &a)) }
    struct Quiet; // knows everyone, ducks everything
    impl Host for Quiet {
        fn name(&self) -> String { "q".into() } fn inbox(&self) -> PathBuf { "/nowhere".into() } fn paused(&self) -> bool { true } fn knows(&self, _: &str) -> bool { true } fn add(&self, _: &str, _: &str) {}
        fn ask(&self, _: Option<(usize, i64)>, _: &str, _: &str) -> Receiver<bool> { std::sync::mpsc::channel().1 } fn offer(&self, _: Offer) -> Receiver<bool> { panic!("asked while ducking") } fn caught(&self, _: Caught) { panic!("caught something") } fn peers(&self, _: Vec<Peer>) {}
    }
    struct Friend { yes: bool, inbox: PathBuf, asked: Mutex<Vec<(usize, i64)>> } // knows everyone, but is asked each time
    impl Host for Friend {
        fn name(&self) -> String { "f".into() } fn inbox(&self) -> PathBuf { self.inbox.clone() } fn knows(&self, _: &str) -> bool { true } fn add(&self, _: &str, _: &str) {}
        fn ask(&self, _: Option<(usize, i64)>, _: &str, _: &str) -> Receiver<bool> { panic!("no code needed") } fn offer(&self, o: Offer) -> Receiver<bool> { assert_eq!(o.ammo.as_deref(), Some("egg")); assert_eq!(o.names, ["Cargo.toml"]); assert_eq!(fs::read_dir(&self.inbox).unwrap().count(), self.asked.lock().unwrap().len() * self.yes as usize); self.asked.lock().unwrap().push((o.files, o.size)); let (t, r) = std::sync::mpsc::channel(); let _ = t.send(self.yes); r }
        fn caught(&self, _: Caught) {} fn peers(&self, _: Vec<Peer>) {}
    }
    #[test] fn a_slow_stranger_is_hung_up_on() {
        let net = Net::new(Identity::load(None).unwrap(), Arc::new(Quiet)); let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let mut c = TcpStream::connect(l.local_addr().unwrap()).unwrap(); let s = l.accept().unwrap().0;
        // The start of a real hello, one byte at a time: never silent for long, never finished.
        thread::spawn(move || for b in [22u8, 3, 1, 2, 0].into_iter().chain(std::iter::repeat(1)) { if c.write_all(&[b]).is_err() { return } thread::sleep(Duration::from_millis(50)) });
        let t = Instant::now(); assert!(net.receive_within(s, Duration::from_millis(400)).is_err()); assert!((Duration::from_millis(350)..Duration::from_secs(2)).contains(&t.elapsed()), "{:?}", t.elapsed());
    }
    struct Wary(Mutex<Vec<(usize, i64)>>); // knows nobody and always says no
    impl Host for Wary {
        fn name(&self) -> String { "w".into() } fn inbox(&self) -> PathBuf { "/nowhere".into() } fn knows(&self, _: &str) -> bool { false } fn add(&self, _: &str, _: &str) { panic!("let a stranger in") }
        fn ask(&self, what: Option<(usize, i64)>, _: &str, _: &str) -> Receiver<bool> { self.0.lock().unwrap().push(what.unwrap()); let (t, r) = std::sync::mpsc::channel(); let _ = t.send(false); r }
        fn offer(&self, _: Offer) -> Receiver<bool> { panic!("splatted by a stranger") } fn caught(&self, _: Caught) { panic!("caught something") } fn peers(&self, _: Vec<Peer>) {}
    }
    #[test] fn strangers_cant_keep_knocking() {
        let host = Arc::new(Wary(Mutex::default())); let (them, l) = (Net::new(Identity::load(None).unwrap(), host.clone()), std::net::TcpListener::bind("127.0.0.1:0").unwrap()); let (at, id) = (l.local_addr().unwrap(), them.me.print[..16].to_string());
        let theirs = them.clone(); thread::spawn(move || for s in l.incoming().flatten() { let _ = theirs.receive(s); });
        let f = [PathBuf::from("Cargo.toml")]; let size = f[0].metadata().unwrap().len() as i64; let knock = || { let me = Net::new(Identity::load(None).unwrap(), Arc::new(Quiet)); assert_eq!(me.send(&Peer { id: id.clone(), name: "w".into(), place: Place::At(at) }, &Shot { files: &f, ammo: "egg", power: 1., angle: 0., side: Side::Ahead }), Outcome::Ducked) };
        for _ in 0..3 { knock() } assert_eq!(*host.0.lock().unwrap(), [(1, size)]); // a new key each time, and still only one question
        *them.turned_away.lock().unwrap() = Some((1, Instant::now() - WAIT[0])); knock(); assert_eq!(host.0.lock().unwrap().len(), 2); assert_eq!(them.turned_away.lock().unwrap().unwrap().0, 2);
    }
    #[test] fn names_cant_hide() { assert_eq!(clean("Ma\u{202E}ria\u{2028}!"), "Maria!"); assert_eq!(clean("👩‍💻"), "👩‍💻"); assert_eq!(tidy("cute\u{202E}gpj.exe\n"), "cutegpj.exe") }
    #[test] fn friends_are_asked_every_time() {
        for yes in [false, true] {
            let inbox = std::env::temp_dir().join(format!("splat-test-{}", hexed(&random::<4>()))); fs::create_dir(&inbox).unwrap(); let host = Arc::new(Friend { yes, inbox: inbox.clone(), asked: Mutex::default() });
            let (them, l) = (Net::new(Identity::load(None).unwrap(), host.clone()), std::net::TcpListener::bind("127.0.0.1:0").unwrap()); let (at, id) = (l.local_addr().unwrap(), them.me.print[..16].to_string()); thread::spawn(move || for s in l.incoming().flatten() { let _ = them.receive(s); });
            let me = Net::new(Identity::load(None).unwrap(), Arc::new(Quiet)); let f = [PathBuf::from("Cargo.toml")]; let size = f[0].metadata().unwrap().len() as i64;
            for _ in 0..2 { assert_eq!(me.send(&Peer { id: id.clone(), name: "f".into(), place: Place::At(at) }, &Shot { files: &f, ammo: "egg", power: 1., angle: 0., side: Side::Ahead }), if yes { Outcome::Hit } else { Outcome::Ducked }) }
            assert_eq!(*host.asked.lock().unwrap(), [(1, size); 2]); assert_eq!(fs::read_dir(&inbox).unwrap().count(), if yes { 2 } else { 0 }); fs::remove_dir_all(inbox).unwrap();
        }
    }
    /// Throws at a Mac that hangs up on the first `drops` hellos.
    fn throw(drops: usize, stranger: bool) -> Outcome {
        let (them, l) = (Net::new(Identity::load(None).unwrap(), Arc::new(Quiet)), std::net::TcpListener::bind("127.0.0.1:0").unwrap()); let at = l.local_addr().unwrap();
        let id = if stranger { "0".repeat(16) } else { them.me.print[..16].to_string() }; thread::spawn(move || for (i, s) in l.incoming().flatten().enumerate() { if i >= drops { let _ = them.receive(s); } });
        let me = Net::new(Identity::load(None).unwrap(), Arc::new(Quiet)); let f = [PathBuf::from("Cargo.toml")];
        me.send(&Peer { id, name: "q".into(), place: Place::At(at) }, &Shot { files: &f, ammo: "egg", power: 1., angle: 0., side: Side::Ahead })
    }
    #[test] fn a_dropped_hello_is_tried_again() { assert_eq!(throw(0, false), Outcome::Ducked); assert_eq!(throw(1, false), Outcome::Ducked); assert_eq!(throw(2, false), failed("Can't reach q")) }
    #[test] fn a_stranger_gets_nothing() { assert_eq!(throw(0, true), failed("That isn't really q")); assert_eq!(throw(1, true), failed("That isn't really q")) }
    /// Someone who shows no certificate gets nothing back, not even the first reply.
    #[test] fn no_certificate_no_entry() {
        let net = Net::new(Identity::load(None).unwrap(), Arc::new(Quiet)); let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let at = l.local_addr().unwrap();
        let t = thread::spawn(move || net.receive(l.accept().unwrap().0)); let p = Arc::new(ring::default_provider());
        let c = ClientConfig::builder_with_provider(p.clone()).with_protocol_versions(&[&TLS13]).unwrap().dangerous().with_custom_certificate_verifier(Arc::new(AnyCert(p))).with_no_client_auth();
        let mut s = StreamOwned::new(ClientConnection::new(Arc::new(c), ServerName::try_from("splat").unwrap()).unwrap(), TcpStream::connect(at).unwrap());
        let _ = s.write_all(&[0; 32]); let mut b = [0; 32]; let e = s.read_exact(&mut b).unwrap_err().to_string();
        assert!(e.contains("CertificateRequired"), "{e}"); assert!(t.join().unwrap().is_err());
    }
}
