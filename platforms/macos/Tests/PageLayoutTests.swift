// v0.1.2: where the places are in a wide window, the top bar's search and the window's buttons in it,
// and Home's Compact layout (ADR-0050).

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

final class PlacesLayoutTests: XCTestCase {
    func testAWideWindowHasItsPlacesWhereThePersonChose() {
        let choices: [(NavigationOption, ShellLayout.Places)] = [(.sidebar, .sidebar), (.topBar, .topBar), (.rail, .rail)]
        for (navigation, places) in choices {
            XCTAssertEqual(ShellLayout(width: 761, navigation: navigation).places, places)
            XCTAssertEqual(ShellLayout(width: 760, navigation: navigation).places, .tabs,
                           "a narrow window has the phone tabs, whatever was chosen")
        }
        XCTAssertFalse(ShellLayout(width: 1180, navigation: .rail).showsSidebar)
        XCTAssertTrue(ShellLayout(width: 1180, navigation: .topBar).showsPlayerBar, "the player stays where it is")
    }

    func testTheTopBarsPlacesAreThePanelsWithoutSearch() {
        XCTAssertEqual(SidebarItem.barPlaces(for: .luminous),
                       [.home, .forYou, .albums, .artists, .songs, .playlists, .favorites, .downloads, .sources])
        var state = LookState.luminous
        state.version = 1
        state.customized = true
        state.sidebar = [.sources, .songs, .home]
        let look = LookStyle(state: state)
        XCTAssertEqual(SidebarItem.barPlaces(for: look), [.sources, .songs, .home, .forYou, .downloads],
                       "the look's order, as in the panel")
    }

    func testTheBarsFieldStandsForSearchWhileTheLookKeepsIt() {
        XCTAssertTrue(ShellLayout(width: 1180, navigation: .topBar).searchInBar(for: .luminous))
        XCTAssertFalse(ShellLayout(width: 700, navigation: .topBar).searchInBar(for: .luminous), "the tabs have Search")
        XCTAssertFalse(ShellLayout(width: 1180, navigation: .sidebar).searchInBar(for: .luminous))
        XCTAssertFalse(ShellLayout(width: 1180, navigation: .rail).searchInBar(for: .luminous))
        var state = LookState.luminous
        state.version = 1
        state.customized = true
        state.sidebar = [.home, .albums]
        XCTAssertFalse(ShellLayout(width: 1180, navigation: .topBar).searchInBar(for: LookStyle(state: state)))
    }

    /// The panel is 52 pt lower than its window: the title bar's 28 pt and two margins.
    func testRowsGetLowerBeforeThePlacesScroll() {
        func rows(_ window: CGFloat) -> CGFloat { ShellLayout.rowHeight(rows: 12, other: 153, height: window - 52) }
        XCTAssertEqual(rows(760), 42, "the window the app opens with")
        XCTAssertEqual(rows(684), 39)
        XCTAssertLessThanOrEqual(153 + 12 * rows(684), 684 - 52, "every place shows")
        XCTAssertEqual(rows(628), 35, "the lowest window")
        XCTAssertLessThanOrEqual(153 + 12 * rows(628), 628 - 52)
        XCTAssertEqual(rows(500), 35, "from here the list would scroll")
        XCTAssertEqual(rows(2000), 42)
        XCTAssertEqual(ShellLayout.rowHeight(rows: 0, other: 0, height: 100), 42)
    }

    func testTheRailTakesTheLargestCirclesThatAllFit() {
        func circle(_ window: CGFloat) -> CircleSize { ShellLayout.railCircle(rows: 12, other: 139, height: window - 52) }
        XCTAssertEqual(circle(760), .large)
        XCTAssertEqual(circle(684), .bar)
        XCTAssertEqual(circle(640), .page)
        XCTAssertEqual(circle(600), .page, "from here the list scrolls")
    }

    func testMessagesStandInTheMiddleOfThePagesAndUnderABar() {
        func place(_ places: ShellLayout.Places, nowPlaying: Bool = false) -> ShellLayout.MessagePlace {
            ShellLayout.messages(over: places, nowPlaying: nowPlaying)
        }
        XCTAssertEqual(place(.sidebar), ShellLayout.MessagePlace(leading: 248))
        XCTAssertEqual(place(.rail), ShellLayout.MessagePlace(leading: 80))
        XCTAssertEqual(place(.tabs), ShellLayout.MessagePlace())
        let bar = place(.topBar)
        XCTAssertEqual(28 + bar.top, ShellLayout.margin + ShellLayout.topBarHeight)
        XCTAssertEqual(bar.leading, 0)
        // Now Playing covers the panel and the bar: under its own buttons, which stand 47 to 87 pt from the top.
        for places in [ShellLayout.Places.sidebar, .rail, .topBar, .tabs] {
            XCTAssertEqual(place(places, nowPlaying: true), ShellLayout.MessagePlace(top: 59))
        }
    }
}

