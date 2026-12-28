import Foundation

/// The same modes as Linux, read from core/modes.json. The math is in docs/COLOR.md.
public struct Mode: Codable, Equatable {
    public var about: String
    public var paper: String
    public var ink: String
    public var saturation: Double
    public var texture: Double

    public static let order = ["paper", "matte", "eink", "sunset", "amber", "ember", "red"]

    public static func load(_ url: URL) throws -> [String: Mode] {
        try JSONDecoder().decode([String: Mode].self, from: Data(contentsOf: url))
    }
}

public func rgb(_ hex: String) -> [Double] {
    let v = UInt32(hex.dropFirst(), radix: 16) ?? 0
    return [16, 8, 0].map { Double((v >> $0) & 255) / 255 }
}

/// A mode with its numbers resolved, so two can be mixed during a fade.
public struct Look: Equatable {
    public var paper: [Double]
    public var ink: [Double]
    public var saturation: Double
    public var texture: Double

    public init(_ m: Mode) {
        paper = rgb(m.paper); ink = rgb(m.ink); saturation = m.saturation; texture = m.texture
    }

    public func mixed(with o: Look, _ t: Double) -> Look {
        var r = self
        r.paper = zip(paper, o.paper).map { $0 + ($1 - $0) * t }
        r.ink = zip(ink, o.ink).map { $0 + ($1 - $0) * t }
        r.saturation += (o.saturation - saturation) * t
        r.texture += (o.texture - texture) * t
        return r
    }

    /// Color matrix, 4 rows of (r, g, b, a, offset): gray, invert, saturation, page, brightness.
    public func matrix(invert: Bool, brightness: Double) -> [Float] {
        let luma = [0.2126, 0.7152, 0.0722]
        var out: [Float] = []
        for i in 0..<3 {
            // v = gray + saturation * (channel - gray), and inverting maps v to v + 1 - 2 * gray.
            let span = (paper[i] - ink[i]) * brightness
            let gray = 1 - saturation - (invert ? 2 : 0)
            for j in 0..<3 { out.append(Float(span * (gray * luma[j] + (i == j ? saturation : 0)))) }
            out.append(0)
            out.append(Float(ink[i] * brightness + (invert ? span : 0)))
        }
        return out + [0, 0, 0, 1, 0]
    }
}

public struct Entry: Codable, Equatable, Hashable {
    public var at: Int  // minutes since midnight
    public var mode: String
    public init(at: Int, mode: String) { self.at = at; self.mode = mode }
}

/// Everything the user can change.
public struct Settings: Codable, Equatable {
    public var enabled = false
    public var mode = "paper"
    public var auto = true
    public var schedule = [Entry(at: 420, mode: "paper"), Entry(at: 1080, mode: "amber"), Entry(at: 1320, mode: "ember")]
    public var fadeMinutes = 30
    /// nil means the mode's own amount.
    public var texture: Double?
    public var brightness = 1.0
    public var invert = false
    /// Bundle ids of apps kept in color.
    public var colorApps: [String] = []

    public init() {}

    public func current(_ modes: [String: Mode], minute: Int) -> (name: String, look: Look)? {
        let plan = schedule.filter { modes[$0.mode] != nil }.sorted { $0.at < $1.at }
        guard auto, !plan.isEmpty else {
            let name = modes[mode] == nil ? "paper" : mode
            return modes[name].map { (name, Look($0)) }
        }
        // Before the first entry we are still in yesterday's last one.
        let i = plan.lastIndex { $0.at <= minute } ?? plan.count - 1
        let now = plan[i], before = plan[(i + plan.count - 1) % plan.count]
        let since = (minute + 1440 - now.at) % 1440
        let to = Look(modes[now.mode]!)
        if since >= fadeMinutes { return (now.mode, to) }
        return (now.mode, Look(modes[before.mode]!).mixed(with: to, Double(since + 1) / Double(fadeMinutes + 1)))
    }
}
