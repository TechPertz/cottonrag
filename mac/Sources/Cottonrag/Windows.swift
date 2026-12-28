import AppKit
import CottonragCore

/// An ordinary window. Position and owner need no permission; titles would, so they are not used.
struct Win: Identifiable, Equatable {
    var id: Int
    var pid: pid_t
    var app: String
    var bundle: String
    var frame: CGRect  // global, top-left origin
    var layer: Int

    private static var bundles: [pid_t: String] = [:]
    private static func bundle(_ pid: pid_t, _ name: String) -> String {
        if let b = bundles[pid] { return b }
        if bundles.count > 200 { bundles = [:] }
        let b = NSRunningApplication(processIdentifier: pid)?.bundleIdentifier ?? name
        bundles[pid] = b
        return b
    }

    /// Front to back.
    static func onScreen() -> [Win] {
        let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
        let mine = getpid()
        return list.compactMap { w in
            guard let id = w[kCGWindowNumber as String] as? Int, let pid = w[kCGWindowOwnerPID as String] as? pid_t, pid != mine,
                let layer = w[kCGWindowLayer as String] as? Int, (0..<20).contains(layer) || layer == 101,
                (w[kCGWindowAlpha as String] as? Double ?? 1) > 0.05,
                let b = w[kCGWindowBounds as String] as? NSDictionary, let frame = CGRect(dictionaryRepresentation: b),
                frame.width > 40, frame.height > 20
            else { return nil }
            let name = w[kCGWindowOwnerName as String] as? String ?? ""
            if ["Dock", "Window Server", "WindowManager"].contains(name) { return nil }
            return Win(id: id, pid: pid, app: name, bundle: bundle(pid, name), frame: frame, layer: layer)
        }
    }
}

extension NSScreen {
    /// From global top-left coordinates to this screen's own bottom-left ones.
    func local(_ r: CGRect) -> CGRect {
        let top = NSScreen.screens[0].frame.maxY
        return CGRect(x: r.minX - frame.minX, y: top - r.maxY - frame.minY, width: r.width, height: r.height)
    }
}
