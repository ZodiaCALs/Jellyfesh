// The mini player's window as the core works it out, in AppKit's coordinates
// (CoreClient/MiniWindowGeometry.swift). The core counts y downwards from the top, so every place here
// says that a rectangle was turned over on the way in and on the way out.

import XCTest
@testable import Jellyfesh

final class MiniWindowTests: XCTestCase {
    /// A display with a menu bar of 25 and a Dock of 70 at its bottom.
    private let main = DisplayArea(frame: CGRect(x: 0, y: 0, width: 1440, height: 900),
                                   visibleFrame: CGRect(x: 0, y: 70, width: 1440, height: 805))
    /// A larger one on its right, whose top is 100 lower.
    private let side = DisplayArea(frame: CGRect(x: 1440, y: -280, width: 1920, height: 1080),
                                   visibleFrame: CGRect(x: 1440, y: -280, width: 1920, height: 1055))
    private let card = CGSize(width: 340, height: 122)

    func testTheStandInIsTheCoresDefaultWindow() {
        let standard = MiniWindowSpec.standard
        XCTAssertEqual(MiniWindowGeometry.sized(standard, to: standard.size), standard)
        XCTAssertEqual(standard.size, CGSize(width: Int(MiniPlayerOptions.defaults.width),
                                             height: Int(MiniPlayerOptions.defaults.height)))
    }

    func testEveryLayoutAndShapeCrossesToTheCoreAndBack() {
        for layout in MiniPlayerLayoutOption.allCases {
            for shape in MiniPlayerShapeOption.allCases {
                var window = MiniWindowSpec.standard
                window.layout = layout
                window.shape = shape
                window.lyricsLine = false
                window.hideAtEdge = true
                let made = MiniWindowGeometry.sized(window, to: CGSize(width: 400, height: 400))
                XCTAssertEqual(made.layout, layout)
                XCTAssertEqual(made.shape, shape)
                XCTAssertFalse(made.lyrics)
                XCTAssertTrue(made.hideAtEdge)
                XCTAssertEqual(made.limits.square, layout == .cover)
                XCTAssertEqual(made.progress, layout == .cover && shape == .capsule ? .ring : .line)
                XCTAssertEqual(MiniWindowGeometry.sized(made, to: made.size), made, "\(layout), \(shape)")
            }
        }
    }

    func testAWindowIsDraggedWithinItsLimits() {
        let window = MiniWindowSpec.standard
        XCTAssertEqual(MiniWindowGeometry.sized(window, to: CGSize(width: 100, height: 40)).size,
                       CGSize(width: window.limits.minWidth, height: window.limits.minHeight))
        XCTAssertEqual(MiniWindowGeometry.sized(window, to: CGSize(width: 4_000, height: 4_000)).size,
                       CGSize(width: window.limits.maxWidth, height: window.limits.maxHeight))
    }

    func testItOpensInTheTopCornerAtTheEnd() {
        XCTAssertEqual(MiniWindowGeometry.firstPlace(card, on: main), CGRect(x: 1076, y: 729, width: 340, height: 122))
        XCTAssertEqual(MiniWindowGeometry.firstPlace(card, on: side), CGRect(x: 2996, y: 629, width: 340, height: 122))
    }

    func testItGrowsIntoTheScreen() {
        let large = CGSize(width: 424, height: 152)
        XCTAssertEqual(MiniWindowGeometry.resized(CGRect(x: 1076, y: 729, width: 340, height: 122), to: large,
                                                  displays: [main, side]),
                       CGRect(x: 992, y: 699, width: 424, height: 152), "its top and its right side stay")
        XCTAssertEqual(MiniWindowGeometry.resized(CGRect(x: 24, y: 94, width: 340, height: 122), to: large,
                                                  displays: [main, side]),
                       CGRect(x: 24, y: 94, width: 424, height: 152), "its bottom and its left side stay")
    }

    func testDroppedAtAnEdgeItHidesThere() throws {
        let left = try XCTUnwrap(MiniWindowGeometry.dock(CGRect(origin: CGPoint(x: 3, y: 400), size: card),
                                                         displays: [main, side]))
        XCTAssertEqual(left.edge, .left)
        XCTAssertEqual(left.shown, CGRect(x: 8, y: 400, width: 340, height: 122))
        XCTAssertEqual(left.hidden, CGRect(x: -340, y: 400, width: 340, height: 122))
        XCTAssertEqual(left.tab, CGRect(x: 0, y: 425, width: 12, height: 72))

        let atTheRight = CGRect(origin: CGPoint(x: 1100, y: 400), size: card)
        let right = try XCTUnwrap(MiniWindowGeometry.dock(atTheRight, displays: [main]))
        XCTAssertEqual(right.edge, .right)
        XCTAssertEqual(right.shown.maxX, 1432)
        XCTAssertEqual(right.hidden.minX, 1440)
        XCTAssertEqual(right.tab.maxX, 1440)
        XCTAssertNil(MiniWindowGeometry.dock(atTheRight, displays: [main, side]), "the other display goes on there")
    }

    func testNoEdgeWithSomethingOfTheDesktopsOwnHidesIt() {
        for origin in [CGPoint(x: 500, y: 753), CGPoint(x: 500, y: 70), CGPoint(x: 500, y: 400)] {
            XCTAssertNil(MiniWindowGeometry.dock(CGRect(origin: origin, size: card), displays: [main]), "\(origin)")
        }
        // A display whose menu bar hides itself has nothing at its top.
        let bare = DisplayArea(frame: main.frame, visibleFrame: CGRect(x: 0, y: 70, width: 1440, height: 830))
        let top = MiniWindowGeometry.dock(CGRect(origin: CGPoint(x: 500, y: 774), size: card), displays: [bare])
        XCTAssertEqual(top?.edge, .top)
        XCTAssertEqual(top?.shown.maxY, 892)
        XCTAssertEqual(top?.hidden.minY, 900)
        XCTAssertEqual(top?.tab, CGRect(x: 634, y: 888, width: 72, height: 12))
    }
}
