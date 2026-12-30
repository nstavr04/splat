import AppKit

enum Target {
    case friend(Peer)
    case airDrop          // friend doesn't have Splat: normal AirDrop, no mess
    case me               // practice
    /// AirDrop has no seat: it always goes over the top.
    var seat: String? { switch self { case .friend(let p): return p.id; case .airDrop: return nil; case .me: return "me" } }
    var side: Side { seat.map(Seats.side) ?? .ahead }
    var name: String { switch self { case .friend(let p): return p.name; case .airDrop: return "AirDrop"; case .me: return "Yourself" } }
    var disc: NSImage {
        switch self {
        case .airDrop: return Art.disc(0x4AA8FF, 0x1B57D0)
        case .me: return Art.disc(0xB9A7D6, 0x6C5590)
        case .friend(let p):
            let c: [(UInt32, UInt32)] = [(0xFF7A59, 0xC22A4F), (0x7C6BFF, 0x3E2BB8), (0x36CFA0, 0x0E7F78), (0xFF7FBF, 0xB92C86)]
            let k = c[p.id.utf8.reduce(0) { $0 + Int($1) } % c.count]; return Art.disc(k.0, k.1)
        }
    }
}

final class KeyPanel: NSPanel { override var canBecomeKey: Bool { true } }

/// Owns the slingshot window: a small tray that floats over Finder while you feed it, the whole screen while you aim.
final class Sling {
    static let shared = Sling()
    static let tray = CGSize(width: 540, height: 440)
    private(set) var panel: KeyPanel?
    private(set) var view: SlingView?
    private var screen: NSScreen!, home = CGRect.zero
    /// Files from a throw that went wrong, so the next open still has them.
    private var kept: (files: [URL], at: Date)?
    var isBusy: Bool { view.map { $0.phase != .idle } ?? false }

