import AppKit

/// Things you can throw. Each has a toy version for the slingshot and its own mess.
enum Ammo: String, CaseIterable {
    case snowball, tomato, egg, slime
    static var current: Ammo {
        get { UserDefaults.standard.string(forKey: "ammo").flatMap(Ammo.init) ?? .snowball }
        set { UserDefaults.standard.set(newValue.rawValue, forKey: "ammo") }
    }
    var title: String { rawValue.capitalized }
    var isWet: Bool { self != .snowball }

    static let snow = Vinyl(color: RGB(0xF7FAFF), shade: RGB(0x9FB4EE), gloss: 0.55, puff: 34)
    static let red = Vinyl(color: RGB(0xFF5A4A), shade: RGB(0xB3143A), puff: 34)
    static let leaf = Vinyl(color: RGB(0x5CCB5F), shade: RGB(0x1E7A4B), puff: 7)
    static let cream = Vinyl(color: RGB(0xFFF1DE), shade: RGB(0xD9A88F), gloss: 0.8, puff: 44)
    static let white = Vinyl(color: RGB(0xFFFFFF), shade: RGB(0xC3C4E6), puff: 24)
    static let yolk = Vinyl(color: RGB(0xFFC02E), shade: RGB(0xF07A12), puff: 60)
    static let green = Vinyl(color: RGB(0x86E84F), shade: RGB(0x1D9A62), puff: 34)

    /// Light and dark of the flying crumbs.
    var crumb: RGB { switch self { case .snowball: return RGB(0xF4F8FF); case .tomato: return RGB(0xFF5A4A); case .egg: return RGB(0xFFC02E); case .slime: return RGB(0x86E84F) } }

    private static var cache: [Ammo: NSImage] = [:]
    var toy: NSImage {
        if let i = Self.cache[self] { return i }
        let i = Toy.picture(CGSize(width: 130, height: 130)) { c, box in
            let p = CGMutablePath()
            func oval(_ x: CGFloat, _ y: CGFloat, _ rx: CGFloat, _ ry: CGFloat) { p.addEllipse(in: CGRect(x: x - rx, y: y - ry, width: 2 * rx, height: 2 * ry)) }
            switch self {
            case .snowball:
                oval(65, 63, 46, 45)
                for k in 0..<7 { let a = CGFloat(k) / 7 * 2 * .pi + 0.4; oval(65 + cos(a) * 31, 63 + sin(a) * 30, 22, 21) }
                var v = Self.snow; v.melt = 7; v.puff = 50; Toy.draw(p, v, in: c, clip: box, scale: 2, shadow: 6)
            case .tomato:
                for x in [44, 65, 86] as [CGFloat] { oval(x, 58, 31, 43) }
                var v = Self.red; v.melt = 5; v.puff = 46; Toy.draw(p, v, in: c, clip: box, scale: 2, shadow: 6)
                let s = CGMutablePath()
                for k in 0..<5 { let a = CGFloat(k) / 5 * 2 * .pi + 0.3
                    s.move(to: CGPoint(x: 65 + cos(a) * 38, y: 97 + sin(a) * 17)); s.addLine(to: CGPoint(x: 65 + cos(a + 0.62) * 13, y: 97 + sin(a + 0.62) * 9)); s.addLine(to: CGPoint(x: 65 + cos(a - 0.62) * 13, y: 97 + sin(a - 0.62) * 9)); s.closeSubpath() }
                s.addEllipse(in: CGRect(x: 51, y: 88, width: 28, height: 18))
                s.addPath(CGPath(roundedRect: CGRect(x: 60, y: 96, width: 10, height: 24), cornerWidth: 5, cornerHeight: 5, transform: nil))
                var l = Self.leaf; l.melt = 2; Toy.draw(s, l, in: c, clip: box, scale: 2, shadow: 3)
            case .egg:
                p.move(to: CGPoint(x: 65, y: 118))
                p.addCurve(to: CGPoint(x: 65, y: 12), control1: CGPoint(x: 108, y: 112), control2: CGPoint(x: 128, y: 12))
                p.addCurve(to: CGPoint(x: 65, y: 118), control1: CGPoint(x: 2, y: 12), control2: CGPoint(x: 22, y: 112))
                Toy.draw(p, Self.cream, in: c, clip: box, scale: 2, shadow: 6)
            case .slime:
                oval(65, 68, 45, 43)
                for (x, y, r) in [(32, 34, 9), (52, 22, 10), (76, 28, 8), (96, 38, 9)] as [(CGFloat, CGFloat, CGFloat)] {
                    p.addRect(CGRect(x: x - r * 0.75, y: y, width: r * 1.5, height: 40)); oval(x, y, r, r) }
                var v = Self.green; v.melt = 5; v.puff = 42; Toy.draw(p, v, in: c, clip: box, scale: 2, shadow: 6)
            }
        }
        Self.cache[self] = i; return i
    }

