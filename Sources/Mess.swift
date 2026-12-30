import AppKit

/// One screen-sized picture of the mess, which wiping erases.
final class MessCanvas {
    let size: CGSize, ctx: CGContext
    private let cell: CGFloat = 24
    private var startCells = 0

    init(size: CGSize) {
        self.size = CGSize(width: max(1, size.width.rounded()), height: max(1, size.height.rounded()))
        ctx = CGContext(data: nil, width: Int(self.size.width), height: Int(self.size.height), bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    }
    /// Returns the radius of the splat.
    func splat(_ a: Ammo, at p: CGPoint, power: CGFloat) -> CGFloat { let r = a.paint(ctx, size, at: p, power: power); startCells = dirtyCells(); return r }

    func wipe(from a: CGPoint, to b: CGPoint, radius: CGFloat = 72) {
        ctx.saveGState(); ctx.setBlendMode(.clear); ctx.setLineCap(.round); ctx.setLineWidth(radius * 2)
        ctx.move(to: a); ctx.addLine(to: CGPoint(x: b.x + 0.01, y: b.y)); ctx.strokePath(); ctx.restoreGState()
    }
    // MARK: Melting. Rounded drips grow out of every lower edge, then the whole lot slides down the screen.
    private var drip: [Double] = [], slid = 0, grown: [Int] = []
    private(set) var sunk: [Float] = []
    func melt(_ t: Double) {
        let w = ctx.width, h = ctx.height
        if drip.isEmpty {
            while drip.count < w { // a drip, then a gap
                let n = Int.random(in: 18...50), a = 0.14 + 0.86 * pow(Double.random(in: 0...1), 1.7), gap = Int.random(in: 14...80)
                drip += (0..<n).map { let u = Double($0) / Double(n - 1) * 2 - 1; return a - 0.09 * (1 - (1 - u * u).squareRoot()) - (abs(u) > 0.86 ? a * 0.5 * (abs(u) - 0.86) / 0.14 : 0) }
                drip += [Double](repeating: 0.03, count: gap)
            }
            grown = [Int](repeating: 0, count: w); sunk = [Float](repeating: 0, count: w); slid = 0
        }
        let k = Double(h) / 982, all = Int((8 * t + 17 * pow(t, 2.5)) * k), reach = 330 * (1 - exp(-t * 0.6)) * k, down = all - slid; slid = all
        var more = [Int](repeating: 0, count: w)
        for x in 0..<w { let g = Int(reach * drip[x]); more[x] = g - grown[x]; grown[x] = g; sunk[x] = Float(all) + Float(g) * 0.3 }
        guard let px = ctx.data?.assumingMemoryBound(to: UInt32.self) else { return }
        let row = ctx.bytesPerRow / 4, bands = 8
        more.withUnsafeBufferPointer { more in DispatchQueue.concurrentPerform(iterations: bands) { b in
            let a = w * b / bands, z = w * (b + 1) / bands
            for y in stride(from: h - 1, through: 0, by: -1) { for x in a..<z {
                let s = y - down; var c = s >= 0 ? px[s * row + x] : 0
                if c >> 24 < 200, more[x] > 0, s >= more[x] { let e = px[(s - more[x]) * row + x]; if e >> 24 >= 200 { c = e } } // empty, but goo just above: it runs down
                px[y * row + x] = c
            } }
        } }
    }
    /// Thins the middle, so you can see there's a file in there.
    func thin(at p: CGPoint, _ r: CGFloat) {
        let g = CGGradient(colorsSpace: nil, colors: [0.62, 0.58, 0].map { CGColor(gray: 0, alpha: $0) } as CFArray, locations: [0, 0.62, 1])!
        ctx.saveGState(); ctx.setBlendMode(.destinationOut); ctx.drawRadialGradient(g, startCenter: p, startRadius: 0, endCenter: p, endRadius: r, options: []); ctx.restoreGState()
    }
    func freeze() { drip = []; sunk = [] }

    func isDirty(_ p: CGPoint) -> Bool {
        guard p.x >= 0, p.y >= 0, p.x < size.width, p.y < size.height, let d = ctx.data else { return false }
        return d.load(fromByteOffset: (Int(size.height) - 1 - Int(p.y)) * ctx.bytesPerRow + Int(p.x) * 4 + 3, as: UInt8.self) > 70
    }
    private func dirtyCells() -> Int {
        var n = 0
        for x in stride(from: cell / 2, to: size.width, by: cell) { for y in stride(from: cell / 2, to: size.height, by: cell) where isDirty(CGPoint(x: x, y: y)) { n += 1 } }
        return n
    }
    var remaining: CGFloat { startCells == 0 ? 0 : CGFloat(dirtyCells()) / CGFloat(startCells) }
}

/// The mess on the receiving Mac. It never takes clicks, so nobody is ever locked out.
final class MessOverlay {
    static let shared = MessOverlay()
    private var window: NSWindow?, canvas: MessCanvas?
    private let mess = CALayer()
    private var melting: Date?, hurry = 1.0
    private var timer: Timer?, last: CGPoint?, born = Date(), frames = 0, travelled: CGFloat = 0
    /// The files in the middle of the mess, waiting to be scraped out.
    private(set) var prize: Pile?
    private let prizeLayer = CALayer(); private var spots: [CGPoint] = [], prizeBox = CGRect.zero, leaving = false
    private(set) var isBare = false   // melted away, only the files are left
    var pointer: () -> CGPoint = { NSEvent.mouseLocation }, reveal: ([URL]) -> Void = { NSWorkspace.shared.activateFileViewerSelecting($0) } // checks replace these
    var isShowing: Bool { window != nil }
    var rootLayer: CALayer? { window?.contentView?.layer }