    /// `aim` skips the tray: the files are already chosen, so go straight to pulling.
    func present(_ files: [URL], sticky: Bool, practice: Bool = false, aim: Bool = false) {
        if isBusy { return }
        if practice { hide() }
        if let v = view { v.sticky = v.sticky || sticky; v.add(files); if aim, !v.files.isEmpty { v.expand() }; panel?.makeKeyAndOrderFront(nil); return }
        let m = NSEvent.mouseLocation
        guard let s = NSScreen.screens.first(where: { $0.frame.contains(m) }) ?? NSScreen.main else { return }
        screen = s; home = trayFrame(remembered: sticky)
        let p = KeyPanel(contentRect: home, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        p.isOpaque = false; p.backgroundColor = .clear; p.hasShadow = true; p.level = .floating
        p.isReleasedWhenClosed = false; p.hidesOnDeactivate = false; p.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        let v = SlingView(frame: CGRect(origin: .zero, size: home.size)); v.sticky = sticky; v.practice = practice; v.autoresizingMask = [.width, .height]
        p.contentView = v; panel = p; view = v
        var load = files; if load.isEmpty, sticky, let k = kept, Date().timeIntervalSince(k.at) < 180 { load = k.files }
        kept = nil; v.start(); v.add(load, quiet: files.isEmpty)
        if aim, !v.files.isEmpty { v.expand(centred: true) }
        p.orderFrontRegardless(); if sticky { p.makeKey() }; p.makeFirstResponder(v)
    }
    private func trayFrame(remembered: Bool) -> CGRect {
        let vis = screen.visibleFrame, z = Self.tray
        if remembered, let o = Prefs.d.array(forKey: "trayAt") as? [Double], o.count == 2 { let f = CGRect(origin: CGPoint(x: o[0], y: o[1]), size: z); if vis.contains(f) { return f } }
        return CGRect(x: vis.midX - z.width / 2, y: vis.minY + 24, width: z.width, height: z.height)
    }
    func toggle() { if isBusy { return }; if panel != nil { hide() } else { present([], sticky: true) } }

    /// Grows to the whole screen. Returns how far the view's origin moved.
    fileprivate func grow() -> CGPoint {
        guard let panel else { return .zero }
        home = panel.frame; let vis = screen.visibleFrame, full = CGRect(x: vis.minX, y: vis.minY, width: vis.width, height: screen.frame.maxY - vis.minY)
        panel.hasShadow = false; panel.level = .popUpMenu; panel.setFrame(full, display: false); panel.makeKeyAndOrderFront(nil)
        return CGPoint(x: home.minX - full.minX, y: home.minY - full.minY)
    }
    fileprivate func shrink() {
        guard let panel else { return }
        panel.ignoresMouseEvents = false; panel.setFrame(home, display: false); panel.level = .floating; panel.hasShadow = true; panel.invalidateShadow(); panel.makeKeyAndOrderFront(nil)
    }
    fileprivate func keep(_ f: [URL]) { kept = (f, Date()) }
    /// The drag ended somewhere else.
    func dragEnded() { if let v = view, v.phase == .idle, v.files.isEmpty, !v.sticky { hide() } }
    func hide() {
        if let v = view, let p = panel, v.sticky, Seats.testing == nil { let f = v.full ? home : p.frame; Prefs.d.set([Double(f.minX), Double(f.minY)], forKey: "trayAt") }
        view?.stop(); panel?.orderOut(nil); panel = nil; view = nil
    }
}

final class SlingView: NSView {
    enum Phase { case idle, pulling, flying, flopping, result }
    var phase = Phase.idle, files: [URL] = [], ammo = Ammo.current
    var sticky = false, practice = false, full = false
    var targets: [Target] = [], fixedTargets = false, pull = CGPoint.zero, message = ""
    /// The foot of the slingshot, and where it's gliding to.
    var base = CGPoint(x: 322, y: 20), goal = CGPoint(x: 322, y: 20)
    private var pile = Pile([]), icons: [URL: NSImage] = [:], added: [URL: Double] = [:], bytes: Int64 = 0
    private var beat = 0, hovering = false, moving: Int?, movePoint = CGPoint.zero
    private var t0 = CACurrentMediaTime(), born = CACurrentMediaTime(), gulped = -9.0, let_go = -9.0, noted = -9.0, grew = 0.0
    private var from = CGPoint.zero, to = CGPoint.zero, sway: CGFloat = 0, lastTick = 0, straining: Double?, snapped = false, timer: Timer?
    /// Power 1 is a full pull. You can go well past it, for as long as the rubber holds.
    static let fullPull: CGFloat = 270, limit: CGFloat = 1.6, minPower: CGFloat = 0.3, patience = 1.8

    override init(frame: CGRect) { super.init(frame: frame); registerForDraggedTypes([.fileURL]) }
    required init?(coder: NSCoder) { fatalError() }
    override var acceptsFirstResponder: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    private var now: Double { CACurrentMediaTime() }
    var rest: CGPoint { CGPoint(x: base.x, y: base.y + 262) }
    var pouch: CGPoint { CGPoint(x: rest.x + pull.x, y: rest.y + pull.y) }
    var power: CGFloat { min(Self.limit, hypot(pull.x, pull.y) / Self.fullPull) }

    func start() { let t = Timer(timeInterval: 1 / 60, repeats: true) { [weak self] _ in self?.tick() }; RunLoop.main.add(t, forMode: .common); timer = t }
    func stop() { timer?.invalidate(); timer = nil }

