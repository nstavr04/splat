import AppKit
import SwiftUI
import ServiceManagement

/// The Settings window. While it's open Splat has a normal menu at the top left; otherwise it's only the menu bar icon.
final class Settings: NSObject, NSWindowDelegate {
    static let shared = Settings()
    private(set) var window: NSWindow?

    @objc func open() {
        Sling.shared.hide()
        if window == nil {
            let tabs = NSTabViewController(); tabs.tabStyle = .toolbar
            func add<V: View>(_ name: String, _ icon: String, _ v: V) {
                let h = NSHostingController(rootView: v.formStyle(.grouped).frame(width: 480).fixedSize(horizontal: false, vertical: true)); h.sizingOptions = .preferredContentSize; h.title = name
                let i = NSTabViewItem(viewController: h); i.label = name; i.image = NSImage(systemSymbolName: icon, accessibilityDescription: name); tabs.addTabViewItem(i)
            }
            add("Throwing", "paperplane.fill", ThrowingTab()); add("Catching", "tray.and.arrow.down.fill", CatchingTab()); add("Friends", "person.2.fill", FriendsTab())
            let w = NSWindow(contentViewController: tabs); w.styleMask = [.titled, .closable, .miniaturizable]; w.toolbarStyle = .preference; w.isReleasedWhenClosed = false; w.delegate = self; w.center(); window = w
        }
        NSApp.setActivationPolicy(.regular); NSApp.activate(ignoringOtherApps: true); window?.makeKeyAndOrderFront(nil)
    }
    func windowWillClose(_ n: Notification) { window = nil; HotKey.apply(); DispatchQueue.main.async { NSApp.setActivationPolicy(.accessory) } }

