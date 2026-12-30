//! Command-line checks: `--catch DIR` waits for files without windows, `--throw F[,F2] --port N | --to NAME` sends them.
use crate::{identity::Identity, net::*};
use std::{io::Write, path::PathBuf, sync::{mpsc::{channel, Receiver, Sender}, Arc, Mutex}, time::Duration};

pub fn arg(k: &str) -> Option<String> { let mut a = std::env::args(); a.find(|x| x == k)?; a.next() }
fn say(s: String) { println!("{s}"); let _ = std::io::stdout().flush(); }
struct Test { name: String, inbox: PathBuf, peers: Mutex<Sender<Vec<Peer>>> }
impl Host for Test {
    fn name(&self) -> String { self.name.clone() }
    fn inbox(&self) -> PathBuf { self.inbox.clone() }
    fn knows(&self, _: &str) -> bool { false }
    fn add(&self, _: &str, _: &str) {}
    fn ask(&self, _: Option<(usize, i64)>, _: &str, code: &str) -> Receiver<bool> { say(format!("code {code}")); let (t, r) = channel(); let _ = t.send(arg("--refuse").is_none()); r }
    fn offer(&self, _: Offer) -> Receiver<bool> { unreachable!("it knows nobody") }
    fn caught(&self, c: Caught) { say(format!("caught {:?} from {} as {:?} entering {:?}", c.files.iter().map(|f| f.strip_prefix(&self.inbox).unwrap_or(f)).collect::<Vec<_>>(), c.name, c.ammo, c.entry)) }
    fn peers(&self, p: Vec<Peer>) { let _ = self.peers.lock().unwrap().send(p); }
}
pub fn run() {
    let (tx, rx) = channel(); let inbox = PathBuf::from(arg("--catch").unwrap_or_default());
    let net = Net::new(Identity::load(None).unwrap(), Arc::new(Test { name: arg("--name").unwrap_or("Test".into()), inbox, peers: Mutex::new(tx) }));
    if arg("--catch").is_some() { say(format!("port {}", net.start().unwrap())); loop { std::thread::sleep(Duration::from_secs(60)) } }
    let files: Vec<PathBuf> = arg("--throw").unwrap().split(',').map(PathBuf::from).collect();
    let peer = if let Some(p) = arg("--port") { Peer { id: arg("--expect").unwrap_or_default(), name: "Port".into(), place: Place::At(([127, 0, 0, 1], p.parse().unwrap()).into()) } } else {
        net.start().unwrap(); let to = arg("--to").unwrap();
        loop { match rx.recv_timeout(Duration::from_secs(12)) { Ok(v) => if let Some(p) = v.into_iter().find(|p| p.name == to) { say(format!("found {to}")); break p }, Err(_) => return say("result: nobody found".into()) } }
    };
    let side = arg("--side").and_then(|s| Side::from(&s)).unwrap_or(Side::Ahead);
    say(format!("result {:?}", net.send(&peer, &Shot { files: &files, ammo: "tomato", power: 0.9, angle: 0.1, side })));
}