    /// `files` is where the thrown files landed; none means it was your own misfire.
    func hit(_ ammo: Ammo, power raw: CGFloat, angle: CGFloat, entry: Side, files: [URL], from: String, says: String? = nil) {
        let power = raw * Prefs.messSize
        let mouse = pointer()
        guard let screen = NSScreen.screens.first(where: { $0.frame.contains(mouse) }) ?? NSScreen.main else { return }
        if leaving { close() }
        let waiting = prize?.files ?? [] // still in there from the last one
        if window == nil || window?.frame != screen.frame { open(on: screen) }
        guard let window, let canvas else { return }
        let s = canvas.size
        let p = CGPoint(x: s.width * (0.5 + max(-0.15, min(0.15, angle * 0.22))), y: s.height * 0.54)
        window.orderFrontRegardless()

        // Paint before it flies, so the impact is instant.
        timer?.invalidate(); timer = nil; melting = nil; mess.opacity = 1; canvas.freeze(); isBare = false
        let R = canvas.splat(ammo, at: p, power: power)
        let all = waiting + files.filter { !waiting.contains($0) }, pile = all.isEmpty ? nil : Pile(all), side = max(150, min(230, R * 0.62)); prize = pile
        if pile != nil { canvas.thin(at: p, side * 0.95) }
        fly(ammo, pile, from: entry, to: p, in: window) { [weak self] in
            guard let self, let window = self.window else { return }
            Sound.splat(ammo); self.refresh(); if let pile { self.bury(pile, at: p, side: side, in: window) }
            self.burst(ammo, at: p, power: power, in: window); self.shake(power)
            self.banner(says ?? (from.isEmpty ? "You splatted yourself!" : "\(from) splatted you!"), at: CGPoint(x: p.x, y: min(s.height - 100, p.y + R * 0.98)), in: window)
            self.born = Date(); self.last = nil
            let t = Timer(timeInterval: 1 / 60, repeats: true) { [weak self] _ in self?.step() }
            RunLoop.main.add(t, forMode: .common); self.timer = t
        }
    }