    // MARK: The mess
    func paint(_ ctx: CGContext, _ size: CGSize, at p: CGPoint, power: CGFloat) -> CGFloat {
        let R = min(size.width, size.height) * (0.21 + 0.19 * power), clip = CGRect(origin: .zero, size: size)
        let scale = min(1, 1300 / size.width)
        func ball(_ q: CGMutablePath, _ x: CGFloat, _ y: CGFloat, _ r: CGFloat) { q.addEllipse(in: CGRect(x: x - r, y: y - r, width: 2 * r, height: 2 * r)) }
        func draw(_ q: CGPath, _ v: Vinyl, _ shadow: CGFloat = 0) { Toy.draw(q, v, in: ctx, clip: clip, scale: scale, shadow: shadow) }

        if self == .snowball {
            let q = CGMutablePath(); ball(q, p.x, p.y, R * 0.92)
            let n = 13, turn = CGFloat.random(in: 0...6)
            for i in 0..<n { let a = turn + CGFloat(i) / CGFloat(n) * 2 * .pi, d = R * .random(in: 0.82...1.12); ball(q, p.x + cos(a) * d * 1.12, p.y + sin(a) * d * 0.95, R * .random(in: 0.20...0.36)) }
            var x: CGFloat = -20
            while x < size.width + 40 { let r = size.height * .random(in: 0.05...0.09) * (0.5 + power); ball(q, x, r * 0.1, r); x += r * 1.15 }
            for _ in 0..<Int(18 + 34 * power) { let a = CGFloat.random(in: 0...(2 * .pi)), d = R * .random(in: 1.35...2.6), r = R * .random(in: 0.03...0.11)
                let cx = p.x + cos(a) * d * 1.3, cy = p.y + sin(a) * d; ball(q, cx, cy, r); ball(q, cx + r * 0.8, cy - r * 0.2, r * 0.75) }
            q.addRect(CGRect(x: -200, y: -300, width: size.width + 400, height: 302))
            var v = Self.snow; v.melt = R * 0.022; v.puff = R * 0.24; draw(q, v, 18)
            // Puffs piled on top, back to front, like a cartoon cloud.
            let piles = (0..<15).map { i -> (CGFloat, CGFloat, CGFloat) in
                let a = CGFloat(i) * 2.4 + turn, d = R * 0.86 * sqrt((CGFloat(i) + 0.5) / 15); return (p.x + cos(a) * d * 1.1, p.y + sin(a) * d * 0.9, R * .random(in: 0.22...0.38)) }
            for (x, y, r) in piles.sorted(by: { $0.1 > $1.1 }) {
                let o = CGMutablePath(); ball(o, x, y, r); ball(o, x + r * 0.7, y - r * 0.25, r * 0.7); ball(o, x - r * 0.7, y - r * 0.2, r * 0.66)
                v.melt = r * 0.08; v.puff = r * 0.75; draw(o, v, 7)
            }
            return R
        }

        // Goo: a fat middle, bulb-ended fingers, long drips underneath, and flung drops.
        let goo = CGMutablePath(); ball(goo, p.x, p.y, R * 0.80)
        let n = Int(11 + 4 * power), turn = CGFloat.random(in: 0...6)
        for i in 0..<n {
            let a = turn + (CGFloat(i) + .random(in: -0.22...0.22)) / CGFloat(n) * 2 * .pi
            let reach = R * (i % 2 == 0 ? .random(in: 1.2...1.6) : .random(in: 0.95...1.15)), thick = R * .random(in: 0.09...0.15)
            let tip = CGPoint(x: p.x + cos(a) * reach * 1.12, y: min(size.height - thick * 1.5, p.y + sin(a) * reach * 0.95))
            let line = CGMutablePath(); line.move(to: p); line.addLine(to: tip)
            goo.addPath(line.copy(strokingWithWidth: thick * 1.5, lineCap: .round, lineJoin: .round, miterLimit: 1)); ball(goo, tip.x, tip.y, thick * 1.18)
            if reach > R * 1.35 { let d = reach + R * .random(in: 0.28...0.5), r = thick * .random(in: 0.5...0.8); ball(goo, p.x + cos(a) * d * 1.12, p.y + sin(a) * d * 0.95, r) }
        }
        for _ in 0..<(self == .slime ? 6 : 3) {
            let x = p.x + R * .random(in: -0.75...0.75), t = R * .random(in: 0.06...0.11), y = max(t, p.y - R * .random(in: 1.15...1.9))
            let line = CGMutablePath(); line.move(to: CGPoint(x: x, y: p.y - R * 0.4)); line.addLine(to: CGPoint(x: x, y: y))
            goo.addPath(line.copy(strokingWithWidth: t * 1.4, lineCap: .round, lineJoin: .round, miterLimit: 1)); ball(goo, x, y, t * 1.15)
        }
        for _ in 0..<Int(14 + 34 * power) { ball(goo, .random(in: 0...size.width), .random(in: 0...size.height), R * .random(in: 0.018...0.065)) }
        var base = self == .tomato ? Self.red : self == .egg ? Self.white : Self.green
        base.melt = R * 0.05; base.puff = R * 0.26; draw(goo, base, 18)

        switch self {
        case .tomato:
            let pulp = CGMutablePath(); for _ in 0..<9 { let a = CGFloat.random(in: 0...6.28), d = R * .random(in: 0.2...0.62); ball(pulp, p.x + cos(a) * d, p.y + sin(a) * d, R * .random(in: 0.10...0.2)) }
            draw(pulp, Vinyl(color: RGB(0xFF8060), shade: RGB(0xD42A40), gloss: 0.7, puff: R * 0.08, melt: R * 0.03))
            let seeds = CGMutablePath()
            for _ in 0..<30 { let a = CGFloat.random(in: 0...6.28), d = R * .random(in: 0.25...1.0), t = CGAffineTransform(translationX: p.x + cos(a) * d, y: p.y + sin(a) * d).rotated(by: a)
                seeds.addEllipse(in: CGRect(x: -R * 0.04, y: -R * 0.024, width: R * 0.08, height: R * 0.048), transform: t) }
            draw(seeds, Vinyl(color: RGB(0xFFE9A8), shade: RGB(0xE0A050), puff: R * 0.025), 2)
        case .egg:
            let y = CGMutablePath(); ball(y, p.x + R * 0.05, p.y + R * 0.05, R * 0.46); var v = Self.yolk; v.puff = R * 0.42; draw(y, v, 10)
            let shell = CGMutablePath()
            for k in 0..<7 { let a = CGFloat(k) * 0.9 + turn, d = R * .random(in: 0.72...1.35), c = CGPoint(x: p.x + cos(a) * d, y: p.y + sin(a) * d), s = R * .random(in: 0.09...0.19)
                for j in 0..<6 { let b = CGFloat(j) / 6 * 6.28 + a, r = s * (j % 2 == 0 ? 1 : 0.62), q = CGPoint(x: c.x + cos(b) * r, y: c.y + sin(b) * r); j == 0 ? shell.move(to: q) : shell.addLine(to: q) }
                shell.closeSubpath() }
            draw(shell, Vinyl(color: RGB(0xFFE0C2), shade: RGB(0xCE8F70), gloss: 0.5, puff: R * 0.05, melt: 1.5), 8)
        default:
            let bub = CGMutablePath(); for _ in 0..<11 { let a = CGFloat.random(in: 0...6.28), d = R * .random(in: 0.35...0.85); ball(bub, p.x + cos(a) * d, p.y + sin(a) * d, R * .random(in: 0.03...0.09)) }
            draw(bub, Vinyl(color: RGB(0xC4FF8A), shade: RGB(0x4FC05A), puff: R * 0.07))
        }
        return R
    }
}