@MainActor
final class SearchInTheBarTests: XCTestCase {
    func testTheKeyForSearchLeavesThePageUntilSomethingIsTyped() {
        let router = Router()
        router.select(.albums)
        router.searchInBar = true
        router.focusSearch()
        XCTAssertEqual(router.selection, .albums)
        XCTAssertEqual(router.searchFocusRequest, 1)
        XCTAssertTrue(router.takeSearchFocus())
        XCTAssertFalse(router.takeSearchFocus(), "the focus is taken once")
        router.openSearch()
        XCTAssertEqual(router.selection, .search)
    }

    func testTheKeyForSearchOpensItsPageInTheOtherLayouts() {
        let router = Router()
        router.focusSearch()
        XCTAssertEqual(router.selection, .search)
    }

    func testEscGoesBackToWhereSearchWasOpenedFrom() {
        let router = Router()
        router.searchInBar = true
        router.select(.playlists)
        router.open(.playlist(3))
        router.openSearch()
        XCTAssertEqual(router.path, [], "Search shows its own page")
        router.open(.playlist(9))
        router.openSearch()
        XCTAssertEqual(router.path, [], "typing shows the results again")
        XCTAssertTrue(router.leaveSearch())
        XCTAssertEqual(router.selection, .playlists)
        XCTAssertEqual(router.path, [.playlist(3)], "with the page that was open there")
        XCTAssertFalse(router.leaveSearch(), "Search is not shown")
    }

    func testAPlaceChosenMeanwhileIsNotLeftForAnOldOne() {
        let router = Router()
        router.searchInBar = true
        router.select(.songs)
        router.openSearch()
        router.show(.home)
        router.select(.search)
        XCTAssertTrue(router.leaveSearch())
        XCTAssertEqual(router.selection, .home, "Search opened by itself goes back to Home")
    }
}

final class CompactGridTests: XCTestCase {
    func testAsManyColumnsAsFitAtLeast260PointsWide() {
        XCTAssertEqual(CompactGrid(width: 300, count: 12).columns, 1)
        XCTAssertEqual(CompactGrid(width: 260 * 2 + 11, count: 12).columns, 1)
        XCTAssertEqual(CompactGrid(width: 260 * 2 + 12, count: 12).columns, 2)
        XCTAssertEqual(CompactGrid(width: 1020, count: 12).columns, 3, "Home at its widest")
        XCTAssertEqual(CompactGrid(width: 100, count: 12).columns, 1, "never none")
    }

    func testAtMostFourRowsFilledColumnByColumn() {
        let full = CompactGrid(width: 1020, count: 12)
        XCTAssertEqual(full.rows, 4)
        XCTAssertEqual(full.shown, 12)
        XCTAssertEqual((0..<3).map(full.entries), [0..<4, 4..<8, 8..<12])
        let narrow = CompactGrid(width: 300, count: 12)
        XCTAssertEqual(narrow.shown, 4, "one glance high")
        XCTAssertEqual(narrow.entries(in: 0), 0..<4)
        let ten = CompactGrid(width: 1020, count: 10)
        XCTAssertEqual((0..<3).map(ten.entries), [0..<4, 4..<8, 8..<10])
    }

    func testAFewEntriesStandSideBySide() {
        let five = CompactGrid(width: 1020, count: 5)
        XCTAssertEqual(five.rows, 2)
        XCTAssertEqual((0..<3).map(five.entries), [0..<2, 2..<4, 4..<5])
        let two = CompactGrid(width: 1020, count: 2)
        XCTAssertEqual(two.columns, 3, "the columns keep their width")
        XCTAssertEqual((0..<3).map(two.entries), [0..<1, 1..<2, 2..<2])
        XCTAssertEqual(CompactGrid(width: 1020, count: 0).shown, 0)
    }
}

final class TitleBarDoubleClickTests: XCTestCase {
    func testItFollowsTheSystemsChoice() {
        XCTAssertEqual(TitleBarDoubleClick(setting: nil), .zoom)
        XCTAssertEqual(TitleBarDoubleClick(setting: "Maximize"), .zoom)
        XCTAssertEqual(TitleBarDoubleClick(setting: "Fill"), .zoom)
        XCTAssertEqual(TitleBarDoubleClick(setting: "Minimize"), .minimize)
        XCTAssertEqual(TitleBarDoubleClick(setting: "None"), .nothing)
    }
}

/// The window's three buttons in the top bar, in a window made as the app's.
@MainActor
final class TitleBarButtonsTests: XCTestCase {
    private func makeWindow() -> NSWindow {
        let window = NSWindow(contentRect: CGRect(x: 60, y: 60, width: 900, height: 640),
                              styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
                              backing: .buffered, defer: false)
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.isReleasedWhenClosed = false
        return window
    }

    /// The middle of a button, from the window's top left.
    private func middle(of button: NSButton, in window: NSWindow) -> CGPoint {
        let frame = button.convert(button.bounds, to: nil)
        return CGPoint(x: frame.midX, y: window.frame.height - frame.midY)
    }

