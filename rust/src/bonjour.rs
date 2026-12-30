//! macOS's own discovery, so it also finds Macs over direct Mac-to-Mac Wi-Fi (AWDL) when there's no shared network.
use std::{ffi::{c_char, c_void, CStr, CString}, io, net::{Ipv6Addr, SocketAddr, SocketAddrV6, TcpListener, TcpStream}, os::{fd::{AsRawFd, FromRawFd}, unix::net::UnixStream}, ptr::null, sync::{atomic::{AtomicBool, Ordering}, Mutex}, thread, time::{Duration, Instant}};

const KIND: &CStr = c"_splatfile._tcp";
const NEARBY: u32 = 0x20000 | 0x100000; // include P2P and AWDL
const MORE: u32 = 1;
const ADD: u32 = 2;
const REFUSED: i32 = -65570; // macOS: this app may not look at the local network
type Ref = *mut c_void;
type Str = *const c_char;
type OnBrowse = unsafe extern "C" fn(Ref, u32, u32, i32, Str, Str, Str, *mut c_void);
type OnRegister = unsafe extern "C" fn(Ref, u32, i32, Str, Str, Str, *mut c_void);
type OnResolve = unsafe extern "C" fn(Ref, u32, u32, i32, Str, Str, u16, u16, *const u8, *mut c_void);
type OnAddress = unsafe extern "C" fn(Ref, u32, u32, i32, Str, *const libc::sockaddr, u32, *mut c_void);
extern "C" {
    fn DNSServiceRegister(r: *mut Ref, flags: u32, iface: u32, name: Str, kind: Str, domain: Str, host: Str, port: u16, len: u16, txt: *const c_void, cb: *const c_void, ctx: *mut c_void) -> i32;
    fn DNSServiceBrowse(r: *mut Ref, flags: u32, iface: u32, kind: Str, domain: Str, cb: OnBrowse, ctx: *mut c_void) -> i32;
    fn DNSServiceResolve(r: *mut Ref, flags: u32, iface: u32, name: Str, kind: Str, domain: Str, cb: OnResolve, ctx: *mut c_void) -> i32;
    fn DNSServiceGetAddrInfo(r: *mut Ref, flags: u32, iface: u32, protocols: u32, host: Str, cb: OnAddress, ctx: *mut c_void) -> i32;
    fn DNSServiceProcessResult(r: Ref) -> i32;
    fn DNSServiceRefSockFD(r: Ref) -> i32;
    fn DNSServiceRefDeallocate(r: Ref);
}
static BLOCKED: AtomicBool = AtomicBool::new(false);
/// Someone clicked Don't Allow when macOS asked about the local network. Goes back to false by itself once they allow it.
pub fn blocked() -> bool { BLOCKED.load(Ordering::Relaxed) }
static SEEN: AtomicBool = AtomicBool::new(false);
/// Something has turned up on the local network, even if only ourselves, so macOS is letting us look.
pub fn seen() -> bool { SEEN.load(Ordering::Relaxed) }
unsafe fn text(p: Str) -> String { if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into() } }

