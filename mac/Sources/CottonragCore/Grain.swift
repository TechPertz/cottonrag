import Foundation

/// A seamless square of cotton grain, centered on 0, using the same recipe as core/paper.frag.
public func cottonTile(side n: Int, pitch: Double) -> [Float] {
    func hash(_ x: Int, _ y: Int) -> Double {
        var h = UInt32(truncatingIfNeeded: x) &* 0x9E37_79B1 ^ UInt32(truncatingIfNeeded: y) &* 0x85EB_CA77
        h = (h ^ (h >> 15)) &* 0x2C1B_3C6D
        h = (h ^ (h >> 12)) &* 0x297A_2D39
        return Double((h ^ (h >> 15)) >> 8) / 16_777_215
    }
    func noise(_ x: Double, _ y: Double) -> Double {
        let ix = Int(x.rounded(.down)), iy = Int(y.rounded(.down))
        var fx = x - Double(ix), fy = y - Double(iy)
        fx = fx * fx * (3 - 2 * fx); fy = fy * fy * (3 - 2 * fy)
        let a = hash(ix, iy) + (hash(ix + 1, iy) - hash(ix, iy)) * fx
        let b = hash(ix, iy + 1) + (hash(ix + 1, iy + 1) - hash(ix, iy + 1)) * fx
        return a + (b - a) * fy - 0.5
    }
    let tooth = max(0.28, 1.7 * pitch), w = max(0.22, 1.5 * pitch)
    func cotton(_ px: Int, _ py: Int) -> Double {
        let x = Double(px) * pitch, y = Double(py) * pitch
        return noise(x / tooth, y / tooth)
            + 0.4 * (noise((0.921 * x - 0.389 * y) / 1.5, (0.389 * x + 0.921 * y) / w)
                + noise((0.540 * x + 0.842 * y) / 1.2 + 91.7, (-0.842 * x + 0.540 * y) / w + 91.7))
    }
    // Crossfade the edges into what comes next, keeping the contrast even across the seam.
    let edge = n / 8
    func blend(_ i: Int) -> (Double, Double) {
        guard i < edge else { return (1, 0) }
        let t = (Double(i) + 0.5) / Double(edge), s = (t * t + (1 - t) * (1 - t)).squareRoot()
        return (t / s, (1 - t) / s)
    }
    var out = [Float](repeating: 0, count: n * n)
    out.withUnsafeMutableBufferPointer { p in
        let base = UncheckedPointer(p.baseAddress!)
        DispatchQueue.concurrentPerform(iterations: n) { y in
            let (ya, yb) = blend(y)
            for x in 0..<n {
                let (xa, xb) = blend(x)
                var v = xa * ya * cotton(x, y)
                if xb > 0 { v += xb * ya * cotton(x + n, y) }
                if yb > 0 { v += xa * yb * cotton(x, y + n) }
                if xb > 0, yb > 0 { v += xb * yb * cotton(x + n, y + n) }
                base.p[y * n + x] = Float(v)
            }
        }
    }
    return out
}

private struct UncheckedPointer: @unchecked Sendable {
    let p: UnsafeMutablePointer<Float>
    init(_ p: UnsafeMutablePointer<Float>) { self.p = p }
}
