import CoreGraphics

public struct Pane: Equatable {
    public var frame: CGRect
    public var color: Bool
    public init(frame: CGRect, color: Bool) { self.frame = frame; self.color = color }
}

/// The part of `screen` to filter: everything, minus windows in color, plus whatever covers them.
/// `panes` run bottom to top. Nil means no window is in color, so no mask is needed.
public func filteredArea(screen: CGRect, panes: [Pane], radius: CGFloat) -> CGPath? {
    guard let first = panes.firstIndex(where: { $0.color && $0.frame.intersects(screen) }) else { return nil }
    var area = CGPath(rect: screen, transform: nil)
    for p in panes[first...] where p.frame.intersects(screen) {
        let r = min(radius, p.frame.width / 2, p.frame.height / 2)
        // A window filling the screen has square corners.
        let full = p.frame.contains(screen)
        let shape = CGPath(roundedRect: p.frame, cornerWidth: full ? 0 : r, cornerHeight: full ? 0 : r, transform: nil)
        area = p.color ? area.subtracting(shape) : area.union(shape)
    }
    return area
}