/// Our name on the network, for as long as this lives. If the discovery service restarts or isn't there yet, it asks again until friends can see us.
pub struct Ad { _stop: UnixStream, #[cfg(test)] fd: std::sync::Arc<std::sync::atomic::AtomicI32> }
pub fn advertise(name: &str, port: u16) -> Option<Ad> {
    let (n, (stop, stopped)) = (CString::new(name).ok()?, UnixStream::pair().ok()?); #[cfg(test)] let fd = std::sync::Arc::new(std::sync::atomic::AtomicI32::new(-1)); #[cfg(test)] let told = fd.clone();
    unsafe extern "C" fn heard(_: Ref, _: u32, err: i32, _: Str, _: Str, _: Str, lost: *mut c_void) { if err != 0 { *(lost as *mut bool) = true } }
    // True once `stop` is gone, false when there's something to read.
    let over = move |also: i32, wait: i32| { let mut p = [libc::pollfd { fd: stopped.as_raw_fd(), events: libc::POLLIN, revents: 0 }, libc::pollfd { fd: also, events: libc::POLLIN, revents: 0 }]; unsafe { libc::poll(p.as_mut_ptr(), 2, wait) }; p[0].revents != 0 };
    thread::Builder::new().name("splat-ad".into()).spawn(move || loop {
        let (mut r, mut lost): (Ref, bool) = (std::ptr::null_mut(), false); let e = unsafe { DNSServiceRegister(&mut r, NEARBY, 0, n.as_ptr(), KIND.as_ptr(), null(), null(), port.to_be(), 0, null(), heard as OnRegister as *const c_void, (&raw mut lost).cast()) };
        if e == 0 {
            let f = unsafe { DNSServiceRefSockFD(r) }; #[cfg(test)] told.store(f, std::sync::atomic::Ordering::SeqCst);
            let done = loop { if over(f, -1) { break true } if unsafe { DNSServiceProcessResult(r) != 0 || (&raw const lost).read_volatile() } { break false } }; unsafe { DNSServiceRefDeallocate(r) } if done { return }
        } else { eprintln!("Splat: Bonjour refused to advertise ({e})") }
        if over(-1, 2000) { return }
    }).ok()?;
    Some(Ad { _stop: stop, #[cfg(test)] fd })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Service { pub name: String, domain: String, iface: u32 }
struct Found { seen: Vec<Service>, lost: bool, tell: Box<dyn FnMut(&[Service])> }
/// Watches forever, calling `tell` with everyone in sight each time that changes.
pub fn browse(tell: impl FnMut(&[Service]) + 'static) {
    unsafe extern "C" fn on(_: Ref, flags: u32, iface: u32, err: i32, name: Str, _: Str, domain: Str, ctx: *mut c_void) {
        let f = &mut *(ctx as *mut Found); if err != 0 { f.lost = true; if err == REFUSED { BLOCKED.store(true, Ordering::Relaxed) } return }
        BLOCKED.store(false, Ordering::Relaxed); SEEN.store(true, Ordering::Relaxed); let s = Service { name: text(name), domain: text(domain), iface };
        f.seen.retain(|x| *x != s); if flags & ADD != 0 { f.seen.push(s) }
        if flags & MORE == 0 { (f.tell)(&f.seen) }
    }
    let mut f = Found { seen: vec![], lost: false, tell: Box::new(tell) };
    loop {
        let mut r: Ref = std::ptr::null_mut();
        unsafe { if DNSServiceBrowse(&mut r, NEARBY, 0, KIND.as_ptr(), null(), on, (&mut f as *mut Found).cast()) == 0 { while DNSServiceProcessResult(r) == 0 && !(&raw const f.lost).read_volatile() {} DNSServiceRefDeallocate(r) } }
        f.lost = false; f.seen.clear(); (f.tell)(&f.seen); thread::sleep(Duration::from_secs(3)); // the discovery service restarted, or macOS said no: ask again
    }
}
/// Runs a question until `done`, or for a few seconds.
unsafe fn pump(r: Ref, secs: u64, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(secs);
    while !done() {
        let left = end.saturating_duration_since(Instant::now()).as_millis() as i32;
        let mut p = libc::pollfd { fd: DNSServiceRefSockFD(r), events: libc::POLLIN, revents: 0 };
        if left <= 0 || libc::poll(&mut p, 1, left) <= 0 || DNSServiceProcessResult(r) != 0 { break }
    }
    DNSServiceRefDeallocate(r);
}
/// Is this address on direct Mac-to-Mac Wi-Fi? Slower than a shared network, so it goes last.
pub fn direct(a: &SocketAddr) -> bool {
    let SocketAddr::V6(a) = a else { return false }; let mut n = [0 as c_char; libc::IF_NAMESIZE];
    a.scope_id() != 0 && unsafe { !libc::if_indextoname(a.scope_id(), n.as_mut_ptr()).is_null() && matches!(&CStr::from_ptr(n.as_ptr()).to_bytes()[..3], b"awd" | b"llw") }
}
/// Every address a service answers on.
pub fn resolve(s: &Service) -> Vec<SocketAddr> {
    type Spot = Mutex<Option<(String, u16, u32)>>;
    type List = Mutex<(Vec<SocketAddr>, bool)>;
    unsafe extern "C" fn found(_: Ref, _: u32, iface: u32, err: i32, _: Str, host: Str, port: u16, _: u16, _: *const u8, ctx: *mut c_void) {
        if err == 0 { *(*(ctx as *const Spot)).lock().unwrap() = Some((text(host), u16::from_be(port), iface)) }
    }
    unsafe extern "C" fn address(_: Ref, flags: u32, iface: u32, err: i32, _: Str, a: *const libc::sockaddr, _: u32, ctx: *mut c_void) {
        let mut v = (*(ctx as *const List)).lock().unwrap();
        if err == 0 && flags & ADD != 0 && !a.is_null() {
            if (*a).sa_family as i32 == libc::AF_INET { v.0.push(SocketAddr::from(((*(a as *const libc::sockaddr_in)).sin_addr.s_addr.to_ne_bytes(), 0))) }
            else if (*a).sa_family as i32 == libc::AF_INET6 {
                let s = &*(a as *const libc::sockaddr_in6); let ip = Ipv6Addr::from(s.sin6_addr.s6_addr);
                let scope = if ip.segments()[0] & 0xffc0 != 0xfe80 { 0 } else if s.sin6_scope_id != 0 { s.sin6_scope_id } else { iface };
                v.0.push(SocketAddrV6::new(ip, 0, 0, scope).into());
            }
        }
        if flags & MORE == 0 && !v.0.is_empty() { v.1 = true }
    }
    let (Ok(n), Ok(d)) = (CString::new(s.name.as_str()), CString::new(s.domain.as_str())) else { return vec![] };
    let (spot, list, mut r): (Spot, List, Ref) = (Mutex::new(None), Mutex::new((vec![], false)), std::ptr::null_mut());
    unsafe {
        if DNSServiceResolve(&mut r, NEARBY, s.iface, n.as_ptr(), KIND.as_ptr(), d.as_ptr(), found, &spot as *const Spot as *mut c_void) != 0 { return vec![] }
        pump(r, 5, || spot.lock().unwrap().is_some());
        let Some((host, port, iface)) = spot.lock().unwrap().take() else { return vec![] };
        let Ok(host) = CString::new(host) else { return vec![] };
        if DNSServiceGetAddrInfo(&mut r, NEARBY, iface, 0, host.as_ptr(), address, &list as *const List as *mut c_void) != 0 { return vec![] }
        pump(r, 4, || list.lock().unwrap().1);
        let mut v = std::mem::take(&mut list.lock().unwrap().0);
        for a in &mut v { a.set_port(port) } v
    }
}
/// macOS drops everything that comes in over direct Mac-to-Mac Wi-Fi, replies too, unless the socket asks for it. So both ends ask.
const RECV_ANYIF: i32 = 0x1104;
/// Connects on any network, direct Wi-Fi included.
pub fn connect(to: &SocketAddr, wait: Duration) -> io::Result<TcpStream> {
    unsafe {
        let fd = libc::socket(if to.is_ipv6() { libc::AF_INET6 } else { libc::AF_INET }, libc::SOCK_STREAM, 0); if fd < 0 { return Err(io::Error::last_os_error()) }
        let s = TcpStream::from_raw_fd(fd); libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
        for o in [RECV_ANYIF, libc::SO_NOSIGPIPE] { if libc::setsockopt(fd, libc::SOL_SOCKET, o, (&1i32 as *const i32).cast(), 4) != 0 { return Err(io::Error::last_os_error()) } }
        s.set_nonblocking(true)?;
        let r = match to {
            SocketAddr::V4(a) => { let mut q: libc::sockaddr_in = std::mem::zeroed(); q.sin_len = 16; q.sin_family = libc::AF_INET as u8; q.sin_port = a.port().to_be(); q.sin_addr.s_addr = u32::from_ne_bytes(a.ip().octets()); libc::connect(fd, (&q as *const libc::sockaddr_in).cast(), 16) }
            SocketAddr::V6(a) => { let mut q: libc::sockaddr_in6 = std::mem::zeroed(); q.sin6_len = 28; q.sin6_family = libc::AF_INET6 as u8; q.sin6_port = a.port().to_be(); q.sin6_addr.s6_addr = a.ip().octets(); q.sin6_scope_id = a.scope_id(); libc::connect(fd, (&q as *const libc::sockaddr_in6).cast(), 28) }
        };
        if r != 0 {
            let e = io::Error::last_os_error(); if e.raw_os_error() != Some(libc::EINPROGRESS) { return Err(e) }
            let end = Instant::now() + wait;
            loop {
                let left = end.saturating_duration_since(Instant::now()).as_millis() as i32; if left <= 0 { return Err(io::ErrorKind::TimedOut.into()) }
                let mut p = libc::pollfd { fd, events: libc::POLLOUT, revents: 0 }; let n = libc::poll(&mut p, 1, left); if n > 0 { break }
                if n < 0 { let e = io::Error::last_os_error(); if e.kind() != io::ErrorKind::Interrupted { return Err(e) } }
            }
            if let Some(e) = s.take_error()? { return Err(e) }
        }
        s.set_nonblocking(false)?; Ok(s)
    }
}
/// Listens on every network, direct Wi-Fi included.
pub fn listen() -> io::Result<TcpListener> {
    unsafe {
        let fd = libc::socket(libc::AF_INET6, libc::SOCK_STREAM, 0); if fd < 0 { return Err(io::Error::last_os_error()) }
        let l = TcpListener::from_raw_fd(fd); libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
        let set = |level, name, v: i32| { libc::setsockopt(fd, level, name, (&v as *const i32).cast(), 4) };
        set(libc::IPPROTO_IPV6, libc::IPV6_V6ONLY, 0); set(libc::SOL_SOCKET, RECV_ANYIF, 1);
        let mut a: libc::sockaddr_in6 = std::mem::zeroed(); a.sin6_len = 28; a.sin6_family = libc::AF_INET6 as u8;
        if libc::bind(fd, (&a as *const libc::sockaddr_in6).cast(), 28) != 0 || libc::listen(fd, 16) != 0 { return Err(io::Error::last_os_error()) }
        Ok(l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{Read, Write}, sync::mpsc::channel};
    /// A friend turns up, loses the discovery service (as when it restarts), comes back by themselves, and leaves.
    #[test] fn friends_come_and_go() {
        let name = format!("check {}", std::process::id()); let (tx, rx) = channel(); let me = name.clone(); thread::spawn(move || browse(move |v| { let _ = tx.send(v.iter().any(|s| s.name == me)); }));
        let wait = |want: bool| { let end = Instant::now() + Duration::from_secs(12); while let Ok(b) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) { if b == want { return true } } false };
        let ad = advertise(&name, 4242).unwrap(); assert!(wait(true), "never seen"); unsafe { libc::shutdown(ad.fd.load(Ordering::SeqCst), libc::SHUT_RDWR) };
        assert!(wait(false), "still there without the service"); assert!(wait(true), "never came back"); drop(ad); assert!(wait(false), "never left");
    }
    #[test] fn connects_asking_for_direct_wifi() {
        let l = listen().unwrap(); let port = l.local_addr().unwrap().port();
        for at in [SocketAddr::from(([127, 0, 0, 1], port)), SocketAddr::from((Ipv6Addr::LOCALHOST, port))] {
            let mut a = connect(&at, Duration::from_secs(2)).unwrap(); let mut b = l.accept().unwrap().0; a.write_all(b"hi").unwrap(); let mut h = [0; 2]; b.read_exact(&mut h).unwrap(); assert_eq!(&h, b"hi");
            let (mut v, mut n) = (0i32, 4u32); assert_eq!(unsafe { libc::getsockopt(a.as_raw_fd(), libc::SOL_SOCKET, RECV_ANYIF, (&mut v as *mut i32).cast(), &mut n) }, 0); assert_ne!(v, 0);
        }
    }
    #[test] fn gives_up() {
        let port = { let l = TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap().port() };
        assert_eq!(connect(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_secs(2)).unwrap_err().kind(), io::ErrorKind::ConnectionRefused);
        let t = Instant::now(); assert!(connect(&"192.0.2.1:9".parse().unwrap(), Duration::from_millis(400)).is_err()); assert!(t.elapsed() < Duration::from_secs(2));
    }
}
