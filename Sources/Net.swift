import AppKit
import CryptoKit
import Network

struct Peer { let id: String, name: String, endpoint: NWEndpoint }
struct Hello: Codable { let name: String, nonce: Data }
struct Item: Codable { let name: String, size: Int64 }
struct Header: Codable { let files: [Item], power: Double, angle: Double, entry: Side?, ammo: String? }
struct Throw { let head: Header, name: String, from: String, files: [URL] }
enum ThrowResult { case hit, ducked, failed(String) }

/// People you've matched a code with. Keyed by certificate fingerprint, so a stranger can't borrow a friend's name.
enum Friends {
    static var testing: Set<String>?
    private(set) static var all: [String: String] { // fingerprint → name
        get { UserDefaults.standard.dictionary(forKey: "people") as? [String: String] ?? [:] }
        set { UserDefaults.standard.set(newValue, forKey: "people") }
    }
    static func knows(_ f: String) -> Bool { testing?.contains(f) ?? (all[f] != nil) }
    static func add(_ f: String, _ name: String) { if testing != nil { testing!.insert(f) } else { all[f] = name } }
    static func forget(_ f: String) { all[f] = nil }
}

/// Finds nearby Macs running Splat and moves one file at a time, over TLS 1.3 with a certificate on both ends.
///
/// First meeting: both Macs show the same six-digit code and both people confirm it. The sender commits to a random number
/// before seeing the receiver's, so someone sitting in the middle can't steer the two codes into matching.
/// After that each side only accepts the exact certificate it met.
///
/// Inside TLS: sender's commitment (32) → receiver's nonce (32) → sender's Hello → receiver's yes/no byte → Header, file → done byte.
final class Net {
    static let shared = Net()
    static let service = "_splatfile._tcp", maxSize: Int64 = 2_000_000_000
    var me: Identity!, myName = "", maxFiles = 500, inbox = URL(fileURLWithPath: "/"), headless = false, onCode: ((String) -> Void)?
    private(set) var peers: [Peer] = []
    var onPeers: (() -> Void)?, onReady: ((UInt16) -> Void)?, onHit: ((Throw) -> Void)?
    private var listener: NWListener?, browser: NWBrowser?, asking = false
    private var myID: String { String(me.print.prefix(16)) }

    private func params() -> NWParameters {
        let t = NWProtocolTLS.Options(), s = t.securityProtocolOptions
        sec_protocol_options_set_local_identity(s, sec_identity_create(me.sec)!)
        sec_protocol_options_set_min_tls_protocol_version(s, .TLSv13)
        sec_protocol_options_set_peer_authentication_required(s, true)
        sec_protocol_options_set_tls_resumption_enabled(s, false)
        // Self-made certificates have no authority to check; who it is gets settled by fingerprint, before anything is sent.
        sec_protocol_options_set_verify_block(s, { _, _, done in done(true) }, .main)
        let p = NWParameters(tls: t, tcp: NWProtocolTCP.Options()); p.includePeerToPeer = true; return p
    }
    private static func peerPrint(_ c: NWConnection) -> String? {
        guard let m = c.metadata(definition: NWProtocolTLS.definition) as? NWProtocolTLS.Metadata else { return nil }
        var der: Data?
        sec_protocol_metadata_access_peer_certificate_chain(m.securityProtocolMetadata) { if der == nil { der = SecCertificateCopyData(sec_certificate_copy_ref($0).takeRetainedValue()) as Data } }
        return der.map(Identity.fingerprint)
    }
    private static func code(_ sender: String, _ receiver: String, _ a: Data, _ b: Data) -> String {
        let h = Array(SHA256.hash(data: Data("splat-pair-1".utf8) + Data(sender.utf8) + Data(receiver.utf8) + a + b))
        let n = (UInt32(h[0]) << 24 | UInt32(h[1]) << 16 | UInt32(h[2]) << 8 | UInt32(h[3])) % 1_000_000, s = String(format: "%06d", n)
        return s.prefix(3) + " " + s.suffix(3)
    }
    private static func nonce() -> Data { SymmetricKey(size: .bits256).withUnsafeBytes { Data($0) } }

