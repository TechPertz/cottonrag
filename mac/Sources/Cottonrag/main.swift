import AppKit
import Combine
import CottonragCore
import SwiftUI

let resources = Bundle.main.resourceURL!
let modes: [String: Mode]
do { modes = try Mode.load(resources.appendingPathComponent("modes.json")) } catch {
    FileHandle.standardError.write(Data("Cottonrag: cannot read modes.json: \(error)\n".utf8))
    exit(1)
}

final class AppDelegate: NSObject, NSApplicationDelegate, NSPopoverDelegate {
    private let engine = Engine(modes: modes)
    private var item: NSStatusItem!
    private let popover = NSPopover()
    private var watch: AnyCancellable?

    func applicationDidFinishLaunching(_: Notification) {
        item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        item.button?.target = self
        item.button?.action = #selector(clicked)
        item.button?.sendAction(on: [.leftMouseUp, .rightMouseUp])
        item.button?.toolTip = "Cottonrag. Right-click to turn paper on or off."
        let host = NSHostingController(rootView: Panel(engine: engine) { NSApp.terminate(nil) })
        host.sizingOptions = .preferredContentSize
        popover.contentViewController = host
        popover.behavior = .transient
        watch = engine.$settings.map(\.enabled).removeDuplicates().sink { [weak self] in self?.glyph($0) }
    }

    private func glyph(_ on: Bool) {
        let image = NSImage(contentsOf: resources.appendingPathComponent(on ? "glyph-on.svg" : "glyph-off.svg"))
        image?.size = NSSize(width: 18, height: 18)
        image?.isTemplate = true
        image?.accessibilityDescription = on ? "Cottonrag, on" : "Cottonrag, off"
        item.button?.image = image
    }

    @objc private func clicked() {
        if NSApp.currentEvent?.type == .rightMouseUp || NSApp.currentEvent?.modifierFlags.contains(.control) == true {
            engine.settings.enabled.toggle()
        } else if popover.isShown {
            popover.performClose(nil)
        } else { open() }
    }

    private func open() {
        guard let b = item.button else { return }
        engine.list()
        NSApp.activate(ignoringOtherApps: true)
        popover.show(relativeTo: b.bounds, of: b, preferredEdge: .minY)
        popover.contentViewController?.view.window?.makeKey()
    }

    /// Opening the app again (Finder, Spotlight) opens the panel.
    func applicationShouldHandleReopen(_: NSApplication, hasVisibleWindows _: Bool) -> Bool { open(); return false }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
if let i = CommandLine.arguments.firstIndex(of: "--render") {
    Render.run(Array(CommandLine.arguments[(i + 1)...]))
}
if let id = Bundle.main.bundleIdentifier, NSRunningApplication.runningApplications(withBundleIdentifier: id).count > 1 { exit(0) }
let delegate = AppDelegate()
app.delegate = delegate
app.run()
