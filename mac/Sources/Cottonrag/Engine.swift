import AppKit
import CottonragCore
import ServiceManagement

final class Engine: ObservableObject {
    @Published var settings: Settings { didSet { if settings != oldValue { save(); apply() } } }
    @Published private(set) var windows: [Win] = []
    /// Windows switched to color by hand; forgotten when they close.
    @Published private(set) var colored: Set<Int> = []
    @Published private(set) var now = "paper"
    @Published private(set) var problem: String?

    let modes: [String: Mode]
    private var overlays: [Overlay] = []
    private var minute: Timer?
    private var tracker: Timer?
    private var panes: [Win] = []
    private var moved = Date.distantPast
    private static let key = "settings"

    init(modes: [String: Mode]) {
        self.modes = modes
        settings = UserDefaults.standard.data(forKey: Self.key).flatMap { try? JSONDecoder().decode(Settings.self, from: $0) } ?? Settings()
        let nc = NotificationCenter.default, ws = NSWorkspace.shared.notificationCenter
        nc.addObserver(forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main) { [weak self] _ in self?.rebuild() }
        for n in [NSWorkspace.didWakeNotification, NSWorkspace.screensDidWakeNotification] {
            ws.addObserver(forName: n, object: nil, queue: .main) { [weak self] _ in self?.apply() }
        }
        ws.addObserver(forName: NSWorkspace.activeSpaceDidChangeNotification, object: nil, queue: .main) { [weak self] _ in self?.follow() }
        ws.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main) { [weak self] _ in self?.follow() }
        rebuild()
    }

    private func save() {
        if let d = try? JSONEncoder().encode(settings) { UserDefaults.standard.set(d, forKey: Self.key) }
    }

    private func rebuild() {
        overlays.forEach { $0.close() }
        overlays = []
        apply()
    }

    private func apply() {
        let c = Calendar.current.dateComponents([.hour, .minute], from: Date())
        guard let (name, look) = settings.current(modes, minute: c.hour! * 60 + c.minute!) else { return }
        if now != name { now = name }
        guard settings.enabled else {
            overlays.forEach { $0.close() }
            overlays = []
            minute?.invalidate(); minute = nil
            follow()
            return
        }
        if overlays.isEmpty {
            overlays = NSScreen.screens.compactMap { Overlay($0) }
            problem = overlays.isEmpty ? "This version of macOS no longer has the filter Cottonrag uses." : nil
        }
        for o in overlays { o.show(look, texture: settings.texture ?? look.texture, brightness: settings.brightness, invert: settings.invert) }
        if minute == nil {
            minute = Timer.scheduledTimer(withTimeInterval: 30, repeats: true) { [weak self] _ in if self?.settings.auto == true { self?.apply() } }
            minute?.tolerance = 5
        }
        follow()
    }

    // MARK: windows in color

    func isColored(_ w: Win) -> Bool { colored.contains(w.id) || settings.colorApps.contains(w.bundle) }

    func setColored(_ w: Win, _ on: Bool) {
        if on { colored.insert(w.id) } else {
            colored.remove(w.id)
            settings.colorApps.removeAll { $0 == w.bundle }
        }
        follow()
    }

    func setAlways(_ w: Win, _ on: Bool) {
        settings.colorApps.removeAll { $0 == w.bundle }
        if on { settings.colorApps.append(w.bundle) } else { colored.insert(w.id) }
        follow()
    }

    /// Called when the panel opens.
    func list() { windows = Array(Win.onScreen().filter { $0.layer == 0 && $0.frame.height > 80 }.prefix(8)) }

    /// macOS has no event for a window moving, so look: every frame while things move, ten times a
    /// second while a color window sits still, twice a second while one might appear, else never.
    private func follow() {
        guard settings.enabled, !(colored.isEmpty && settings.colorApps.isEmpty) else {
            tracker?.invalidate(); tracker = nil
            panes = []
            overlays.forEach { $0.mask(nil) }
            return
        }
        let seen = Win.onScreen()
        panes = seen
        for o in overlays {
            let stack = seen.reversed().map { Pane(frame: o.screen.local($0.frame), color: isColored($0)) }
            o.mask(filteredArea(screen: CGRect(origin: .zero, size: o.screen.frame.size), panes: stack, radius: 12))
        }
        pace()
    }

    /// The timer's cheap path: nothing moved, nothing to do.
    private func look() {
        if Win.onScreen() != panes { moved = Date(); follow() } else if Date().timeIntervalSince(moved) > 1 { pace() }
    }

    private func pace() {
        let wait = !panes.contains(where: isColored) ? 0.5 : Date().timeIntervalSince(moved) > 1 ? 0.1 : 1.0 / 60
        guard tracker?.timeInterval != wait else { return }
        tracker?.invalidate()
        tracker = Timer(timeInterval: wait, repeats: true) { [weak self] _ in self?.look() }
        RunLoop.main.add(tracker!, forMode: .common)
    }

    // MARK: start at login

    var startsAtLogin: Bool {
        get { SMAppService.mainApp.status == .enabled }
        set {
            do {
                if newValue { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
                problem = nil
            } catch { problem = error.localizedDescription }
            objectWillChange.send()
        }
    }

    func reset() {
        var s = Settings()
        s.enabled = settings.enabled
        colored = []
        settings = s
    }
}