    func start() {
        do {
            let l = try NWListener(using: params())
            l.service = NWListener.Service(name: "\(String(myName.prefix(30)))|\(myID)", type: Self.service)
            l.newConnectionHandler = { [weak self] in self?.receive($0) }
            l.stateUpdateHandler = { [weak self] s in
                if case .ready = s, let p = l.port { self?.onReady?(p.rawValue) }
                if case .failed(let e) = s { NSLog("Splat listener failed: \(e)") }
            }
            l.start(queue: .main); listener = l
        } catch { NSLog("Splat could not listen: \(error)") }
        let bp = NWParameters(); bp.includePeerToPeer = true
        let b = NWBrowser(for: .bonjour(type: Self.service, domain: nil), using: bp)
        b.browseResultsChangedHandler = { [weak self] results, _ in
            guard let self else { return }
            var found: [String: Peer] = [:]
            for r in results {
                guard case .service(let raw, _, _, _) = r.endpoint, let bar = raw.lastIndex(of: "|") else { continue }
                let id = String(raw[raw.index(after: bar)...].prefix(16)), name = String(raw[..<bar])
                if id.count == 16, id != self.myID { found[id] = Peer(id: id, name: name.isEmpty ? "Someone" : name, endpoint: r.endpoint) }
            }
            self.peers = found.values.sorted { $0.name < $1.name }; self.onPeers?()
        }
        b.start(queue: .main); browser = b
    }

    /// Tells everyone nearby the new name.
    func rename() {
        guard Prefs.name != myName else { return }
        myName = Prefs.name; listener?.service = NWListener.Service(name: "\(myName)|\(myID)", type: Self.service)
    }

    /// Alerts run from the run loop rather than the main queue, so the connection keeps working while one is open.
    private func ask(_ title: String, _ body: String, _ yes: String, _ no: String, _ then: @escaping (Bool) -> Void) {
        RunLoop.main.perform(inModes: [.common]) {
            let a = NSAlert(); a.messageText = title; a.informativeText = body; a.addButton(withTitle: yes); a.addButton(withTitle: no)
            a.window.level = .screenSaver; NSApp.activate(ignoringOtherApps: true); then(a.runModal() == .alertFirstButtonReturn)
        }
        CFRunLoopWakeUp(CFRunLoopGetMain())
    }
    private static func frame<T: Encodable>(_ v: T) -> Data { let j = try! JSONEncoder().encode(v); return withUnsafeBytes(of: UInt32(j.count).bigEndian) { Data($0) } + j }
    private static func read(_ c: NWConnection, _ n: Int, _ then: @escaping (Data?) -> Void) {
        c.receive(minimumIncompleteLength: n, maximumLength: n) { d, _, _, _ in then(d?.count == n ? d : nil) }
    }
    private static func readFrame<T: Decodable>(_ c: NWConnection, _ t: T.Type, _ then: @escaping (T?) -> Void) {
        read(c, 4) { d in
            guard let n = d?.reduce(0, { $0 << 8 | Int($1) }), (1...262_144).contains(n) else { return then(nil) }
            read(c, n) { then($0.flatMap { try? JSONDecoder().decode(t, from: $0) }) }
        }
    }

