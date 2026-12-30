import AppKit

struct RGB { var r: Float, g: Float, b: Float
    init(r: Float, g: Float, b: Float) { self.r = r; self.g = g; self.b = b }
    init(_ hex: UInt32) { r = Float(hex >> 16 & 255) / 255; g = Float(hex >> 8 & 255) / 255; b = Float(hex & 255) / 255 }
    var ns: NSColor { NSColor(srgbRed: CGFloat(r), green: CGFloat(g), blue: CGFloat(b), alpha: 1) }
}

/// How an inflated shape catches the light.
struct Vinyl {
    var color: RGB, shade: RGB
    var gloss: Float = 1        // hard white highlight
    var puff: CGFloat = 30      // how far in from the edge the shape keeps rising, in points
    var melt: CGFloat = 0       // rounds and merges joins, in points
}

/// Turns any flat path into a glossy, puffy toy: measure distance to the edge, treat it as height, light it.
enum Toy {
    /// Draws into `ctx`, whose coordinates match the path's.
    static func draw(_ path: CGPath, _ v: Vinyl, in ctx: CGContext, clip: CGRect, scale: CGFloat, shadow: CGFloat = 0) {
        let box = path.boundingBoxOfPath.insetBy(dx: -v.melt * 2 - 3, dy: -v.melt * 2 - 3).intersection(clip.insetBy(dx: -v.puff * 1.5, dy: -v.puff * 1.5)).integral
        guard box.width > 1, box.height > 1, let img = image(path, v, box, scale) else { return }
        ctx.saveGState()
        if shadow > 0 { ctx.setShadow(offset: CGSize(width: 0, height: -shadow * scale * 0.5), blur: shadow * scale, color: CGColor(srgbRed: 0.12, green: 0.03, blue: 0.12, alpha: 0.45)) }
        ctx.interpolationQuality = .high; ctx.draw(img, in: box); ctx.restoreGState()
    }

    static func picture(_ size: CGSize, scale: CGFloat = 2, _ body: (CGContext, CGRect) -> Void) -> NSImage {
        let c = CGContext(data: nil, width: Int(size.width * scale), height: Int(size.height * scale), bitsPerComponent: 8, bytesPerRow: 0,
                          space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        c.scaleBy(x: scale, y: scale); body(c, CGRect(origin: .zero, size: size))
        return NSImage(cgImage: c.makeImage()!, size: size)
    }

    private static func image(_ path: CGPath, _ v: Vinyl, _ box: CGRect, _ scale: CGFloat) -> CGImage? {
        let w = Int(box.width * scale), h = Int(box.height * scale), n = w * h
        guard w > 1, h > 1, let m = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w, space: CGColorSpaceCreateDeviceGray(),
              bitmapInfo: CGImageAlphaInfo.none.rawValue), let md = m.data?.assumingMemoryBound(to: UInt8.self),
              let o = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue), let od = o.data?.assumingMemoryBound(to: UInt8.self) else { return nil }
        m.scaleBy(x: scale, y: scale); m.translateBy(x: -box.minX, y: -box.minY)
        m.setFillColor(gray: 1, alpha: 1); 
        // Fill each piece on its own: overlapping pieces drawn in opposite directions would cancel out.
        var piece = CGMutablePath()
        func flush() { if !piece.isEmpty { m.addPath(piece); m.fillPath(); piece = CGMutablePath() } }
        path.applyWithBlock { e in
            let q = e.pointee.points
            switch e.pointee.type {
            case .moveToPoint: flush(); piece.move(to: q[0])
            case .addLineToPoint: piece.addLine(to: q[0])
            case .addQuadCurveToPoint: piece.addQuadCurve(to: q[1], control: q[0])
            case .addCurveToPoint: piece.addCurve(to: q[2], control1: q[0], control2: q[1])
            case .closeSubpath: piece.closeSubpath()
            @unknown default: break
            }
        }
        flush()

        var mask = [Float](unsafeUninitializedCapacity: n) { b, c in for i in 0..<n { b[i] = Float(md[i]) / 255 }; c = n }
        let melt = Int(v.melt * scale)
        if melt > 0 {
            blur(&mask, w, h, melt); blur(&mask, w, h, max(1, melt / 2))
            let soft = min(0.4, 0.45 / Float(melt))
            for i in 0..<n { let t = max(0, min(1, (mask[i] - 0.5 + soft) / (2 * soft))); mask[i] = t * t * (3 - 2 * t) }
        }
        let r = Float(v.puff * scale)
        var hgt = distance(mask, w, h)
        for i in 0..<n { let d = min(1, hgt[i] / r); hgt[i] = r * 0.92 * sin(d * .pi / 2) }
        blur(&hgt, w, h, max(1, Int(r * 0.17))); blur(&hgt, w, h, max(1, Int(r * 0.12)))