    private func open(on screen: NSScreen) {
        close()
        let w = NSPanel(contentRect: screen.frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        w.isOpaque = false; w.backgroundColor = .clear; w.hasShadow = false; w.ignoresMouseEvents = true
        w.isReleasedWhenClosed = false; w.hidesOnDeactivate = false; w.level = .screenSaver
        w.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary]
        let v = NSView(frame: CGRect(origin: .zero, size: screen.frame.size)); v.wantsLayer = true; w.contentView = v
        mess.removeAllAnimations(); mess.contents = nil; mess.opacity = 1; mess.frame = v.bounds; v.layer!.addSublayer(mess)
        window = w; canvas = MessCanvas(size: screen.frame.size)
    }
    private func still(_ f: () -> Void) { CATransaction.begin(); CATransaction.setDisableActions(true); f(); CATransaction.commit() }
    private func refresh() { still { mess.contents = canvas?.ctx.makeImage() } }

    /// Runs `animations` on a temporary layer, then removes it.
    private func animate(_ l: CALayer, _ animations: [CAAnimation], _ seconds: Double, _ timing: CAMediaTimingFunctionName = .linear, then: (() -> Void)? = nil) {
        CATransaction.begin(); CATransaction.setCompletionBlock { l.removeFromSuperlayer(); then?() }
        let g = CAAnimationGroup(); g.animations = animations; g.duration = seconds; g.timingFunction = CAMediaTimingFunction(name: timing)
        g.fillMode = .forwards; g.isRemovedOnCompletion = false; l.add(g, forKey: "go"); CATransaction.commit()
    }

    /// Flies in from the side your friend is on, so there's a beat to see it coming.
    private func fly(_ ammo: Ammo, _ pile: Pile?, from side: Side, to p: CGPoint, in w: NSWindow, done: @escaping () -> Void) {
        let s = w.frame.size, start: CGPoint
        switch side {
        case .left: start = CGPoint(x: -160, y: s.height * 0.62)
        case .right: start = CGPoint(x: s.width + 160, y: s.height * 0.62)
        case .ahead: start = CGPoint(x: p.x, y: s.height + 160)
        }
        Sound.incoming()
        let ball = CALayer(); ball.contents = NSImage(size: CGSize(width: 390, height: 390), flipped: false) { r in if let pile { pile.draw(inside: ammo, r) } else { ammo.toy.draw(in: r) }; return true }; ball.bounds = CGRect(x: 0, y: 0, width: 390, height: 390); ball.position = p
        w.contentView!.layer!.addSublayer(ball)
        let scale = CABasicAnimation(keyPath: "transform.scale"); scale.fromValue = 0.4; scale.toValue = 1.15
        let spin = CABasicAnimation(keyPath: "transform.rotation"); spin.fromValue = side == .left ? 5.4 : -5.4; spin.toValue = 0
        let path = CGMutablePath(); path.move(to: start)
        path.addQuadCurve(to: p, control: CGPoint(x: (start.x + p.x) / 2, y: max(start.y, p.y) + (side == .ahead ? 0 : 170)))
        let arc = CAKeyframeAnimation(keyPath: "position"); arc.path = path; arc.calculationMode = .paced
        animate(ball, [scale, spin, arc], 0.62, .easeIn, then: done)
    }

    private func burst(_ ammo: Ammo, at p: CGPoint, power: CGFloat, in w: NSWindow) {
        let image = Art.crumb(ammo)
        for _ in 0..<Int(22 + 30 * min(1.6, power)) {
            let r = CGFloat.random(in: 7...30), c = CALayer(); c.contents = image; c.bounds = CGRect(x: 0, y: 0, width: r * 2, height: r * 2); c.position = p
            w.contentView!.layer!.addSublayer(c)
            let a = CGFloat.random(in: 0...(2 * .pi)), v = CGFloat.random(in: 300...950) * (0.5 + power), path = CGMutablePath(); path.move(to: p)
            for i in 1...12 { let t = CGFloat(i) / 12 * 1.1; path.addLine(to: CGPoint(x: p.x + cos(a) * v * t, y: p.y + sin(a) * v * t - 1000 * t * t)) }
            let k = CAKeyframeAnimation(keyPath: "position"); k.path = path; animate(c, [k], 1.1)
        }
    }

