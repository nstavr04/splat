import AppKit

/// Everything in Settings.
enum Prefs {
    static let d = UserDefaults.standard
    static func start() {
        d.register(defaults: ["volume": 0.8, "meltAfter": 8.0, "messSize": 1.0, "openOnScrape": true, "dragTrigger": true, "keyCode": 1, "keyMods": Int(NSEvent.ModifierFlags([.control, .option]).rawValue), "keyName": "S",
                              "name": NSFullUserName().split(separator: " ").first.map(String.init) ?? "Someone",
                              "inbox": FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask)[0].path])
    }
    static var volume: Float { Float(d.double(forKey: "volume")) }
    static var meltAfter: Double { max(2, d.double(forKey: "meltAfter")) }
    static var messSize: CGFloat { CGFloat(max(0.6, min(1.5, d.double(forKey: "messSize")))) }
    static var openOnScrape: Bool { d.bool(forKey: "openOnScrape") }
    static var paused: Bool { d.bool(forKey: "paused") }
    static var dragTrigger: Bool { d.bool(forKey: "dragTrigger") }
    static var name: String { let n = (d.string(forKey: "name") ?? "").trimmingCharacters(in: .whitespaces); return n.isEmpty ? "Someone" : String(n.prefix(30)) }
    /// Falls back to Downloads if the chosen folder has gone.
    static var inbox: URL {
        let u = URL(fileURLWithPath: d.string(forKey: "inbox") ?? "/nowhere"); var dir: ObjCBool = false
        return FileManager.default.fileExists(atPath: u.path, isDirectory: &dir) && dir.boolValue ? u : FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask)[0]
    }
}