    // MARK: Feeding it
    func add(_ urls: [URL], quiet: Bool = false) {
        let new = urls.filter { !files.contains($0) }; guard !new.isEmpty else { return }
        let ok = new.filter { FileManager.default.isReadableFile(atPath: $0.path) }
        for (i, u) in ok.enumerated() { icons[u] = NSWorkspace.shared.icon(forFile: u.path); added[u] = now + Double(min(i, 5)) * 0.06 }
        files += ok; weigh(); if ok.count < new.count { note("Couldn't read \(ok.isEmpty ? "that" : "some of those")") } else { message = "" }
        if !ok.isEmpty { gulped = now; if !quiet { Sound.gulp() } }
        needsDisplay = true
    }
    private func remove(_ u: URL) { files.removeAll { $0 == u }; weigh(); Sound.tick(); if files.isEmpty, full { collapse() } }
    private func weigh() { pile = Pile(files); bytes = files.reduce(0) { $0 + Int64((try? $1.resourceValues(forKeys: [.fileSizeKey]).fileSize).flatMap { $0 } ?? 0) } }
    private func note(_ s: String) { message = s; noted = now }
    private func pick() {
        let o = NSOpenPanel(); o.canChooseDirectories = true; o.allowsMultipleSelection = true; o.prompt = "Load"
        NSApp.activate(ignoringOtherApps: true); if o.runModal() == .OK { add(o.urls) }; window?.makeKeyAndOrderFront(nil)
    }
    override func draggingEntered(_ s: NSDraggingInfo) -> NSDragOperation { hovering = phase == .idle; return hovering ? .copy : [] }
    override func draggingExited(_ s: NSDraggingInfo?) { hovering = false }
    override func performDragOperation(_ s: NSDraggingInfo) -> Bool {
        hovering = false; let u = s.draggingPasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? []
        guard phase == .idle, !u.isEmpty else { return false }
        sticky = true; add(u); window?.makeKeyAndOrderFront(nil); return true
    }

    // MARK: Tray and full screen
    func expand(centred: Bool = false) {
        guard !full else { return }
        let d = Sling.shared.grow(); full = true; born = now; grew = ProcessInfo.processInfo.systemUptime; refreshTargets()
        base = CGPoint(x: base.x + d.x, y: base.y + d.y); let w = bounds.width
        goal = CGPoint(x: centred ? w / 2 : max(w * 0.3, min(w * 0.7, base.x)), y: max(170, min(bounds.height * 0.3, base.y))) // room to pull
        if centred { base = goal }
    }
    private func collapse() {
        full = false; phase = .idle; pull = .zero; Sling.shared.shrink(); base = CGPoint(x: 322, y: 20); goal = base; needsDisplay = true
    }
    private func refreshTargets() {
        if fixedTargets || !full { return }
        let friends = Net.shared.peers.map { Target.friend($0) }
        targets = practice ? [.me] : friends + [.airDrop] + (friends.isEmpty ? [.me] : [])
    }

    // MARK: Where things are
    private let closeSpot = CGPoint(x: 28, y: 411), gearSpot = CGPoint(x: 60, y: 411)
    func ammoSpot(_ i: Int) -> CGRect { full ? CGRect(x: bounds.maxX - 296 + CGFloat(i) * 66, y: 32, width: 66, height: 72) : CGRect(x: bounds.maxX - 84, y: 306 - CGFloat(i) * 68, width: 68, height: 68) }
    private var ammoBox: CGRect { let n = Ammo.allCases.count; return ammoSpot(0).union(ammoSpot(n - 1)).insetBy(dx: full ? -8 : 0, dy: full ? -2 : -6) }
    private var shown: Int { files.count > 5 ? 4 : files.count }
    private func row(_ i: Int) -> CGRect { let top: CGFloat = full ? 40 + CGFloat(files.count > 5 ? 5 : files.count) * 46 : 382; return CGRect(x: full ? 24 : 16, y: top - CGFloat(i + 1) * 46, width: 200, height: 40) }