enum Art {
    static let plum = RGB(0x1D0F1A).ns, cream = RGB(0xF6EAD8).ns, coral = RGB(0xFF5A5F).ns

    static func font(_ size: CGFloat, _ weight: NSFont.Weight = .bold) -> NSFont {
        let f = NSFont.systemFont(ofSize: size, weight: weight); return NSFont(descriptor: f.fontDescriptor.withDesign(.rounded) ?? f.fontDescriptor, size: size) ?? f
    }
    /// Cream words on a dark pill.
    static func label(_ s: String, at p: CGPoint, size: CGFloat, weight: NSFont.Weight = .bold) {
        let a = NSAttributedString(string: s, attributes: [.font: font(size, weight), .foregroundColor: cream]), z = a.size()
        let box = CGRect(x: p.x - z.width / 2 - size * 0.8, y: p.y - z.height / 2 - size * 0.32, width: z.width + size * 1.6, height: z.height + size * 0.64)
        plum.withAlphaComponent(0.88).setFill(); NSBezierPath(roundedRect: box, xRadius: box.height / 2, yRadius: box.height / 2).fill()
        a.draw(at: CGPoint(x: p.x - z.width / 2, y: p.y - z.height / 2))
    }
    static func stroke(_ pts: [CGPoint], _ width: CGFloat, _ color: NSColor) {
        let p = NSBezierPath(); p.lineCapStyle = .round; p.lineJoinStyle = .round; p.lineWidth = width
        p.move(to: pts[0]); pts.dropFirst().forEach { p.line(to: $0) }; color.setStroke(); p.stroke()
    }
    /// A rubber band with a shine along it.
    static func band(_ a: CGPoint, _ b: CGPoint, _ w: CGFloat) {
        stroke([a, b], w + 3, RGB(0xB01E4B).ns); stroke([a, b], w, coral)
        stroke([CGPoint(x: a.x, y: a.y + w * 0.24), CGPoint(x: b.x, y: b.y + w * 0.24)], w * 0.22, NSColor.white.withAlphaComponent(0.65))
    }

