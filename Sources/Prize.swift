import AppKit
import QuickLookThumbnailing

/// The files as a little pile of pictures: real previews once macOS has made them, icons until then.
final class Pile {
    let files: [URL]; private var pics: [(NSImage, Bool)]; var changed: (() -> Void)?
    init(_ files: [URL]) {
        self.files = files; pics = files.prefix(3).map { (NSWorkspace.shared.icon(forFile: $0.path), false) }
        for (i, f) in files.prefix(3).enumerated() {
            let r = QLThumbnailGenerator.Request(fileAt: f, size: CGSize(width: 220, height: 220), scale: 2, representationTypes: .thumbnail)
            QLThumbnailGenerator.shared.generateBestRepresentation(for: r) { [weak self] t, _ in guard let t else { return }; DispatchQueue.main.async { self?.pics[i] = (t.nsImage, true); self?.changed?() } }
        }
    }
    var title: String { files.count == 1 ? files[0].lastPathComponent : "\(files.count) files" }
    func draw(at c: CGPoint, size s: CGFloat) {
        let many = pics.count > 1
        for (i, (pic, preview)) in pics.enumerated().reversed() {
            let side = s * (many ? 0.78 : 1), k = side / max(pic.size.width, pic.size.height), z = CGSize(width: pic.size.width * k, height: pic.size.height * k)
            NSGraphicsContext.saveGraphicsState(); let t = NSAffineTransform(); t.translateX(by: c.x + (many ? s * [0, 0.2, -0.2][i] : 0), yBy: c.y - (many && i > 0 ? s * 0.02 : 0)); t.rotate(byDegrees: many ? [-3, -14, 13][i] : -5); t.concat()
            let b = CGRect(x: -z.width / 2, y: -z.height / 2, width: z.width, height: z.height)
            if preview { NSColor.white.setFill(); NSBezierPath(roundedRect: b.insetBy(dx: -s * 0.02, dy: -s * 0.02), xRadius: s * 0.06, yRadius: s * 0.06).fill(); Art.plum.withAlphaComponent(0.18).setStroke(); NSBezierPath(roundedRect: b.insetBy(dx: -s * 0.02, dy: -s * 0.02), xRadius: s * 0.06, yRadius: s * 0.06).stroke(); NSBezierPath(roundedRect: b, xRadius: s * 0.045, yRadius: s * 0.045).addClip() }
            pic.draw(in: b); NSGraphicsContext.restoreGraphicsState()
        }
    }
    /// The files sealed inside a snowball, tomato, egg or slime.
    func draw(inside a: Ammo, _ r: CGRect) {
        a.toy.draw(in: r); draw(at: CGPoint(x: r.midX, y: r.midY - r.height * 0.02), size: r.width * 0.46)
        a.toy.draw(in: r, from: .zero, operation: .sourceAtop, fraction: a == .snowball || a == .egg ? 0.34 : 0.28)
    }
}
