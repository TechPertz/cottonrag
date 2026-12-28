import CoreGraphics
import XCTest

@testable import CottonragCore

final class CoreTests: XCTestCase {
    let modes = try! Mode.load(
        URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../core/modes.json"))

    func apply(_ m: [Float], _ c: [Double]) -> [Double] {
        var out: [Double] = []
        for r in 0..<3 {
            var v = Double(m[r * 5 + 4])
            for k in 0..<3 { v += Double(m[r * 5 + k]) * c[k] }
            out.append(v)
        }
        return out
    }

    func testEveryModeInOrderLoads() { XCTAssertEqual(Set(modes.keys), Set(Mode.order)) }

    func testWhiteIsPaperAndBlackIsInk() {
        for (name, mode) in modes {
            let l = Look(mode), m = l.matrix(invert: false, brightness: 1), i = l.matrix(invert: true, brightness: 0.5)
            for k in 0..<3 {
                XCTAssertEqual(apply(m, [1, 1, 1])[k], l.paper[k], accuracy: 1e-4, name)
                XCTAssertEqual(apply(m, [0, 0, 0])[k], l.ink[k], accuracy: 1e-4, name)
                XCTAssertEqual(apply(i, [1, 1, 1])[k], l.ink[k] / 2, accuracy: 1e-4, name)
                XCTAssertEqual(apply(i, [0, 0, 0])[k], l.paper[k] / 2, accuracy: 1e-4, name)
            }
        }
    }

    func testScheduleWrapsMidnightAndFades() {
        let s = Settings()
        XCTAssertEqual(s.current(modes, minute: 180)!.name, "ember")
        XCTAssertEqual(s.current(modes, minute: 720)!.look, Look(modes["paper"]!))
        let mid = s.current(modes, minute: 1095)!
        XCTAssertEqual(mid.name, "amber")
        XCTAssertLessThan(mid.look.paper[2], Look(modes["paper"]!).paper[2])
        XCTAssertGreaterThan(mid.look.paper[2], Look(modes["amber"]!).paper[2])
    }

    func testScheduleWithUnknownModesFallsBack() {
        var s = Settings()
        s.schedule = [Entry(at: 0, mode: "gone")]
        XCTAssertEqual(s.current(modes, minute: 5)!.name, "paper")
    }

    func testGrainIsCenteredAndSeamless() {
        let n = 256, t = cottonTile(side: n, pitch: 0.1)
        XCTAssertEqual(Double(t.reduce(0, +)) / Double(n * n), 0, accuracy: 0.03)
        func step(_ a: Int, _ b: Int) -> Float {
            var sum: Float = 0
            for y in 0..<n { sum += abs(t[y * n + a] - t[y * n + b]) }
            return sum / Float(n)
        }
        XCTAssertLessThan(step(n - 1, 0), step(n / 2, n / 2 + 1) * 1.5)
    }

    func testCoveringWindowsStayFiltered() {
        let screen = CGRect(x: 0, y: 0, width: 1000, height: 800)
        let below = Pane(frame: CGRect(x: 0, y: 0, width: 900, height: 700), color: false)
        let video = Pane(frame: CGRect(x: 100, y: 100, width: 400, height: 300), color: true)
        let above = Pane(frame: CGRect(x: 300, y: 200, width: 400, height: 300), color: false)
        XCTAssertNil(filteredArea(screen: screen, panes: [below, above], radius: 10))
        let a = filteredArea(screen: screen, panes: [below, video, above], radius: 10)!
        XCTAssertFalse(a.contains(CGPoint(x: 200, y: 150)))
        XCTAssertTrue(a.contains(CGPoint(x: 400, y: 300)))
        XCTAssertTrue(a.contains(CGPoint(x: 950, y: 750)))
    }
}
