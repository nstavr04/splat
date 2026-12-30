import AppKit

/// Which way a friend is sitting. Macs can't sense direction, so you place each friend once and Splat remembers.
enum Side: String, Codable {
    case left, ahead, right
    /// Side by side, my left is your right. Facing each other, it comes over the top for both.
    var opposite: Side { switch self { case .left: return .right; case .right: return .left; case .ahead: return .ahead } }
}

enum Seats {
    static var testing: [String: String]?   // checks never touch real settings
    private static var all: [String: String] {
        get { testing ?? (UserDefaults.standard.dictionary(forKey: "seats") as? [String: String] ?? [:]) }
        set { if testing != nil { testing = newValue } else { UserDefaults.standard.set(newValue, forKey: "seats") } }
    }
    static func saved(_ id: String) -> Side? { all[String(id.prefix(8))].flatMap(Side.init) }
    static func side(_ id: String) -> Side { saved(id) ?? .ahead }
    static func set(_ id: String, _ s: Side) { all[String(id.prefix(8))] = s.rawValue }
}