        // Main light from the top left, a big soft fill, and a glow bouncing up from the lower right.
        func unit(_ x: Float, _ y: Float, _ z: Float) -> (Float, Float, Float) { let l = (x * x + y * y + z * z).squareRoot(); return (x / l, y / l, z / l) }
        let L = unit(-0.5, 0.72, 0.62), H = unit(-0.42, 0.60, 0.95), K = unit(0.62, -0.42, 0.62)
        let c = v.color, s = v.shade, gloss = v.gloss
        hgt.withUnsafeBufferPointer { z in mask.withUnsafeBufferPointer { a in
            DispatchQueue.concurrentPerform(iterations: h) { y in
                let up = max(0, y - 1) * w, dn = min(h - 1, y + 1) * w, row = y * w
                for x in 0..<w {
                    let i = row + x, al = a[i]; if al <= 0.003 { od[i * 4] = 0; od[i * 4 + 1] = 0; od[i * 4 + 2] = 0; od[i * 4 + 3] = 0; continue }
                    let dx = (z[row + min(w - 1, x + 1)] - z[row + max(0, x - 1)]) * 0.5, dy = (z[up + x] - z[dn + x]) * 0.5
                    let q = 1 / (dx * dx + dy * dy + 1).squareRoot(), nx = -dx * q, ny = -dy * q, nz = q
                    let lit = max(0, min(1, 0.42 + 0.72 * (nx * L.0 + ny * L.1 + nz * L.2) - 0.02))
                    let k = lit * lit * (3 - 2 * lit), rim = pow(1 - nz, 2.2)
                    let hs = nx * H.0 + ny * H.1 + nz * H.2, ks = nx * K.0 + ny * K.1 + nz * K.2
                    let edge = max(0, min(1, (hs - 0.976) / 0.010)), glow = max(0, min(1, (hs - 0.86) / 0.14))
                    let flat = nz > 0.992 ? max(0, 1 - (nz - 0.992) / 0.004) : 1 // no glare across flat tops
                    let bounce = max(0, min(1, (ks - 0.72) / 0.2)) * 0.30
                    let white = min(1, edge * flat * 0.92 * gloss + glow * glow * 0.20 * gloss)
                    func mix(_ sh: Float, _ co: Float) -> UInt8 {
                        var p = sh + (co - sh) * k
                        p += (co * 1.08 + 0.08 - p) * bounce; p *= 1 - 0.20 * rim * (1 - bounce)
                        p += (1 - p) * white
                        return UInt8(max(0, min(1, p)) * al * 255)
                    }
                    od[i * 4] = mix(s.r, c.r); od[i * 4 + 1] = mix(s.g, c.g); od[i * 4 + 2] = mix(s.b, c.b); od[i * 4 + 3] = UInt8(al * 255)
                }
            }
        } }
        return o.makeImage()
    }

    private static func blur(_ a: inout [Float], _ w: Int, _ h: Int, _ r: Int) {
        var t = [Float](repeating: 0, count: w * h); let k = 1 / Float(2 * r + 1)
        a.withUnsafeMutableBufferPointer { a in t.withUnsafeMutableBufferPointer { t in
            for y in 0..<h { let o = y * w; var s: Float = 0
                for x in -r...r { s += a[o + min(w - 1, max(0, x))] }
                for x in 0..<w { t[o + x] = s * k; s += a[o + min(w - 1, x + r + 1)] - a[o + max(0, x - r)] } }
            var s = [Float](repeating: 0, count: w)
            for y in -r...r { let o = min(h - 1, max(0, y)) * w; for x in 0..<w { s[x] += t[o + x] } }
            for y in 0..<h { let o = y * w, p = min(h - 1, y + r + 1) * w, q = max(0, y - r) * w
                for x in 0..<w { a[o + x] = s[x] * k; s[x] += t[p + x] - t[q + x] } }
        } }
    }

    /// Exact distance from each inside pixel to the edge (Felzenszwalb and Huttenlocher).
    private static func distance(_ m: [Float], _ w: Int, _ h: Int) -> [Float] {
        let far: Float = 1e9
        var d = m.map { $0 > 0.5 ? far : 0 }
        let n = max(w, h) + 2
        var f = [Float](repeating: 0, count: n), g = f, z = [Float](repeating: 0, count: n + 1), v = [Int](repeating: 0, count: n)
        func line(_ c: Int) {
            var k = 0; v[0] = 0; z[0] = -far; z[1] = far
            for q in 1..<c {
                var s: Float
                repeat { let p = v[k]; s = ((f[q] + Float(q * q)) - (f[p] + Float(p * p))) / Float(2 * q - 2 * p); if s <= z[k] { k -= 1 } else { break } } while k >= 0
                k += 1; v[k] = q; z[k] = s; z[k + 1] = far
            }
            k = 0
            for q in 0..<c { while z[k + 1] < Float(q) { k += 1 }; let e = Float(q - v[k]); g[q] = e * e + f[v[k]] }
        }
        // One empty pixel of padding on every side, so shapes cut off by the screen edge still finish cleanly.
        for x in 0..<w { f[0] = 0; for y in 0..<h { f[y + 1] = d[y * w + x] }; f[h + 1] = 0; line(h + 2); for y in 0..<h { d[y * w + x] = g[y + 1] } }
        for y in 0..<h { f[0] = 0; for x in 0..<w { f[x + 1] = d[y * w + x] }; f[w + 1] = 0; line(w + 2); for x in 0..<w { d[y * w + x] = g[x + 1].squareRoot() } }
        return d
    }
}
