import AppKit
import Carbon.HIToolbox
import Network

/// Command-line checks: draw screens to PNG, run a real transfer without windows, or play a whole throw.
enum Checks {
    static func png(_ v: NSView, _ path: String) {
        let r = v.bitmapImageRepForCachingDisplay(in: v.bounds)!; v.cacheDisplay(in: v.bounds, to: r)
        try! r.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: path))
    }
    static func save(_ i: CGImage, _ path: String) { try! NSBitmapImageRep(cgImage: i).representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: path)) }

    static func run() {
        Sound.muted = true; Seats.testing = [:]; Friends.testing = []
        let net = Net.shared; net.headless = true; net.me = try! Identity.load(from: nil)
        if let dir = arg("--render") {
            let f = arg("--file")!.split(separator: ",").map { URL(fileURLWithPath: String($0)) }
            let e = SlingView(frame: CGRect(origin: .zero, size: Sling.tray)); png(e, "\(dir)/tray-empty.png")
            e.add(f); RunLoop.main.run(until: Date().addingTimeInterval(1.2)); png(e, "\(dir)/tray-files.png")
            let s = SlingView(frame: CGRect(x: 0, y: 0, width: 1512, height: 905)); s.full = true; s.base = CGPoint(x: 756, y: 170); s.add(f); s.fixedTargets = true
            RunLoop.main.run(until: Date().addingTimeInterval(1.2))
            s.targets = [.friend(Peer(id: "x", name: "Maria", endpoint: .hostPort(host: "127.0.0.1", port: 1))), .airDrop]; png(s, "\(dir)/sling-loaded.png")
            Seats.set("x", .left); s.ammo = .tomato; s.phase = .pulling; s.pull = CGPoint(x: 165, y: -90); png(s, "\(dir)/sling-pull.png")
            s.ammo = .slime; s.pull = CGPoint(x: 150, y: -400); png(s, "\(dir)/sling-mega.png")
            for a in Ammo.allCases { let v = NSImage(size: CGSize(width: 390, height: 390), flipped: false) { r in Pile([f[0]]).draw(inside: a, r); return true }; save(v.cgImage(forProposedRect: nil, context: nil, hints: nil)!, "\(dir)/ball-\(a).png") }
            for a in [Ammo.snowball, .tomato] { // the melt, sped up
                let c = MessCanvas(size: CGSize(width: 1512, height: 982)); _ = c.splat(a, at: CGPoint(x: 756, y: 530), power: 1); var t = 0.0, slow = 0.0, n = 0
                for stop in [1.5, 3.0, 4.5] { while t < stop { let b = Date(); c.melt(t); slow += Date().timeIntervalSince(b); n += 1; t += 1 / 60 }; save(c.ctx.makeImage()!, "\(dir)/melt-\(a)-\(stop).png") }
                print("melt \(a): \(Double(Int(slow / Double(n) * 100_000)) / 100) ms a frame, \(Int(c.remaining * 100))% left at 4.5 s")
            }
            save(icon(), "\(dir)/icon.png"); exit(0)
        }
        if let dir = arg("--selftest") { return selftest(dir) }
        net.myName = arg("--name") ?? "Test"; net.onCode = { print("code \($0)"); fflush(stdout) }
        if let dir = arg("--catch") {
            net.inbox = URL(fileURLWithPath: dir); net.onReady = { print("port \($0)"); fflush(stdout) }
            net.onHit = { print("caught \($0.files.map { $0.path.replacingOccurrences(of: dir + "/", with: "") }.joined(separator: " + ")) from \($0.name) as \($0.head.ammo ?? "?") entering \($0.head.entry?.rawValue ?? "?")"); fflush(stdout) }
            net.start(); return
        }
        let files = arg("--throw")!.split(separator: ",").map { URL(fileURLWithPath: String($0)) }
        func go(_ p: Peer) {
            if let s = arg("--side").flatMap(Side.init) { Seats.set(p.id, s) }
            Parcel.prepare(files) { r in guard let r else { print("result: couldn't pack"); exit(3) }; net.send(r, .tomato, to: p, power: 0.9, angle: 0.1) { print("result \($0)"); exit(0) } }
        }
        if let port = arg("--port") { go(Peer(id: arg("--expect") ?? "", name: "Port", endpoint: .hostPort(host: "127.0.0.1", port: NWEndpoint.Port(port)!))) }
        else {
            net.onPeers = { if let p = net.peers.first(where: { $0.name == arg("--to") }) { net.onPeers = nil; print("found \(p.name)"); go(p) } }
            net.start(); DispatchQueue.main.asyncAfter(deadline: .now() + 12) { print("result: nobody found"); exit(2) }
        }
    }

    static func shot(_ l: CALayer, _ path: String) {
        let c = CGContext(data: nil, width: Int(l.bounds.width), height: Int(l.bounds.height), bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        c.setFillColor(CGColor(srgbRed: 0.45, green: 0.5, blue: 0.7, alpha: 1)); c.fill(l.bounds); (l.presentation() ?? l).render(in: c); save(c.makeImage()!, path)
    }
    /// Plays a whole practice throw through the real windows: tray, pull that grows to full screen, mess, melt, files.
    static func selftest(_ dir: String) {
        let files = arg("--file")!.split(separator: ",").map { URL(fileURLWithPath: String($0)) }
        func after(_ s: Double, _ f: @escaping () -> Void) { DispatchQueue.main.asyncAfter(deadline: .now() + s, execute: f) }
        func mouse(_ t: NSEvent.EventType, _ p: CGPoint) -> NSEvent { NSEvent.mouseEvent(with: t, location: p, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime + 0.01, windowNumber: Sling.shared.panel!.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)! }
        func size() -> String { let f = Sling.shared.panel!.frame; return "\(Int(f.width))×\(Int(f.height))" }
        if args.contains("--shortcut") { // records one, presses it, tries a bad one, then puts yours back
            let d = Prefs.d, keys = ["keyCode", "keyMods", "keyName"], mine = keys.map { d.persistentDomain(forName: Bundle.main.bundleIdentifier!)?[$0] }
            func key(_ c: UInt16, _ s: String, _ f: NSEvent.ModifierFlags) -> NSEvent { NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: f, timestamp: 0, windowNumber: 0, context: nil, characters: s, charactersIgnoringModifiers: s, isARepeat: false, keyCode: c)! }
            var fired = 0; HotKey.fire = { fired += 1 }
            print("recorded \(HotKey.record(key(40, "k", [.command, .control, .shift]))) \(HotKey.shown); plain letter refused \(!HotKey.record(key(40, "k", []))), still \(HotKey.shown)")
            var e: EventRef?; CreateEvent(nil, OSType(kEventClassKeyboard), UInt32(kEventHotKeyPressed), 0, 0, &e); SendEventToEventTarget(e, GetApplicationEventTarget())
            after(0.3) {
                print("pressed: fired \(fired)"); HotKey.clear(); print("cleared: \"\(HotKey.shown)\""); HotKey.pause()
                for (k, v) in zip(keys, mine) { if let v { d.set(v, forKey: k) } else { d.removeObject(forKey: k) } }; print("restored \(HotKey.shown)"); exit(0)
            }
            return
        }
        if args.contains("--settings") {
            Settings.shared.open()
            let tabs = Settings.shared.window!.contentViewController as! NSTabViewController
            for i in 0..<3 { after(1 + Double(i)) { tabs.selectedTabViewItemIndex = i; after(0.7) { print("tab \(i): \(Settings.shared.window!.title) \(Settings.shared.window!.frame.size)"); png(Settings.shared.window!.contentView!, dir + "/settings-\(i).png") } } }
            after(4.5) { print("menu: \(NSApp.mainMenu?.items.map(\.title) ?? []) regular \(NSApp.activationPolicy() == .regular)"); Settings.shared.window!.close(); after(0.5) { print("back to icon only \(NSApp.activationPolicy() == .accessory)"); exit(0) } }
            return
        }
        Sling.shared.present([], sticky: true); let v = Sling.shared.view!; print("tray \(size())")
        after(0.4) { v.add(files); v.add([files[0]]); print("fed \(v.files.count)") }
        after(1) {
            func at(_ p: CGPoint) { v.mouseDown(with: mouse(.leftMouseDown, p)); v.mouseUp(with: mouse(.leftMouseUp, p)) }
            let s = v.ammoSpot(2); at(CGPoint(x: s.midX, y: s.midY)); print("picked \(v.ammo)")
            v.mouseDown(with: mouse(.leftMouseDown, v.rest)); v.mouseDragged(with: mouse(.leftMouseDragged, CGPoint(x: v.rest.x + 6, y: v.rest.y - 20))); print("pulling grew it to \(size()), full \(v.full)")
        }
        let snap = args.contains("--snap")
        after(2) { // the sling has glided into place by now
            v.mouseDragged(with: mouse(.leftMouseDragged, CGPoint(x: v.rest.x + (snap ? 60 : 170), y: v.rest.y - (snap ? 600 : 80)))); v.targets = [.me]; v.fixedTargets = true
            print("power \(v.power), aimed at \(v.aimed.map { v.targets[$0].name } ?? "nobody")"); if !snap { v.mouseUp(with: mouse(.leftMouseUp, v.pouch)) }
        }
        let d = snap ? 2.6 : 0.0
        for (n, t) in [("in", 3.0), ("hit", 3.9), ("melt", 14.2)] { after(t + d) { if let l = MessOverlay.shared.rootLayer { shot(l, dir + "/\(n).png") } else { print("no mess at \(n)") } } }
        after(5 + d) {
            print("sling closed \(Sling.shared.panel == nil), mess showing \(MessOverlay.shared.isShowing), files inside \(MessOverlay.shared.prize?.files.count ?? 0)")
            if snap { Sling.shared.present([], sticky: true); print("files kept after the snap: \(Sling.shared.view!.files.count)"); Sling.shared.hide() }
        }
        let o = MessOverlay.shared, scrape = args.contains("--scrape"); var hand = CGPoint(x: NSScreen.main!.frame.midX - 500, y: NSScreen.main!.frame.midY + 40), shown: [URL] = []
        o.pointer = { hand }; o.reveal = { shown = $0 }
        /// One stroke across the middle, `dy` above it.
        func stroke(_ dy: CGFloat) { for i in 0...12 { after(Double(i) / 60) { hand = CGPoint(x: NSScreen.main!.frame.midX - 300 + CGFloat(i) * 50, y: NSScreen.main!.frame.height * 0.54 + dy) } } }
        if scrape {
            after(6) { stroke(100) }; after(6.35) { print("after one stroke: opened \(shown.count)"); if let l = o.rootLayer { shot(l, dir + "/scraped.png") }; stroke(0) }
            after(6.8) { print("after two: opened \(shown.count)") }; after(7.8) { print("all clear \(!o.isShowing)"); exit(0) }; return
        }
        after(20 + d) { print("melted by itself: showing \(o.isShowing), only files left \(o.isBare), opened \(shown.count)"); if snap { exit(0) }; if let l = o.rootLayer { shot(l, dir + "/bare.png") }; stroke(0) }
        after(22.4 + d) { print("touched them: opened \(shown.count), all clear \(!o.isShowing)"); exit(0) }
    }

    static func icon() -> CGImage {
        let c = CGContext(data: nil, width: 1024, height: 1024, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        c.addPath(CGPath(roundedRect: CGRect(x: 100, y: 100, width: 824, height: 824), cornerWidth: 186, cornerHeight: 186, transform: nil)); c.clip()
        let g = CGGradient(colorsSpace: nil, colors: [RGB(0xFF9A3D).ns.cgColor, RGB(0xFF4D6D).ns.cgColor, RGB(0xC22A8A).ns.cgColor] as CFArray, locations: [0, 0.55, 1])!
        c.drawLinearGradient(g, start: CGPoint(x: 300, y: 924), end: CGPoint(x: 724, y: 100), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        Toy.draw(Art.mark(CGPoint(x: 512, y: 545), 300), Vinyl(color: RGB(0xFFFFFF), shade: RGB(0xC9B5EC), gloss: 0.8, puff: 110, melt: 18), in: c, clip: CGRect(x: 0, y: 0, width: 1024, height: 1024), scale: 1, shadow: 34)
        NSGraphicsContext.current = NSGraphicsContext(cgContext: c, flipped: false)
        Art.face(at: CGPoint(x: 512, y: 580), size: 430, look: CGPoint(x: 0.5, y: 0.6), fear: 0.5); return c.makeImage()!
    }
}