    // MARK: Choosing, placing, pulling
    private func choose(_ i: Int) { guard Ammo.allCases.indices.contains(i) else { return }; ammo = Ammo.allCases[i]; if Seats.testing == nil { Ammo.current = ammo }; gulped = now; Sound.tick() }
    override func keyDown(with e: NSEvent) {
        guard phase == .idle || phase == .pulling else { return }
        if e.keyCode == 53 { if phase == .pulling { phase = .idle; pull = .zero } else if full, !practice { collapse() } else { Sling.shared.hide() } }
        else if phase == .idle, let n = e.characters.flatMap(Int.init) { choose(n - 1) }
    }
    private func near(_ a: CGPoint, _ b: CGPoint, _ r: CGFloat) -> Bool { hypot(a.x - b.x, a.y - b.y) < r }
    override func mouseDown(with e: NSEvent) {
        let p = convert(e.locationInWindow, from: nil); guard phase == .idle else { return }
        if !full, near(p, closeSpot, 15) { return Sling.shared.hide() }
        if !full, near(p, gearSpot, 15) { return Settings.shared.open() }
        if let i = Ammo.allCases.indices.first(where: { ammoSpot($0).contains(p) }) { return choose(i) }
        if let i = (0..<shown).first(where: { row($0).contains(p) }) { if p.x > row(i).maxX - 32 { remove(files[i]) }; return }
        if !full, row(files.count > 5 ? 5 : files.count).contains(p) { return pick() }
        if near(p, pouch, 85) { phase = .pulling; lastTick = 0; straining = nil; return }
        if full {
            if let i = targets.indices.first(where: { targets[$0].seat != nil && near(position($0), p, 65) }) { moving = i; movePoint = p } else if practice { Sling.shared.hide() } else { collapse() }
        } else { window?.performDrag(with: e) }
    }
    override func mouseDragged(with e: NSEvent) {
        if e.timestamp < grew { return } // still measured from the small window
        let p = convert(e.locationInWindow, from: nil)
        if moving != nil { movePoint = p; return }
        guard phase == .pulling else { return }
        var d = CGPoint(x: p.x - rest.x, y: min(0, p.y - rest.y)); let l = hypot(d.x, d.y), most = files.isEmpty ? 46 : Self.fullPull * Self.limit
        if !full, l > 8, !files.isEmpty { pull = d; expand(); return }
        if l > most { d.x *= most / l; d.y *= most / l }
        pull = d; let step = Int(power * 10); if step != lastTick { if step > lastTick { Sound.stretch(step) }; lastTick = step }
    }
    override func mouseUp(with e: NSEvent) {
        if let i = moving, let seat = targets[i].seat {
            Seats.set(seat, movePoint.x < bounds.width / 3 ? .left : movePoint.x > bounds.width * 2 / 3 ? .right : .ahead); moving = nil; Sound.tick(); return
        }
        if phase == .pulling { release() }
    }

    func position(_ i: Int) -> CGPoint {
        if moving == i { return movePoint }
        let side = targets[i].side, group = targets.indices.filter { targets[$0].side == side }, n = CGFloat(group.count), k = CGFloat(group.firstIndex(of: i) ?? 0)
        let bob = sin((now - born) * 1.6 + Double(i)) * 6
        if side == .ahead { let gap = min(210, bounds.width * 0.6 / max(1, n)); return CGPoint(x: bounds.midX + (k - (n - 1) / 2) * gap, y: bounds.height * 0.80 + bob) }
        return CGPoint(x: side == .left ? 100 : bounds.width - 100, y: bounds.height * 0.60 + ((n - 1) / 2 - k) * min(170, bounds.height * 0.5 / max(1, n)) + bob)
    }
    var aimed: Int? {
        guard phase == .pulling, power >= Self.minPower, !files.isEmpty else { return nil }
        let a = atan2(-pull.x, -pull.y); return targets.indices.min { abs(angle(to: $0) - a) < abs(angle(to: $1) - a) }
    }
    private func angle(to i: Int) -> CGFloat { let p = position(i); return atan2(p.x - rest.x, p.y - rest.y) }