    static let eye = Toy.picture(CGSize(width: 60, height: 60), scale: 3) { c, box in
        Toy.draw(CGPath(ellipseIn: CGRect(x: 6, y: 6, width: 48, height: 48), transform: nil), Vinyl(color: RGB(0xFFFFFF), shade: RGB(0xB9B4DA), gloss: 0, puff: 24), in: c, clip: box, scale: 3, shadow: 3)
    }
    static func cross(_ p: CGPoint, _ r: CGFloat, _ c: NSColor) {
        stroke([CGPoint(x: p.x - r, y: p.y - r), CGPoint(x: p.x + r, y: p.y + r)], 2, c); stroke([CGPoint(x: p.x - r, y: p.y + r), CGPoint(x: p.x + r, y: p.y - r)], 2, c)
    }
    static func words(_ s: String, at p: CGPoint, size: CGFloat, weight: NSFont.Weight = .bold, alpha: CGFloat = 1) {
        let a = NSAttributedString(string: s, attributes: [.font: font(size, weight), .foregroundColor: cream.withAlphaComponent(alpha)]), z = a.size(); a.draw(at: CGPoint(x: p.x - z.width / 2, y: p.y - z.height / 2))
    }
    /// Two googly eyes and a mouth. `look` is -1...1 each way; `fear` widens the eyes and opens the mouth.
    static func face(at p: CGPoint, size s: CGFloat, look: CGPoint, fear: CGFloat) {
        let e = s * (0.36 + 0.10 * fear)
        for side in [-1, 1] as [CGFloat] {
            let c = CGPoint(x: p.x + side * s * 0.20, y: p.y + s * 0.08)
            eye.draw(in: CGRect(x: c.x - e / 2, y: c.y - e / 2, width: e, height: e))
            let r = e * (0.21 - 0.06 * fear); plum.setFill()
            let q = CGPoint(x: c.x + look.x * e * 0.17, y: c.y + look.y * e * 0.17)
            NSBezierPath(ovalIn: CGRect(x: q.x - r, y: q.y - r, width: 2 * r, height: 2 * r)).fill()
            NSColor.white.setFill(); NSBezierPath(ovalIn: CGRect(x: q.x - r * 0.55, y: q.y + r * 0.1, width: r * 0.6, height: r * 0.6)).fill()
        }
        plum.setFill(); let mw = s * (0.13 + 0.05 * fear), mh = s * (0.05 + 0.17 * fear)
        NSBezierPath(roundedRect: CGRect(x: p.x - mw / 2, y: p.y - s * 0.19 - mh, width: mw, height: mh), xRadius: min(mw, mh) / 2, yRadius: min(mw, mh) / 2).fill()
    }

