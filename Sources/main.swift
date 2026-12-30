import AppKit
import Network

final class App: NSObject, NSApplicationDelegate, NSMenuDelegate, NSWindowDelegate, NSDraggingDestination {
    private let menu = NSMenu()
    private var item: NSStatusItem!
    private var monitors: [Any] = []
    private var dragCount = NSPasteboard(name: .drag).changeCount

    func applicationDidFinishLaunching(_ n: Notification) {
        Sound.warmUp(); NSApp.mainMenu = Settings.menuBar()
        let net = Net.shared, support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("Splat")
        do { net.me = try Identity.load(from: support) } catch { App.alert("Splat couldn't start", "It couldn't save its security key: \(error.localizedDescription)"); NSApp.terminate(nil); return }
        net.myName = Prefs.name; net.inbox = Prefs.inbox
        net.onHit = { t in
            // If they threw first, we now know which side they're on too.
            if let e = t.head.entry, Seats.saved(t.from) == nil { Seats.set(t.from, e) }
            MessOverlay.shared.hit(t.head.ammo.flatMap(Ammo.init) ?? .snowball, power: min(1.3, max(0.1, t.head.power)), angle: t.head.angle, entry: Seats.side(t.from), files: t.files, from: t.name)
        }
        net.start()

        item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        item.button?.image = Art.menuIcon; item.button?.setAccessibilityLabel("Splat")
        item.button?.target = self; item.button?.action = #selector(clicked); item.button?.sendAction(on: [.leftMouseUp, .rightMouseUp])
        item.button?.toolTip = "Splat"; menu.delegate = self
        // Files can be dropped straight onto the icon.
        item.button?.window?.registerForDraggedTypes([.fileURL]); item.button?.window?.delegate = self
        HotKey.fire = { [weak self] in self?.shortcut() }; HotKey.apply()

        // The slingshot pops up when a dragged file nears the bottom middle of the screen.
        let down = NSEvent.addGlobalMonitorForEvents(matching: .leftMouseDown) { [weak self] _ in self?.dragCount = NSPasteboard(name: .drag).changeCount }
        let drag = NSEvent.addGlobalMonitorForEvents(matching: .leftMouseDragged) { [weak self] _ in self?.dragged() }
        let up = NSEvent.addGlobalMonitorForEvents(matching: .leftMouseUp) { _ in DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { Sling.shared.dragEnded() } }
        monitors = [down, drag, up].compactMap { $0 }
        NSApp.servicesProvider = self
        // Quiet when macOS starts it at login or for a right-click; otherwise say hello.
        let e = NSAppleEventManager.shared().currentAppleEvent
        let quiet = e?.paramDescriptor(forKeyword: AEKeyword(keyAEPropData))?.enumCodeValue == OSType(keyAELaunchedAsLogInItem) || e?.paramDescriptor(forKeyword: AEKeyword(keyAEPropData))?.enumCodeValue == OSType(keyAELaunchedAsServiceItem)
        if !quiet { Sling.shared.present([], sticky: true) }
    }

    /// Right-click a file in Finder → Throw with Splat.
    @objc func throwFiles(_ pb: NSPasteboard, userData: String, error: AutoreleasingUnsafeMutablePointer<NSString>) {
        let urls = pb.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? []
        if urls.isEmpty { error.pointee = "Nothing to throw"; return }
        DispatchQueue.main.async { Sling.shared.present(urls, sticky: true, aim: true) }
    }

    /// Opening Splat again (Spotlight, Applications) brings the slingshot up.
    func applicationShouldHandleReopen(_ s: NSApplication, hasVisibleWindows f: Bool) -> Bool { Sling.shared.present([], sticky: true); return false }