    func testTheButtonsStandInTheMiddleOfTheirRoomAndGoBackAfterwards() throws {
        let window = makeWindow()
        defer { window.close() }
        let content = NSView(frame: CGRect(x: 0, y: 0, width: 900, height: 640))
        window.contentView = content
        window.orderFrontRegardless()
        let title = try XCTUnwrap(TitleBarButtons(window))
        let system = title.places
        let safeArea = content.safeAreaInsets.top

        // The room as the bar has it: 20 pt from its start, on its whole height.
        let room = WindowButtonsRoom.RoomView(frame: CGRect(x: 32, y: 640 - 68, width: 54, height: 56))
        room.autoresizingMask = [.minYMargin]
        room.depth = 68
        content.addSubview(room)
        room.holds = true
        room.place()
        XCTAssertEqual(title.buttons[0].convert(title.buttons[0].bounds, to: nil).minX, 32, accuracy: 0.5)
        for button in title.buttons {
            XCTAssertEqual(middle(of: button, in: window).y, 40, accuracy: 0.5, "centred in the bar's 56 pt")
        }

        // AppKit lays the title bar out again as the window changes size; they stay.
        window.setContentSize(CGSize(width: 1000, height: 700))
        window.contentView?.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.2))
        for button in title.buttons {
            XCTAssertEqual(middle(of: button, in: window).y, 40, accuracy: 0.5, "after a resize")
        }

        // A click in the bar reaches the content, and one on a button the button.
        let frame = try XCTUnwrap(content.superview)
        let inBar = frame.hitTest(CGPoint(x: 500, y: window.frame.height - 40))
        XCTAssertTrue(inBar?.isDescendant(of: content) == true, "a click in the bar goes to \(String(describing: inBar))")
        let close = middle(of: title.buttons[0], in: window)
        let onClose = frame.hitTest(CGPoint(x: close.x, y: window.frame.height - close.y))
        XCTAssertTrue(onClose === title.buttons[0], "a click on the close button goes to \(String(describing: onClose))")
        print("[title bar] safe area \(safeArea) → \(content.safeAreaInsets.top), layout rect \(window.contentLayoutRect)")

        room.removeFromSuperview()
        XCTAssertEqual(title.places, system, "the system's places come back")
    }

    /// The real bar, as Now Playing opens over it and closes.
    func testNowPlayingHasTheButtonsAtTheSystemsPlaces() async throws {
        let model = AppModel(client: FakeCoreClient())
        model.start()
        let window = makeWindow()
        defer {
            window.close()
            model.shutdown()
        }
        let system = try XCTUnwrap(TitleBarButtons(window)).places
        let bar = VStack(spacing: 0) {
            TopBar()
                .padding([.leading, .top, .trailing], ShellLayout.margin)
            Spacer(minLength: 0)
        }
        window.contentView = NSHostingView(rootView: bar.ignoresSafeArea().stores(model))
        window.setContentSize(CGSize(width: 900, height: 640))
        window.orderFrontRegardless()
        func inBar() -> Bool {
            TitleBarButtons(window).map { abs(middle(of: $0.buttons[0], in: window).y - 40) < 1 } ?? false
        }
        await eventually { inBar() }
        model.router.showNowPlaying(true, reduceMotion: true)
        await eventually { TitleBarButtons(window)?.places == system }
        model.router.showNowPlaying(false, reduceMotion: true)
        await eventually { inBar() }
    }

    func testTheSystemsPlacesComeBackWhateverHappenedInTheBar() throws {
        let window = makeWindow()
        defer { window.close() }
        let content = NSView(frame: CGRect(x: 0, y: 0, width: 900, height: 640))
        window.contentView = content
        window.orderFrontRegardless()
        let system = try XCTUnwrap(TitleBarButtons(window)).places
        func makeRoom() -> WindowButtonsRoom.RoomView {
            let room = WindowButtonsRoom.RoomView(frame: CGRect(x: 32, y: 640 - 68, width: 54, height: 56))
            room.autoresizingMask = [.minYMargin]
            room.depth = 68
            content.addSubview(room)
            room.holds = true
            room.place()
            return room
        }
        let first = makeRoom()
        // The bar is made anew: its room is there before the old one goes.
        let second = makeRoom()
        first.removeFromSuperview()
        second.place()
        XCTAssertEqual(middle(of: try XCTUnwrap(TitleBarButtons(window)).buttons[0], in: window).y, 40, accuracy: 0.5)
        // Another page has another title, for which AppKit may make its strip anew.
        window.title = "Settings"
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.2))
        // Now Playing covers the bar.
        second.holds = false
        XCTAssertEqual(try XCTUnwrap(TitleBarButtons(window)).places, system)
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.2))
        XCTAssertEqual(try XCTUnwrap(TitleBarButtons(window)).places, system, "and they stay there")
    }
}