    /// Puts the files in the middle, under the mess.
    private func bury(_ pile: Pile, at p: CGPoint, side: CGFloat, in w: NSWindow) {
        let z = CGSize(width: 420, height: side * 1.5 + 60); prizeBox = CGRect(x: p.x - side / 2, y: p.y - side / 2, width: side, height: side)
        spots = (0..<49).map { CGPoint(x: prizeBox.minX + side * (CGFloat($0 % 7) + 0.5) / 7, y: prizeBox.minY + side * (CGFloat($0 / 7) + 0.5) / 7) }
        let paint = { [weak self] in guard let self else { return }
            self.still { self.prizeLayer.contents = NSImage(size: z, flipped: false) { _ in pile.draw(at: CGPoint(x: z.width / 2, y: z.height / 2), size: side)
                let name = pile.title.count > 34 ? pile.title.prefix(18) + "…" + pile.title.suffix(12) : pile.title
                Art.label(String(name), at: CGPoint(x: z.width / 2, y: z.height / 2 - side * 0.5 - 20), size: 15); return true } } }
        still { prizeLayer.removeAllAnimations(); prizeLayer.contentsScale = 2; prizeLayer.bounds = CGRect(origin: .zero, size: z); prizeLayer.position = p; prizeLayer.opacity = 1; w.contentView!.layer!.insertSublayer(prizeLayer, below: mess) }
        paint(); pile.changed = { [weak self] in if self?.prize === pile { paint() } }
    }
    /// Scraped out: straight to the files, and the rest of the mess gets out of the way.
    private func collect() {
        guard let pile = prize, let window else { return }
        prize = nil; leaving = true; timer?.invalidate(); timer = nil; Sound.tada()
        let open = Prefs.openOnScrape; if open { reveal(pile.files) }
        let out = CABasicAnimation(keyPath: "position.y"); out.toValue = -window.frame.height; let fade = CABasicAnimation(keyPath: "opacity"); fade.toValue = 0
        let g = CAAnimationGroup(); g.animations = [out, fade]; g.duration = 0.45; g.timingFunction = CAMediaTimingFunction(name: .easeIn); g.fillMode = .forwards; g.isRemovedOnCompletion = false; mess.add(g, forKey: "leave")
        let pop = CAKeyframeAnimation(keyPath: "transform.scale"); pop.values = open ? [1, 1.25, 0.2] : [1, 1.25, 1]; pop.keyTimes = [0, 0.45, 1]
        let drop = CAKeyframeAnimation(keyPath: "position.y"), y = prizeLayer.position.y; drop.values = open ? [y, y + 20, y] : [y, y + 60, -260]; drop.keyTimes = [0, 0.4, 1]
        let gone = CAKeyframeAnimation(keyPath: "opacity"); gone.values = [1, 1, open ? 0 : 1]; gone.keyTimes = [0, 0.6, 1]
        CATransaction.begin(); CATransaction.setCompletionBlock { [weak self] in if self?.leaving == true { self?.close() } }
        let h = CAAnimationGroup(); h.animations = [pop, drop, gone]; h.duration = open ? 0.45 : 0.7; h.fillMode = .forwards; h.isRemovedOnCompletion = false; prizeLayer.add(h, forKey: "out"); CATransaction.commit()
    }

