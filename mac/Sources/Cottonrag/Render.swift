import AppKit
import CottonragCore
import SwiftUI

/// Development only: `--render page.png out.png mode [grain]` puts a picture on screen under the
/// filter and photographs just those two windows. `--render panel out.png` draws the panel.
enum Render {
    typealias Shoot = @convention(c) (CGRect, CFArray, UInt32) -> Unmanaged<CGImage>?

    static func run(_ a: [String]) -> Never {
        let app = NSApplication.shared
        guard a.count >= 2 else { print("usage: --render page.png out.png mode [grain] [invert] [hole] [track bundle-id] | --render panel out.png"); exit(64) }
        if a[0] == "panel" {
            let e = Engine(modes: modes)
            e.list()
            let v = NSHostingView(rootView: Panel(engine: e, quit: {}).background(Color(nsColor: .windowBackgroundColor)))
            v.frame.size = v.fittingSize
            let w = NSWindow(contentRect: v.frame, styleMask: .borderless, backing: .buffered, defer: false)
            w.contentView = v
            w.orderFrontRegardless()
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) { write(shoot([w]), a[1]) }
        } else {
            let s = NSScreen.main!, level = Int(CGWindowLevelForKey(.screenSaverWindow))
            guard let o = Overlay(s, level: level, capturable: true), a.count > 2, let m = modes[a[2]] else { print("no filter or mode"); exit(1) }
            let page = NSWindow(contentRect: s.frame, styleMask: .borderless, backing: .buffered, defer: false)
            page.level = NSWindow.Level(rawValue: level - 1)
            let v = NSImageView(frame: NSRect(origin: .zero, size: s.frame.size))
            v.image = NSImage(contentsOfFile: a[0])
            v.imageScaling = .scaleAxesIndependently
            page.contentView = v
            page.orderFrontRegardless()
            o.show(Look(m), texture: a.count > 3 ? Double(a[3])! : m.texture, brightness: 1, invert: a.contains("invert"))
            if a.contains("hole") {
                o.mask(filteredArea(screen: v.bounds, panes: [
                    Pane(frame: CGRect(x: 200, y: 150, width: 420, height: 300), color: true),
                    Pane(frame: CGRect(x: 480, y: 80, width: 300, height: 200), color: false),
                ], radius: 12))
            }
            if let i = a.firstIndex(of: "track") {
                let seen = Win.onScreen()
                for w in seen where w.bundle == a[i + 1] { print(w.app, w.frame) }
                o.mask(filteredArea(screen: v.bounds, panes: seen.reversed().map { Pane(frame: s.local($0.frame), color: $0.bundle == a[i + 1]) }, radius: 12))
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { write(shoot([o.window, page]), a[1]) }
        }
        app.run()
        exit(0)
    }

    private static func shoot(_ windows: [NSWindow]) -> CGImage? {
        guard let f = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImageFromArray") else { return nil }
        var ids = windows.map { UnsafeRawPointer(bitPattern: $0.windowNumber) }
        return unsafeBitCast(f, to: Shoot.self)(.null, CFArrayCreate(nil, &ids, ids.count, nil), 0)?.takeRetainedValue()
    }

    private static func write(_ image: CGImage?, _ path: String) -> Never {
        guard let image, let d = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]) else { print("no picture"); exit(1) }
        try! d.write(to: URL(fileURLWithPath: path))
        print("\(image.width)x\(image.height)")
        exit(0)
    }
}