    // MARK: Throwing
    func send(_ files: [URL], _ ammo: Ammo, to peer: Peer, power: CGFloat, angle: CGFloat, status: @escaping (String) -> Void = { _ in }, done: @escaping (ThrowResult) -> Void) {
        var finished = false, ready = false
        let c = NWConnection(to: peer.endpoint, using: params()), short = ThrowResult.failed("It fell short. Try again")
        func end(_ r: ThrowResult) { if !finished { finished = true; c.cancel(); done(r) } }
        let items = files.compactMap { f in (try? FileManager.default.attributesOfItem(atPath: f.path)[.size] as? NSNumber).map { Item(name: f.lastPathComponent, size: $0.int64Value) } }
        guard !files.isEmpty, items.count == files.count, files.allSatisfy({ FileManager.default.isReadableFile(atPath: $0.path) }) else { return end(.failed("Couldn't read that file")) }
        guard items.count <= maxFiles else { return end(.failed("Too many files. Put them in a folder")) }
        guard items.reduce(0, { $0 + $1.size }) <= Self.maxSize else { return end(.failed("Too heavy to throw (2 GB max)")) }
        func write(_ d: Data) { c.send(content: d, completion: .contentProcessed { if $0 != nil { end(short) } }) }
        var at = 0, open: FileHandle?, left: Int64 = 0
        func pump() { // one file after another, exactly as many bytes as promised
            while left == 0 { try? open?.close(); open = nil; guard at < files.count else { return }; open = try? FileHandle(forReadingFrom: files[at]); left = items[at].size; at += 1 }
            guard let chunk = try? open?.read(upToCount: Int(min(left, 262_144))), !chunk.isEmpty else { return end(.failed("That file changed mid-air")) }
            left -= Int64(chunk.count); c.send(content: chunk, completion: .contentProcessed { $0 == nil ? pump() : end(short) })
        }
        func begin() {
            guard let them = Self.peerPrint(c), peer.id.isEmpty || them.hasPrefix(peer.id) else { return end(.failed("That isn't really \(peer.name)")) }
            let a = Self.nonce(); write(Data(SHA256.hash(data: a)))
            Self.read(c, 32) { b in
                guard let b else { return end(short) }
                write(Self.frame(Hello(name: self.myName, nonce: a)))
                let code = Self.code(self.me.print, them, a, b), met = Friends.knows(them); self.onCode?(code)
                var mine: Bool? = met || self.headless ? true : nil, theirs: Bool?
                func go() {
                    guard mine == true, theirs == true, !finished else { return }
                    Friends.add(them, peer.name); status("Incoming for \(peer.name)…")
                    write(Self.frame(Header(files: items, power: Double(power), angle: Double(angle), entry: Seats.side(peer.id).opposite, ammo: ammo.rawValue)))
                    pump(); Self.read(c, 1) { $0?.first == 1 ? end(.hit) : end(.failed("It fell apart on the way")) }
                }
                if mine == nil {
                    status("Checking it's really \(peer.name)…")
                    self.ask("Does \(peer.name) see \(code)?", "First throw only. If the same code is on their Mac, nobody is listening in between.", "Yes, throw it", "No, cancel") { ok in
                        if ok { mine = true; if theirs == nil, !finished { status("Waiting for \(peer.name) to say yes…") }; go() } else { end(.failed("Cancelled")) }
                    }
                }
                Self.read(c, 1) { r in guard let r = r?.first else { return end(short) }; if r == 1 { theirs = true; go() } else { end(.ducked) } }
            }
        }
        c.stateUpdateHandler = { s in
            switch s {
            case .ready: if !ready { ready = true; begin() }
            case .failed: end(.failed("Lost sight of \(peer.name)"))
            default: break
            }
        }
        c.start(queue: .main)
        DispatchQueue.main.asyncAfter(deadline: .now() + 10) { if !ready { end(.failed("Can't reach \(peer.name)")) } }
    }

    // MARK: Catching
    private func receive(_ c: NWConnection) {
        var started = false
        c.stateUpdateHandler = { [weak self] s in
            if case .ready = s, !started { started = true; self?.greet(c) }
            if case .failed = s { c.cancel() }
        }
        c.start(queue: .main)
        DispatchQueue.main.asyncAfter(deadline: .now() + 10) { if !started { c.cancel() } }
    }
    private func greet(_ c: NWConnection) {
        guard let them = Self.peerPrint(c) else { return c.cancel() }
        Self.read(c, 32) { commit in
            guard let commit else { return c.cancel() }
            let b = Self.nonce(); c.send(content: b, completion: .contentProcessed { _ in })
            Self.readFrame(c, Hello.self) { hello in
                guard let hello, hello.nonce.count == 32, Data(SHA256.hash(data: hello.nonce)) == commit else { return c.cancel() }
                let name = String(hello.name.filter { !$0.isNewline }.prefix(30)), code = Self.code(them, self.me.print, hello.nonce, b); self.onCode?(code)
                func answer(_ yes: Bool) {
                    c.send(content: Data([yes ? 1 : 0]), completion: .contentProcessed { _ in if !yes { c.cancel() } })
                    guard yes else { return }
                    Self.readFrame(c, Header.self) { h in
                        guard let h, (1...self.maxFiles).contains(h.files.count), h.files.allSatisfy({ (0...Self.maxSize).contains($0.size) }), h.files.reduce(0, { $0 + $1.size }) <= Self.maxSize, h.power.isFinite, h.angle.isFinite else { return c.cancel() }
                        Friends.add(them, name) // only now: their side has confirmed the code too
                        self.catchFile(h, name, them, c)
                    }
                }
                if Prefs.paused, !self.headless { return answer(false) }
                if self.headless || Friends.knows(them) { return answer(true) }
                if self.asking { return answer(false) }
                self.asking = true
                self.ask("\(name) wants to throw files at you", "Code: \(code)\n\nCheck \(name) sees the same code. If you allow it, they can hit you any time without asking.", "Bring it on", "Duck") { self.asking = false; answer($0) }
            }
        }
    }