    private func banner(_ s: String, at p: CGPoint, in w: NSWindow) {
        let z = CGSize(width: 1000, height: 120), t = CALayer()
        t.contents = NSImage(size: z, flipped: false) { _ in Art.label(s, at: CGPoint(x: 500, y: 60), size: 46, weight: .heavy); return true }
        t.contentsScale = 2; t.bounds = CGRect(origin: .zero, size: z); t.position = p; t.opacity = 0; w.contentView!.layer!.addSublayer(t)
        let pop = CAKeyframeAnimation(keyPath: "transform.scale"); pop.values = [0.3, 1.15, 1, 1]; pop.keyTimes = [0, 0.08, 0.14, 1]
        let fade = CAKeyframeAnimation(keyPath: "opacity"); fade.values = [1, 1, 0]; fade.keyTimes = [0, 0.85, 1]
        animate(t, [pop, fade], 2.4)
    }
    private func shake(_ power: CGFloat) {
        let k = CAKeyframeAnimation(keyPath: "transform.scale"); k.values = [0.55, 1.10, 0.97, 1.02, 1]; k.keyTimes = [0, 0.3, 0.55, 0.8, 1]; k.duration = 0.34 + 0.1 * Double(power); mess.add(k, forKey: "squash")
    }

    private func step() {
        guard let window, let canvas else { return }
        frames += 1; let now = Date()
        let m = pointer(), p = CGPoint(x: m.x - window.frame.minX, y: m.y - window.frame.minY), age = now.timeIntervalSince(born); var changed = false
        if let l = last, age > 0.8 {
            let d = hypot(p.x - l.x, p.y - l.y)
            if d > 1 { if canvas.isDirty(p) { travelled += d }; canvas.wipe(from: l, to: p); changed = true; if travelled > 190 { travelled = 0; Sound.wipe() }
                if prize != nil { // counts as out once most of it has been rubbed, or touched if nothing covers it
                    spots.removeAll { near($0, l, p) < 72 }
                    if spots.count < 18 || (isBare && prizeBox.contains(p)) { return collect() }
                }
            }
        }
        last = p; if isBare { return }
        if let start = melting {
            let t = now.timeIntervalSince(start) * hurry; canvas.melt(t); changed = true
            if frames % 34 == 0, t < 4.5 { Sound.drip() }
            if t > 5.2 { still { mess.opacity = Float(max(0, 1 - (t - 5.2) / 1.4)) } }
            if t > 6.6 || (frames % 15 == 0 && canvas.remaining < 0.01) { return finish() }
        } else if age > Prefs.meltAfter { melting = now; hurry = 1 }
        else if frames % 20 == 0, canvas.remaining < 0.35 { melting = now; hurry = 2.2 } // mostly wiped: the rest gives up
        if changed { refresh() }
    }
    private func near(_ q: CGPoint, _ a: CGPoint, _ b: CGPoint) -> CGFloat { // distance from a spot to the stroke
        let dx = b.x - a.x, dy = b.y - a.y, k = max(0, min(1, ((q.x - a.x) * dx + (q.y - a.y) * dy) / max(0.001, dx * dx + dy * dy))); return hypot(q.x - a.x - dx * k, q.y - a.y - dy * k)
    }
    /// All melted. If nobody scraped the files out, they stay until the pointer touches them.
    private func finish() {
        guard prize != nil else { return close() }
        melting = nil; isBare = true; still { mess.contents = nil; mess.opacity = 1 }; Sound.tada()
        let hop = CAKeyframeAnimation(keyPath: "transform.translation.y"); hop.values = [0, 30, 0, 14, 0]; hop.duration = 0.6; prizeLayer.add(hop, forKey: "hop")
    }
    private func close() {
        timer?.invalidate(); timer = nil; melting = nil; leaving = false; isBare = false; prize = nil; prizeLayer.removeAllAnimations(); prizeLayer.removeFromSuperlayer(); prizeLayer.contents = nil
        mess.removeAllAnimations(); mess.removeFromSuperlayer(); window?.orderOut(nil); window = nil; canvas = nil
    }
}