    static func menuBar() -> NSMenu {
        let bar = NSMenu()
        func menu(_ t: String, _ items: [(String, Selector, String)?]) {
            let m = NSMenu(title: t); for i in items { if let i { m.addItem(withTitle: i.0, action: i.1, keyEquivalent: i.2) } else { m.addItem(.separator()) } }
            let h = NSMenuItem(title: t, action: nil, keyEquivalent: ""); h.submenu = m; bar.addItem(h)
        }
        menu("Splat", [("About Splat", #selector(NSApplication.orderFrontStandardAboutPanel(_:)), ""), nil, ("Settings…", #selector(App.settings), ","), nil, ("Hide Splat", #selector(NSApplication.hide(_:)), "h"), ("Quit Splat", #selector(NSApplication.terminate(_:)), "q")])
        menu("Edit", [("Undo", Selector(("undo:")), "z"), nil, ("Cut", #selector(NSText.cut(_:)), "x"), ("Copy", #selector(NSText.copy(_:)), "c"), ("Paste", #selector(NSText.paste(_:)), "v"), ("Select All", #selector(NSText.selectAll(_:)), "a")])
        menu("Window", [("Minimise", #selector(NSWindow.performMiniaturize(_:)), "m"), ("Close", #selector(NSWindow.performClose(_:)), "w")])
        return bar
    }
}

/// Click it, press the keys you want. Esc keeps the old one, ⌫ removes it.
struct ShortcutField: View {
    @State private var shown = HotKey.shown
    @State private var listening = false
    @State private var nope = false
    @State private var monitor: Any?
    var body: some View {
        HStack(spacing: 6) {
            Button { listening ? stop() : listen() } label: {
                Text(listening ? (nope ? "Add ⌘, ⌃ or ⌥" : "Press keys…") : shown.isEmpty ? "Record shortcut" : shown).font(.system(.body, design: .rounded).weight(.semibold)).frame(minWidth: 116)
            }.tint(listening ? .pink : nil).buttonStyle(.bordered)
            if !shown.isEmpty, !listening { Button { HotKey.clear(); shown = "" } label: { Image(systemName: "xmark.circle.fill") }.buttonStyle(.plain).foregroundStyle(.secondary).accessibilityLabel("Remove shortcut") }
        }.onDisappear(perform: stop)
    }
    private func listen() {
        HotKey.pause(); listening = true; nope = false // so the current one can be pressed again
        monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { e in
            let plain = e.modifierFlags.intersection([.command, .option, .control, .shift]).isEmpty
            if plain, e.keyCode == 53 { stop() } else if plain, e.keyCode == 51 { HotKey.clear(); stop() } else if HotKey.record(e) { Sound.tick(); stop() } else { nope = true; HotKey.pause() }
            return nil
        }
    }
    private func stop() { if let m = monitor { NSEvent.removeMonitor(m); monitor = nil }; guard listening else { return }; listening = false; HotKey.apply(); shown = HotKey.shown }
}

struct ThrowingTab: View {
    @AppStorage("name") private var name = ""
    @AppStorage("dragTrigger") private var drag = true
    @AppStorage("volume") private var volume = 0.8
    @State private var login = SMAppService.mainApp.status == .enabled
    var body: some View {
        Form {
            Section {
                LabeledContent("Shortcut") { ShortcutField() }
                Toggle("Pop up when I drag a file to the bottom of the screen", isOn: $drag)
            } footer: { Text("Select files in Finder and press the shortcut: they're already in the slingshot. macOS asks once if Splat may see what you've selected.").foregroundStyle(.secondary) }
            Section {
                TextField("Name friends see", text: $name).onSubmit { Net.shared.rename() }
                LabeledContent("Silly noises") { HStack { Image(systemName: "speaker.fill"); Slider(value: $volume, in: 0...1) { if !$0 { Sound.boing() } }.labelsHidden(); Image(systemName: "speaker.wave.3.fill") }.foregroundStyle(.secondary).frame(width: 230) }
                Toggle("Open at login", isOn: $login).onChange(of: login) { on in
                    do { if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() } } catch { login = SMAppService.mainApp.status == .enabled }
                }
            }
        }.onDisappear { Net.shared.rename() }
    }
}

struct CatchingTab: View {
    @AppStorage("inbox") private var inbox = ""
    @AppStorage("meltAfter") private var melt = 8.0
    @AppStorage("messSize") private var mess = 1.0
    @AppStorage("openOnScrape") private var open = true
    @AppStorage("paused") private var paused = false
    var body: some View {
        Form {
            Section {
                LabeledContent("Files land in") { HStack { Text(Prefs.inbox.lastPathComponent).foregroundStyle(.secondary); Button("Choose…", action: choose) } }
                Toggle("Show it in Finder when I scrape it out", isOn: $open)
                Picker("Mess", selection: $mess) { Text("Tidy").tag(0.7); Text("Normal").tag(1.0); Text("Ridiculous").tag(1.45) }.pickerStyle(.segmented)
                LabeledContent("Starts melting after") { HStack { Slider(value: $melt, in: 2...30, step: 1).labelsHidden().frame(width: 170); Text("\(Int(melt)) s").monospacedDigit().foregroundStyle(.secondary).frame(width: 36, alignment: .trailing) } }
            }
            Section { Toggle("Duck everything", isOn: $paused) } footer: { Text("Nobody can throw at you while this is on. Good for meetings.").foregroundStyle(.secondary) }
        }
    }
    private func choose() {
        let o = NSOpenPanel(); o.canChooseDirectories = true; o.canChooseFiles = false; o.canCreateDirectories = true; o.directoryURL = Prefs.inbox
        if o.runModal() == .OK, let u = o.url { inbox = u.path; Net.shared.inbox = Prefs.inbox }
    }
}

struct FriendsTab: View {
    @State private var people = Friends.all
    var body: some View {
        Form {
            Section {
                if people.isEmpty { Text("Nobody yet. The first time you throw at someone, you both check a six-digit code.").foregroundStyle(.secondary) }
                ForEach(people.sorted { $0.value < $1.value }, id: \.key) { p in
                    LabeledContent(p.value) { Button("Forget") { Friends.forget(p.key); people = Friends.all } }
                }
            } footer: { if !people.isEmpty { Text("Someone you forget has to match a code with you again.").foregroundStyle(.secondary) } }
        }.onAppear { people = Friends.all }
    }
}