    static func crumb(_ a: Ammo) -> NSImage {
        Toy.picture(CGSize(width: 48, height: 48)) { c, box in
            let k = a.crumb; Toy.draw(CGPath(ellipseIn: box.insetBy(dx: 4, dy: 4), transform: nil), Vinyl(color: k, shade: RGB(r: k.r * 0.62, g: k.g * 0.6, b: k.b * 0.72), puff: 18), in: c, clip: box, scale: 2)
        }
    }
    static let menuIcon: NSImage = {
        let i = NSImage(size: CGSize(width: 18, height: 18), flipped: false) { _ in
            let c = NSGraphicsContext.current!.cgContext, m = mark(CGPoint(x: 9, y: 9.4), 7.6); c.setFillColor(.black)
            c.addPath(m); c.fillPath(using: .winding); return true }
        i.isTemplate = true; return i
    }()

    static let fork = Toy.picture(CGSize(width: 340, height: 320)) { c, box in
        func tube(_ pts: [CGPoint], _ w: CGFloat) -> CGPath {
            let p = CGMutablePath(); p.move(to: pts[0]); if pts.count == 4 { p.addCurve(to: pts[3], control1: pts[1], control2: pts[2]) } else { p.addLine(to: pts[1]) }
            return p.copy(strokingWithWidth: w, lineCap: .round, lineJoin: .round, miterLimit: 1)
        }
        let y = CGMutablePath(), gold = Vinyl(color: RGB(0xFFC93C), shade: RGB(0xE8741E), puff: 23, melt: 5)
        y.addPath(tube([CGPoint(x: 170, y: 34), CGPoint(x: 170, y: 140)], 48))
        y.addPath(tube([CGPoint(x: 170, y: 130), CGPoint(x: 168, y: 190), CGPoint(x: 102, y: 180), CGPoint(x: 106, y: 272)], 42))
        y.addPath(tube([CGPoint(x: 170, y: 130), CGPoint(x: 172, y: 190), CGPoint(x: 238, y: 180), CGPoint(x: 234, y: 272)], 42))
        Toy.draw(y, gold, in: c, clip: box, scale: 2, shadow: 10)
        let ring = Vinyl(color: RGB(0xFF6B6E), shade: RGB(0xC0244F), puff: 11)
        for (x, yy, w, h) in [(170, 30, 74, 30), (106, 258, 56, 22), (234, 258, 56, 22)] as [(CGFloat, CGFloat, CGFloat, CGFloat)] {
            Toy.draw(CGPath(roundedRect: CGRect(x: x - w / 2, y: yy - h / 2, width: w, height: h), cornerWidth: h / 2, cornerHeight: h / 2, transform: nil), ring, in: c, clip: box, scale: 2, shadow: 3)
        }
    }

    private static var discs: [UInt32: NSImage] = [:]
    static func disc(_ hex: UInt32, _ shade: UInt32) -> NSImage {
        if let d = discs[hex] { return d }
        let d = Toy.picture(CGSize(width: 120, height: 120)) { c, box in
            Toy.draw(CGPath(ellipseIn: CGRect(x: 10, y: 12, width: 100, height: 100), transform: nil), Vinyl(color: RGB(hex), shade: RGB(shade), puff: 26), in: c, clip: box, scale: 2, shadow: 6)
        }
        discs[hex] = d; return d
    }

    /// The Splat mark: used for the app icon and the menu bar.
    static func mark(_ c: CGPoint, _ R: CGFloat) -> CGPath {
        let p = CGMutablePath()
        func ball(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat) { p.addEllipse(in: CGRect(x: c.x + (x - r) * R, y: c.y + (y - r) * R, width: 2 * r * R, height: 2 * r * R)) }
        ball(0, 0.10, 0.76)
        for (x, y, r) in [(-0.74, 0.46, 0.27), (0.66, 0.62, 0.31), (0.86, 0.02, 0.23), (-0.84, -0.08, 0.25), (-0.12, 0.82, 0.25)] as [(CGFloat, CGFloat, CGFloat)] { ball(x, y, r) }
        for (x, y, r) in [(-0.48, -0.86, 0.135), (0.02, -1.08, 0.16), (0.50, -0.74, 0.125)] as [(CGFloat, CGFloat, CGFloat)] {
            p.addRect(CGRect(x: c.x + (x - r * 0.86) * R, y: c.y + y * R, width: r * 1.72 * R, height: (0.1 - y) * R)); ball(x, y, r) }
        return p
    }
}