    private func catchFile(_ head: Header, _ name: String, _ from: String, _ c: NWConnection) {
        let fm = FileManager.default, dir = fm.temporaryDirectory.appendingPathComponent("splat-" + UUID().uuidString)
        guard (try? fm.createDirectory(at: dir, withIntermediateDirectories: true)) != nil else { return c.cancel() }
        var at = -1, left: Int64 = 0, h: FileHandle?
        func part(_ i: Int) -> URL { dir.appendingPathComponent(String(i)) }
        func finish(_ ok: Bool) { try? h?.close(); try? fm.removeItem(at: dir); c.send(content: Data([ok ? 1 : 0]), completion: .contentProcessed { _ in if !ok { c.cancel() } }) }
        func next() -> Bool { try? h?.close(); at += 1; guard at < head.files.count else { return true }
            left = head.files[at].size; h = fm.createFile(atPath: part(at).path, contents: nil) ? try? FileHandle(forWritingTo: part(at)) : nil; return h != nil }
        func more() {
            while left == 0, at < head.files.count { if !next() { return finish(false) } }
            if at >= head.files.count {
                do {
                    // Several files get a folder of their own, so they arrive together.
                    var home = inbox
                    if head.files.count > 1 { home = Self.free("\(Self.safeName(name))'s files", in: inbox); try fm.createDirectory(at: home, withIntermediateDirectories: false) }
                    let got = try head.files.indices.map { try Self.place(part($0), named: head.files[$0].name, in: home) }
                    finish(true); onHit?(Throw(head: head, name: name, from: from, files: got))
                } catch { NSLog("Splat could not save: \(error)"); finish(false) }
                return
            }
            c.receive(minimumIncompleteLength: 1, maximumLength: Int(min(left, 262_144))) { d, _, _, _ in
                guard let d, !d.isEmpty else { return finish(false) }
                do { try h!.write(contentsOf: d) } catch { return finish(false) }
                left -= Int64(d.count); more()
            }
        }
        more()
    }

    /// A name nothing else is using.
    static func free(_ raw: String, in dir: URL) -> URL {
        let name = raw as NSString, ext = name.pathExtension, base = name.deletingPathExtension; var u = dir.appendingPathComponent(raw), i = 2
        while FileManager.default.fileExists(atPath: u.path) { u = dir.appendingPathComponent(ext.isEmpty ? "\(base) \(i)" : "\(base) \(i).\(ext)"); i += 1 }
        return u
    }
    static func safeName(_ raw: String) -> String {
        let n = raw.replacingOccurrences(of: ":", with: "-").split(separator: "/").last.map(String.init) ?? ""
        let clean = String(n.filter { !$0.isNewline }.drop { $0 == "." }.suffix(200)); return clean.isEmpty ? "surprise" : clean
    }
    /// Never overwrites, and marks the file as coming from someone else so macOS checks it on opening.
    static func place(_ tmp: URL, named raw: String, in dir: URL) throws -> URL {
        var dest = free(safeName(raw), in: dir)
        try FileManager.default.moveItem(at: tmp, to: dest)
        var v = URLResourceValues(); v.quarantineProperties = [kLSQuarantineAgentNameKey as String: "Splat", kLSQuarantineTypeKey as String: kLSQuarantineTypeOtherDownload as String]
        try? dest.setResourceValues(v); return dest
    }
}
