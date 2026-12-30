import AppKit
import Carbon.HIToolbox

/// The shortcut that works from any app. Uses the system's own hot keys, so Splat never watches your typing.
enum HotKey {
    static var fire: (() -> Void)?
    private static var ref: EventHotKeyRef?, installed = false

    /// Puts the saved shortcut into effect. False if macOS refused it.
    @discardableResult static func apply() -> Bool {
        pause(); let code = Prefs.d.integer(forKey: "keyCode"); guard code >= 0 else { return true }
        if !installed {
            installed = true; var kind = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
            InstallEventHandler(GetApplicationEventTarget(), { _, _, _ in DispatchQueue.main.async { HotKey.fire?() }; return noErr }, 1, &kind, nil, nil)
        }
        let f = NSEvent.ModifierFlags(rawValue: UInt(Prefs.d.integer(forKey: "keyMods"))); var m = 0
        if f.contains(.command) { m |= cmdKey }; if f.contains(.option) { m |= optionKey }; if f.contains(.control) { m |= controlKey }; if f.contains(.shift) { m |= shiftKey }
        return RegisterEventHotKey(UInt32(code), UInt32(m), EventHotKeyID(signature: 0x53504C54, id: 1), GetApplicationEventTarget(), 0, &ref) == noErr
    }
    static func pause() { if let r = ref { UnregisterEventHotKey(r); ref = nil } }

    static func symbols(_ f: NSEvent.ModifierFlags) -> String { (f.contains(.control) ? "⌃" : "") + (f.contains(.option) ? "⌥" : "") + (f.contains(.shift) ? "⇧" : "") + (f.contains(.command) ? "⌘" : "") }
    static var shown: String { Prefs.d.integer(forKey: "keyCode") < 0 ? "" : symbols(NSEvent.ModifierFlags(rawValue: UInt(Prefs.d.integer(forKey: "keyMods")))) + (Prefs.d.string(forKey: "keyName") ?? "") }
    private static let special: [Int: String] = [kVK_Space: "Space", kVK_Return: "↩", kVK_Tab: "⇥", kVK_LeftArrow: "←", kVK_RightArrow: "→", kVK_UpArrow: "↑", kVK_DownArrow: "↓", kVK_Home: "↖", kVK_End: "↘", kVK_PageUp: "⇞", kVK_PageDown: "⇟",
        kVK_F1: "F1", kVK_F2: "F2", kVK_F3: "F3", kVK_F4: "F4", kVK_F5: "F5", kVK_F6: "F6", kVK_F7: "F7", kVK_F8: "F8", kVK_F9: "F9", kVK_F10: "F10", kVK_F11: "F11", kVK_F12: "F12", kVK_F13: "F13", kVK_F14: "F14", kVK_F15: "F15", kVK_F16: "F16", kVK_F17: "F17", kVK_F18: "F18", kVK_F19: "F19"]

    /// Saves what was pressed. Needs ⌘, ⌃ or ⌥ (or an F key), or it would swallow normal typing.
    static func record(_ e: NSEvent) -> Bool {
        let f = e.modifierFlags.intersection([.command, .option, .control, .shift]), code = Int(e.keyCode)
        let name = special[code] ?? (e.characters(byApplyingModifiers: []) ?? "").uppercased(); let isF = name.count > 1 && name.hasPrefix("F")
        guard !name.isEmpty, isF || !f.intersection([.command, .option, .control]).isEmpty else { return false }
        let old = (Prefs.d.integer(forKey: "keyCode"), Prefs.d.integer(forKey: "keyMods"), Prefs.d.string(forKey: "keyName"))
        func save(_ c: Int, _ m: Int, _ n: String?) { Prefs.d.set(c, forKey: "keyCode"); Prefs.d.set(m, forKey: "keyMods"); Prefs.d.set(n, forKey: "keyName") }
        save(code, Int(f.rawValue), name); if apply() { return true }
        save(old.0, old.1, old.2); apply(); return false
    }
    static func clear() { pause(); Prefs.d.set(-1, forKey: "keyCode") }
}

/// What's selected in Finder, only when Finder is the app in front.
enum Finder {
    static func selection(_ done: @escaping ([URL]) -> Void) {
        guard NSWorkspace.shared.frontmostApplication?.bundleIdentifier == "com.apple.finder" else { return done([]) }
        DispatchQueue.global(qos: .userInitiated).async { // macOS asks once, and waits for the answer
            let t = NSAppleEventDescriptor(bundleIdentifier: "com.apple.finder")
            let ok = AEDeterminePermissionToAutomateTarget(t.aeDesc, typeWildCard, typeWildCard, true) == noErr
            DispatchQueue.main.async { done(ok ? ask() : []) }
        }
    }
    private static func ask() -> [URL] {
        let s = NSAppleScript(source: "with timeout of 2 seconds\ntell application \"Finder\" to set picked to selection as alias list\nend timeout\nset out to {}\nrepeat with f in picked\nset end of out to POSIX path of f\nend repeat\nreturn out")
        var err: NSDictionary?; guard let r = s?.executeAndReturnError(&err), err == nil, r.numberOfItems > 0 else { return [] }
        return (1...r.numberOfItems).compactMap { r.atIndex($0)?.stringValue }.map { URL(fileURLWithPath: $0) }
    }
}