    /// Click opens the tray. Right-click (or control-click) opens the menu.
    @objc private func clicked() {
        let e = NSApp.currentEvent
        if e?.type == .rightMouseUp || e?.modifierFlags.contains(.control) == true { item.menu = menu; item.button?.performClick(nil); item.menu = nil } else { Sling.shared.toggle() }
    }
    /// From any app: load what's selected in Finder and go straight to aiming, or open the empty tray.
    private func shortcut() {
        if Sling.shared.isBusy { return }; if Sling.shared.panel != nil { return Sling.shared.hide() }
        Finder.selection { Sling.shared.present($0, sticky: true, aim: !$0.isEmpty) }
    }
    @objc func settings() { Settings.shared.open() }
    func draggingEntered(_ s: NSDraggingInfo) -> NSDragOperation { item.button?.highlight(true); return .copy }
    func draggingExited(_ s: NSDraggingInfo?) { item.button?.highlight(false) }
    func performDragOperation(_ s: NSDraggingInfo) -> Bool {
        item.button?.highlight(false); let u = s.draggingPasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? []
        DispatchQueue.main.async { Sling.shared.present(u, sticky: true) }; return !u.isEmpty
    }

    private func dragged() {
        let pb = NSPasteboard(name: .drag)
        guard Prefs.dragTrigger, Sling.shared.panel == nil, pb.changeCount != dragCount, pb.types?.contains(.fileURL) == true else { return }
        let p = NSEvent.mouseLocation
        guard let f = NSScreen.screens.first(where: { $0.frame.contains(p) })?.frame,
              p.y - f.minY < f.height * 0.33, abs(p.x - f.midX) < f.width * 0.22 else { return }
        Sling.shared.present([], sticky: false)
    }

    func menuNeedsUpdate(_ m: NSMenu) {
        m.removeAllItems()
        m.addItem(withTitle: "Open Slingshot" + (HotKey.shown.isEmpty ? "" : "   " + HotKey.shown), action: #selector(openTray), keyEquivalent: "").target = self
        m.addItem(withTitle: "Practice Throw", action: #selector(practice), keyEquivalent: "").target = self
        m.addItem(.separator())
        for a in Ammo.allCases {
            let i = m.addItem(withTitle: a.title, action: #selector(pickAmmo(_:)), keyEquivalent: ""); i.target = self; i.representedObject = a.rawValue
            i.state = a == Ammo.current ? .on : .off; let img = a.toy.copy() as! NSImage; img.size = CGSize(width: 22, height: 22); i.image = img
        }
        m.addItem(.separator())
        let names = Net.shared.peers.map(\.name)
        m.addItem(withTitle: names.isEmpty ? "No friends with Splat nearby" : "Nearby: " + names.joined(separator: ", "), action: nil, keyEquivalent: "")
        let duck = m.addItem(withTitle: "Duck Everything", action: #selector(toggleDuck), keyEquivalent: ""); duck.target = self; duck.state = Prefs.paused ? .on : .off
        m.addItem(withTitle: "Settings…", action: #selector(settings), keyEquivalent: ",").target = self
        m.addItem(.separator())
        m.addItem(withTitle: "Quit Splat", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
    }
    @objc private func pickAmmo(_ i: NSMenuItem) { if let a = (i.representedObject as? String).flatMap(Ammo.init) { Ammo.current = a; Sound.tick() } }
    @objc private func toggleDuck() { Prefs.d.set(!Prefs.paused, forKey: "paused") }
    @objc private func openTray() { Sling.shared.present([], sticky: true) }
    @objc private func practice() {
        let u = FileManager.default.temporaryDirectory.appendingPathComponent("invoice.txt")
        try? "You owe me one snowball.\n".write(to: u, atomically: true, encoding: .utf8)
        Sling.shared.present([u], sticky: true, practice: true, aim: true)
    }
    static func alert(_ t: String, _ b: String) { let a = NSAlert(); a.messageText = t; a.informativeText = b; a.runModal() }
}

let args = CommandLine.arguments
func arg(_ k: String) -> String? { args.firstIndex(of: k).flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil } }
let app = NSApplication.shared
Prefs.start()
var keep: App?
if args.contains("--render") || args.contains("--catch") || args.contains("--throw") { app.setActivationPolicy(.prohibited); Checks.run() }
else if args.contains("--selftest") { app.setActivationPolicy(.accessory); DispatchQueue.main.async { Checks.run() } }
else { app.setActivationPolicy(.accessory); keep = App(); app.delegate = keep }
app.run()