    private func release() {
        let_go = now; sway = max(-1, min(1, pull.x / 300)) * 6 + (pull.x < 0 ? -9 : 9) * min(1, power)
        guard !files.isEmpty else { Sound.boing(); phase = .idle; pull = .zero; note("Drop a file in first"); return }
        if power < 0.15 { phase = .idle; pull = .zero; return }
        Sound.boing(); from = pouch; t0 = now
        guard let i = aimed else { return flop() }
        let target = targets[i], strength = min(1.3, power), lean = max(-1, min(1, -pull.x / Self.fullPull)), hit = position(i), ammo = ammo, files = files
        phase = .flying; pull = .zero
        switch target.side { // past the friend and right off the edge of the screen
        case .left: to = CGPoint(x: -140, y: hit.y)
        case .right: to = CGPoint(x: bounds.width + 140, y: hit.y)
        case .ahead: to = CGPoint(x: hit.x, y: bounds.height + 140)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.55) { [weak self] in
            switch target {
            case .me: Sling.shared.hide(); MessOverlay.shared.hit(ammo, power: strength, angle: lean, entry: target.side.opposite, files: files, from: "")
            case .airDrop:
                Sling.shared.hide(); NSApp.activate(ignoringOtherApps: true)
                if let s = NSSharingService(named: .sendViaAirDrop), s.canPerform(withItems: files) { s.perform(withItems: files) }
                else { App.alert("AirDrop isn't available", "Turn on Wi-Fi and Bluetooth, then try again.") }
            case .friend(let peer):
                self?.show(files.contains(where: Parcel.isFolder) ? "Packing…" : "Incoming for \(peer.name)…")
                Parcel.prepare(files) { ready in
                    guard let ready else { self?.fail("Couldn't pack that folder"); return }
                    self?.show("Incoming for \(peer.name)…")
                    Net.shared.send(ready, ammo, to: peer, power: strength, angle: lean, status: { self?.show($0) }) { r in
                        switch r {
                        case .hit: Sound.splat(ammo); self?.show("Direct hit!"); DispatchQueue.main.asyncAfter(deadline: .now() + 1.4) { if let v = self, Sling.shared.view === v { Sling.shared.hide() } }
                        case .ducked: self?.fail("\(peer.name) ducked")
                        case .failed(let why): self?.fail(why)
                        }
                    }
                }
            }
        }
    }
    private func flop() { to = CGPoint(x: rest.x - pull.x * 0.4, y: rest.y + 190); phase = .flopping; pull = .zero }
    private func snap() { snapped = true; Sound.snap(); let_go = now; sway = 16; from = pouch; t0 = now; flop() }
    /// Only words stay up while it travels, so you can keep working.
    private func show(_ s: String) { message = s; phase = .result; pull = .zero; window?.ignoresMouseEvents = true; needsDisplay = true }
    /// It didn't arrive: say why, then go back to the tray with the files still in it.
    private func fail(_ why: String) {
        show(why); Sound.fail()
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.6) { [weak self] in if let s = self, Sling.shared.view === s { s.collapse(); s.message = "" } }
    }
    private func tick() {
        base.x += (goal.x - base.x) * 0.16; base.y += (goal.y - base.y) * 0.16
        if phase == .idle, moving == nil { refreshTargets() }
        if phase == .pulling, power >= 1.5 { if let s = straining { if now - s > Self.patience { snap() } } else { straining = now } } else { straining = nil }
        if phase == .flopping, now - t0 > 0.75 {
            let a = ammo, why = snapped ? "It snapped!" : "Pull harder!", p: CGFloat = snapped ? 0.8 : 0.1; if !practice { Sling.shared.keep(files) }; Sling.shared.hide()
            MessOverlay.shared.hit(a, power: p, angle: 0, entry: .ahead, files: [], from: "", says: why)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.9) { Sound.fail() }; return
        }
        beat += 1; let calm = !full && phase == .idle && !hovering && now - max(gulped, let_go, noted) > 1.6
        if !calm || beat % 4 == 0 { needsDisplay = true } // resting in the tray it only breathes, so draw less
    }

    // MARK: Drawing
    /// Leans into the pull, then waggles after you let go.
    private var lean: CGFloat { let t = now - let_go; return phase == .pulling ? -8 * max(-1, min(1, pull.x / 300)) : t < 1.5 ? sway * CGFloat(exp(-t * 3.6) * cos(t * 30)) : 0 }
    private func turned(_ p: CGPoint) -> CGPoint { let a = lean * .pi / 180, x = p.x - base.x, y = p.y - base.y; return CGPoint(x: base.x + x * cos(a) - y * sin(a), y: base.y + x * sin(a) + y * cos(a)) }

    private func drawBall(_ p: CGPoint, _ s: CGFloat, pulled: CGPoint = .zero, squash: CGFloat = 0) {
        NSGraphicsContext.saveGraphicsState(); defer { NSGraphicsContext.restoreGraphicsState() }
        let l = hypot(pulled.x, pulled.y), a = l < 1 ? 0 : atan2(pulled.y, pulled.x), k = min(1, l / 400), t = NSAffineTransform()
        t.translateX(by: p.x, yBy: p.y); t.rotate(byRadians: a); t.scaleX(by: 1 + 0.22 * k, yBy: 1 - 0.13 * k); t.rotate(byRadians: -a); t.scaleX(by: 1 + squash, yBy: 1 - squash); t.concat()
        pile.draw(inside: ammo, CGRect(x: -s / 2, y: -s / 2, width: s, height: s))
    }
    override func draw(_ r: CGRect) {
        let hush = phase == .result
        if !full { Art.plum.withAlphaComponent(0.95).setFill(); NSBezierPath(roundedRect: bounds, xRadius: 34, yRadius: 34).fill() } else if !hush { Art.plum.withAlphaComponent(0.50).setFill(); bounds.fill() }
        if hush { Art.label(message, at: CGPoint(x: bounds.midX, y: bounds.height * 0.62), size: 34, weight: .heavy); return }

        let held = phase == .idle || phase == .pulling, tense = max(0, power - 0.85), t = CACurrentMediaTime(), g = t - gulped
        let strain = straining.map { CGFloat(t - $0) / CGFloat(Self.patience) } ?? 0, j = tense * 5 + strain * 7
        let shaken = CGPoint(x: pouch.x + .random(in: -1...1) * j, y: pouch.y + .random(in: -1...1) * j)
        let size = 136 * (1 + min(0.27, CGFloat(max(0, files.count - 1)) * 0.06)), breathe = CGFloat(sin(t * 2.4)) * 0.012
        let squash = (g < 0.7 ? 0.24 * CGFloat(exp(-g * 6) * cos(g * 24)) : 0) + (phase == .idle ? breathe : 0) + (hovering ? -0.08 : 0)
        let tipL = turned(CGPoint(x: base.x - 64, y: base.y + 256)), tipR = turned(CGPoint(x: base.x + 64, y: base.y + 256))
        let wag = t - let_go < 1.2 ? CGFloat(sin((t - let_go) * 38) * exp(-(t - let_go) * 4)) * 60 : 0
        let seat = held ? shaken : CGPoint(x: base.x + wag * 0.4, y: base.y + 226 + wag), w = 13 - 7 * min(1, power / Self.limit)
        if !snapped { Art.band(tipR, seat, w) } else { Art.band(tipR, CGPoint(x: tipR.x + 26 + wag * 0.3, y: tipR.y - 90), 11) }
        NSGraphicsContext.saveGraphicsState(); let q = NSAffineTransform(); q.translateX(by: base.x, yBy: base.y); q.rotate(byDegrees: lean); q.concat()
        Art.fork.draw(at: CGPoint(x: -170, y: 0), from: .zero, operation: .sourceOver, fraction: 1); NSGraphicsContext.restoreGraphicsState()
        if held {
            drawBall(seat, size, pulled: pull, squash: squash)
            if files.count > 1 { let c = CGPoint(x: seat.x + size * 0.42, y: seat.y - size * 0.36); Art.coral.setFill(); NSBezierPath(ovalIn: CGRect(x: c.x - 17, y: c.y - 17, width: 34, height: 34)).fill(); Art.words("\(files.count)", at: c, size: files.count > 99 ? 13 : 17, weight: .heavy) }
        }
        if snapped { Art.band(tipL, CGPoint(x: tipL.x - 26 + wag * 0.3, y: tipL.y - 90), 11) }
        else if !held || phase == .pulling { Art.band(tipL, held ? CGPoint(x: seat.x - size * 0.27, y: seat.y - size * 0.17) : seat, w) }

        if full { drawFull(strain, size) } else { drawTray() }
        if phase == .idle { drawAmmo(); drawFiles() }
        if !held {
            let fly = phase == .flying, k = min(1, CGFloat((t - t0) / (fly ? 0.55 : 0.75)))
            drawBall(fly ? arc(from, to, k) : CGPoint(x: from.x + (to.x - from.x) * k, y: from.y + (to.y - from.y) * k + sin(k * .pi) * 120), size * (fly ? 1 - 0.25 * k : 1 + 0.6 * k), pulled: fly ? CGPoint(x: (to.x - from.x) * (1 - k), y: (to.y - from.y) * (1 - k)) : .zero)
        }
    }
    private func drawTray() {
        for p in [closeSpot, gearSpot] { NSColor.white.withAlphaComponent(0.12).setFill(); NSBezierPath(ovalIn: CGRect(x: p.x - 13, y: p.y - 13, width: 26, height: 26)).fill() }
        Art.cross(closeSpot, 4.5, Art.cream.withAlphaComponent(0.8))
        if let i = NSImage(systemSymbolName: "gearshape.fill", accessibilityDescription: "Settings")?.withSymbolConfiguration(.init(pointSize: 13, weight: .bold).applying(.init(paletteColors: [Art.cream.withAlphaComponent(0.8)]))) { i.draw(in: CGRect(x: gearSpot.x - i.size.width / 2, y: gearSpot.y - i.size.height / 2, width: i.size.width, height: i.size.height)) }
        let say = hovering ? "Drop it in" : !message.isEmpty && now - noted < 2.5 ? message : files.isEmpty ? "What are we throwing?" : "Pull it back!"
        Art.words(say, at: CGPoint(x: base.x, y: 413), size: 19, weight: .heavy)
    }
    private func drawFull(_ strain: CGFloat, _ size: CGFloat) {
        guard phase == .idle || phase == .pulling || phase == .flying else { return }
        drawTargets(); let above = CGPoint(x: rest.x, y: rest.y + 142)
        if phase == .idle {
            Art.label("Pull back, aim, let go", at: above, size: 20)
            if let t = targets.first(where: { $0.seat != nil && Seats.saved($0.seat!) == nil }) { Art.label("Drag \(t.name) to the side they're sitting on", at: CGPoint(x: above.x, y: above.y + 44), size: 14, weight: .semibold) }
        } else if phase == .pulling {
            if let i = aimed { let p = position(i)
                for k in 1...7 { let t = CGFloat(k) / 10, q = arc(rest, p, t), d = 13 - 8 * t; Art.cream.withAlphaComponent(0.9).setFill(); NSBezierPath(ovalIn: CGRect(x: q.x - d / 2, y: q.y - d / 2, width: d, height: d)).fill() } }
            let s = power < Self.minPower ? "Further…" : power >= 1.5 ? "IT'S GOING TO SNAP!!" : power > 1.25 ? "Easy now…" : power >= 1 ? "MEGA SPLAT" : ""
            if !s.isEmpty { let q = strain * 8 + max(0, power - 1) * 2; Art.label(s, at: CGPoint(x: above.x + .random(in: -1...1) * q, y: above.y + .random(in: -1...1) * q), size: power < 1 ? 20 : 26 + strain * 14, weight: .heavy) }
        }
    }
    private func arc(_ a: CGPoint, _ b: CGPoint, _ t: CGFloat) -> CGPoint { CGPoint(x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t + sin(t * .pi) * 60) }
    private func drawAmmo() {
        (full ? Art.plum.withAlphaComponent(0.88) : NSColor.white.withAlphaComponent(0.07)).setFill(); NSBezierPath(roundedRect: ammoBox, xRadius: 26, yRadius: 26).fill()
        for (i, a) in Ammo.allCases.enumerated() {
            let b = ammoSpot(i), on = a == ammo, s: CGFloat = on ? 58 : 44
            if on { NSColor.white.withAlphaComponent(0.13).setFill(); NSBezierPath(roundedRect: b.insetBy(dx: 2, dy: 2), xRadius: 22, yRadius: 22).fill() }
            a.toy.draw(in: CGRect(x: b.midX - s / 2, y: b.midY - s / 2, width: s, height: s), from: .zero, operation: .sourceOver, fraction: on ? 1 : 0.7)
        }
    }
    private func line(_ s: String, _ r: CGRect, _ size: CGFloat, _ alpha: CGFloat) {
        let p = NSMutableParagraphStyle(); p.lineBreakMode = .byTruncatingMiddle
        (s as NSString).draw(in: r, withAttributes: [.font: Art.font(size, .semibold), .foregroundColor: Art.cream.withAlphaComponent(alpha), .paragraphStyle: p])
    }
    private func drawFiles() {
        func box(_ r: CGRect) { (full ? Art.plum.withAlphaComponent(0.88) : NSColor.white.withAlphaComponent(0.09)).setFill(); NSBezierPath(roundedRect: r, xRadius: 14, yRadius: 14).fill() }
        for i in 0..<shown {
            let u = files[i], k = max(0, min(1, (now - (added[u] ?? 0)) / 0.28)), r = row(i).offsetBy(dx: -40 * CGFloat(pow(1 - k, 3)), dy: 0); if k == 0 { continue }
            box(r); icons[u]?.draw(in: CGRect(x: r.minX + 7, y: r.minY + 6, width: 28, height: 28)); line(u.lastPathComponent, CGRect(x: r.minX + 42, y: r.minY + 11, width: r.width - 76, height: 18), 13, 0.95)
            Art.cross(CGPoint(x: r.maxX - 18, y: r.midY), 3.5, Art.cream.withAlphaComponent(0.5))
        }
        if files.count > 5 { let r = row(4); box(r); line("+ \(files.count - 4) more", CGRect(x: r.minX + 14, y: r.minY + 11, width: 170, height: 18), 13, 0.95) }
        guard !full else { return }
        let r = row(files.count > 5 ? 5 : files.count), d = NSBezierPath(roundedRect: r.insetBy(dx: 1, dy: 1), xRadius: 14, yRadius: 14)
        d.lineWidth = 1.5; d.setLineDash([5, 5], count: 2, phase: 0); Art.cream.withAlphaComponent(hovering ? 0.9 : 0.3).setStroke(); d.stroke()
        line(files.isEmpty ? "Drop files, or click" : "Add more", CGRect(x: r.minX + 14, y: r.minY + 11, width: 176, height: 18), 13, 0.65)
        let names = Net.shared.peers.map(\.name), near = names.isEmpty ? "No friends with Splat nearby" : "Nearby: " + names.joined(separator: ", ")
        line(near, CGRect(x: 18, y: 18, width: 200, height: 16), 11.5, 0.55)
        if !files.isEmpty { line("\(files.count) file\(files.count == 1 ? "" : "s"), \(ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file))", CGRect(x: 18, y: 36, width: 200, height: 16), 11.5, 0.55) }
    }
    private func drawTargets() {
        for i in targets.indices {
            let p = position(i), hot = aimed == i, s: CGFloat = hot ? 134 : 108
            targets[i].disc.draw(in: CGRect(x: p.x - s / 2, y: p.y - s / 2, width: s, height: s))
            var glyph: String?; switch targets[i] { case .airDrop: glyph = "dot.radiowaves.up.forward"; case .me: glyph = "person.fill"; default: break }
            if let glyph, let img = NSImage(systemSymbolName: glyph, accessibilityDescription: nil)?.withSymbolConfiguration(.init(pointSize: s * 0.3, weight: .bold).applying(.init(paletteColors: [.white]))) {
                let z = img.size; img.draw(in: CGRect(x: p.x - z.width / 2, y: p.y - z.height / 2, width: z.width, height: z.height))
            } else {
                let a = NSAttributedString(string: String(targets[i].name.prefix(1)).uppercased(), attributes: [.font: Art.font(s * 0.38, .heavy), .foregroundColor: NSColor.white]), z = a.size(); a.draw(at: CGPoint(x: p.x - z.width / 2, y: p.y - z.height / 2)) }
            Art.label(targets[i].name, at: CGPoint(x: p.x, y: p.y - s / 2 - 14), size: 14)
        }
    }
}
