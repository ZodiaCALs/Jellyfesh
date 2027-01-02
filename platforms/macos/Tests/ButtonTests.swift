// The sizes of the app's buttons (docs/macos.md, "Buttons"), and where the parts of Now Playing's top
// bar and the ends of a scrolling list go.

import CoreGraphics
import XCTest
@testable import Jellyfesh

final class ButtonTests: XCTestCase {
    func testButtonsThatStandSideBySideAreAsHighAsEachOther() {
        XCTAssertEqual(CircleSize.page.side, PillSize.regular.height, "Refresh and More beside Play and Shuffle")
        XCTAssertEqual(SegmentSize.regular.track, PillSize.regular.height, "a settings card's segments and pills")
        XCTAssertEqual(SegmentSize.small.track, PillSize.small.height, "and the lyrics' menu's")
        XCTAssertEqual(CircleSize.bar.side, PillSize.bar.height, "Now Playing's top bar: Library and the tools")
        XCTAssertEqual(SegmentSize.bar.track, PillSize.bar.height, "and its views control")
        XCTAssertEqual(CircleSize.small.side, PillSize.small.height, "in a notice")
    }

    func testASegmentedControlsThumbIsAsFarFromItsTrackAllRound() {
        for size in SegmentSize.allCases {
            XCTAssertEqual(size.track - size.thumb, 2 * SegmentSize.inset, "above and below, as at the sides")
        }
    }

    func testTheSizesTheOtherAppsMatch() {
        XCTAssertEqual(PillSize.allCases.map(\.height), [36, 28, 40])
        XCTAssertEqual(PillSize.allCases.map(\.padding), [18, 12, 18])
        XCTAssertEqual(PillSize.allCases.map(\.text), [13, 12, 13])
        XCTAssertEqual(CircleSize.allCases.map(\.side), [44, 40, 36, 32, 28])
        XCTAssertEqual(CircleSize.allCases.map(\.glyph), [18, 16, 15, 13, 13])
        XCTAssertEqual(SegmentSize.allCases.map(\.track), [36, 28, 40])
    }

    func testTheViewsControlStaysInTheMiddleWhileItFits() {
        // Library 100 pt and one round button of 40 pt: the control is in the window's middle, not
        // between the two.
        XCTAssertEqual(LuminousGeometry.barMiddle(width: 1000, leading: 100, middle: 260, trailing: 40, spacing: 8), 370)
        XCTAssertEqual(LuminousGeometry.barMiddle(width: 1000, leading: 100, middle: 260, trailing: 136, spacing: 8), 370)
    }

    func testTheViewsControlMovesAsideForTheButtonsAtTheEnds() {
        // The smallest window (600 pt less the bar's 28 pt margins), a song with a translation and
        // comments: the control keeps 8 pt from the buttons it would lie under.
        let start = LuminousGeometry.barMiddle(width: 544, leading: 100, middle: 280, trailing: 136, spacing: 8)
        XCTAssertEqual(start, 544 - 136 - 8 - 280)
        XCTAssertGreaterThanOrEqual(start, 100 + 8)
        XCTAssertEqual(LuminousGeometry.barMiddle(width: 544, leading: 180, middle: 200, trailing: 40, spacing: 8), 188,
                       "and from the way back")
        XCTAssertEqual(LuminousGeometry.barMiddle(width: 400, leading: 100, middle: 280, trailing: 100, spacing: 8), 60,
                       "with no room at all, as far over the one end as over the other")
    }

    func testAListFadesOnlyWhereThereIsMoreOfIt() {
        XCTAssertEqual(ListOverflow(rows: CGRect(x: 0, y: 0, width: 212, height: 400), height: 470), ListOverflow(),
                       "all of it shows")
        XCTAssertEqual(ListOverflow(rows: CGRect(x: 0, y: 0, width: 212, height: 470.4), height: 470), ListOverflow(),
                       "a rounded height is no more of it")
        let atTop = ListOverflow(rows: CGRect(x: 0, y: 0, width: 212, height: 512), height: 470)
        XCTAssertFalse(atTop.above)
        XCTAssertTrue(atTop.below)
        let between = ListOverflow(rows: CGRect(x: 0, y: -20, width: 212, height: 512), height: 470)
        XCTAssertTrue(between.above && between.below)
        let atEnd = ListOverflow(rows: CGRect(x: 0, y: -42, width: 212, height: 512), height: 470)
        XCTAssertTrue(atEnd.above)
        XCTAssertFalse(atEnd.below)
        // The pill tabs in a narrow window, from side to side.
        let lastTab = ListOverflow(from: -96, to: 536, length: 536)
        XCTAssertTrue(lastTab.above)
        XCTAssertFalse(lastTab.below)
    }
}
