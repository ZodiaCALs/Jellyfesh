// The mini player (ADR-0026 §4, ADR-0049): opening and closing it once each, on a stand-in for the panel;
// Keep on Top; opening when the main window closes while music plays; following the core's window and
// keeping a dragged size; when it hides at the screen's edge; which part of its outline is dragged; its
// menu; and the real panel, on displays and with a pointer of the tests' own.

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

/// The mini player's panel, as calls.
@MainActor
private final class FakeMiniPlayerHost: MiniPlayerHost {
    private(set) var calls: [String] = []

    func show() { calls.append("show") }
    func hide() { calls.append("hide") }
    func setKeepOnTop(_ keepOnTop: Bool) { calls.append(keepOnTop ? "on top" : "normal") }
    func setWindow(_ window: MiniWindowSpec) { calls.append("\(window.layout) \(Int(window.width))") }
    func pointerChanged() { calls.append("pointer") }
    func comeBack() { calls.append("back") }
    func showMenu() { calls.append("menu") }
}

@MainActor
final class MiniPlayerStoreTests: XCTestCase {
    func testTheButtonAndTheMenuOpenAndCloseItOnce() {
        let host = FakeMiniPlayerHost()
        let store = MiniPlayerStore()
        store.attach(host)
        XCTAssertEqual(host.calls, ["on top"], "Keep on Top is on by default")
        store.open()
        store.open()
        XCTAssertTrue(store.shown)
        store.toggle()
        XCTAssertFalse(store.shown)
        store.close()
        store.toggle()
        XCTAssertEqual(host.calls, ["on top", "show", "hide", "show"])
    }

    func testAWindowAttachedLateShowsWhatWasAsked() {
        let store = MiniPlayerStore()
        store.open()
        let host = FakeMiniPlayerHost()
        store.attach(host)
        XCTAssertEqual(host.calls, ["on top", "show"])
    }

    func testTheSettingsReachTheWindow() {
        let host = FakeMiniPlayerHost()
        let store = MiniPlayerStore()
        store.attach(host)
        store.apply(keepOnTop: false, opensWhenWindowCloses: true)
        store.apply(keepOnTop: false, opensWhenWindowCloses: true)
        XCTAssertEqual(host.calls, ["on top", "normal"], "each change once")
    }

    func testTheWindowFollowsTheCoresAndNotWhileItsEdgeIsDragged() {
        let host = FakeMiniPlayerHost()
        let store = MiniPlayerStore()
        store.attach(host)
        var kept: [CGSize] = []
        store.keepSize = { kept.append($0) }
        store.follow(.standard)
        XCTAssertEqual(host.calls, ["on top"], "as it is already")
        var bar = MiniWindowSpec.standard
        bar.layout = .bar
        bar = MiniWindowGeometry.sized(bar, to: CGSize(width: 400, height: 52))
        store.follow(bar)
        XCTAssertEqual(host.calls.last, "bar 400")

        // Wider than it can be: the nearest size it can have, with every part of it.
        let dragged = store.drag(to: CGSize(width: 4_000, height: 60))
        XCTAssertEqual(dragged.size, CGSize(width: bar.limits.maxWidth, height: 60))
        XCTAssertEqual(store.window, dragged)
        XCTAssertTrue(store.controlsShown)
        store.follow(bar)
        XCTAssertEqual(store.window, dragged, "the core's comes when the person has let go")
        store.endDrag()
        store.endDrag()
        XCTAssertEqual(kept, [dragged.size], "kept once")
        store.follow(dragged)
        XCTAssertEqual(host.calls, ["on top", "bar 400"], "the core answers with what is shown")
    }

    func testTheControlsShowForThePointerAndTheKeyboard() {
        let store = MiniPlayerStore()
        store.open()
        XCTAssertFalse(store.controlsShown)
        store.point(true)
        XCTAssertTrue(store.controlsShown)
        store.point(false)
        store.focus(true)
        XCTAssertTrue(store.controlsShown)
        store.close()
        XCTAssertFalse(store.controlsShown, "a closed window is not pointed at")
    }

    func testClosingTheWindowOpensItOnlyWhenAskedAndMusicPlays() {
        let store = MiniPlayerStore()
        store.mainWindowClosed(playing: true)
        XCTAssertFalse(store.shown, "Open When the Window Is Closed is off by default")
        store.apply(keepOnTop: true, opensWhenWindowCloses: true)
        store.mainWindowClosed(playing: false)
        XCTAssertFalse(store.shown, "not while nothing plays")
        store.mainWindowClosed(playing: true)
        XCTAssertTrue(store.shown)
    }
}

final class EdgeHidingTests: XCTestCase {
    private let hides = EdgeHiding.Due(step: .hide, afterMs: 600)
    private let showsNow = EdgeHiding.Due(step: .show, afterMs: 0)

    /// The person let go of the window at an edge.
    private func dropped() -> EdgeHiding {
        var hiding = EdgeHiding()
        hiding.dragged = true
        hiding.dragged = false
        hiding.put(docked: true, anew: false)
        return hiding
    }

    func testItHidesAWhileAfterThePointerLeft() {
        XCTAssertNil(EdgeHiding().due, "clear of the edges")
        var hiding = dropped()
        XCTAssertEqual(hiding.due, hides)
        hiding.pointed = true
        XCTAssertNil(hiding.due)
        hiding.pointed = false
        hiding.take(.hide)
        XCTAssertTrue(hiding.hidden)
        XCTAssertNil(hiding.due, "until its tab is pointed at")
    }

    func testNothingInUseHides() {
        let uses: [WritableKeyPath<EdgeHiding, Bool>] = [\.menuOpen, \.focused, \.dragged, \.pointed]
        for use in uses {
            var hiding = dropped()
            hiding[keyPath: use] = true
            XCTAssertNil(hiding.due)
            hiding[keyPath: use] = false
            XCTAssertEqual(hiding.due, hides)
        }
    }

    /// It opens at an edge, its new size pushes it to one, or its display is gone.
    func testWhereThePersonDidNotPutItItIsSeenFirst() {
        var hiding = EdgeHiding()
        hiding.put(docked: true, anew: true)
        XCTAssertNil(hiding.due, "nobody has been with it")
        hiding.pointed = true
        XCTAssertNil(hiding.due)
        hiding.pointed = false
        XCTAssertEqual(hiding.due, hides, "the pointer has left it")
        hiding.take(.hide)
        // The display it was hidden on goes, and it is put at the edge of another one.
        hiding.put(docked: true, anew: true)
        XCTAssertEqual(hiding.due, showsNow)
        hiding.take(.show)
        XCTAssertNil(hiding.due)
        // Put at another edge while the pointer is on it: the person has seen it.
        hiding.pointed = true
        hiding.put(docked: true, anew: true)
        hiding.pointed = false
        XCTAssertEqual(hiding.due, hides)
    }

    func testTheTabBringsItBack() {
        var hiding = dropped()
        hiding.take(.hide)
        hiding.pointed = true
        XCTAssertEqual(hiding.due, EdgeHiding.Due(step: .show, afterMs: 80))
        hiding.take(.show)
        XCTAssertFalse(hiding.hidden)
        XCTAssertEqual(hiding.due, hides, "the pointer was on the tab, and has to come to the window")
    }

    func testItComesBackAtOnceWhenItsEdgeGoesOrTheKeyboardComes() {
        var hiding = dropped()
        hiding.take(.hide)
        hiding.focused = true
        XCTAssertEqual(hiding.due, showsNow)
        hiding.focused = false
        XCTAssertNil(hiding.due)
        hiding.put(docked: false, anew: false)
        XCTAssertEqual(hiding.due, showsNow)
    }
}

final class MiniWindowEdgeTests: XCTestCase {
    private let card = CGSize(width: 340, height: 122)

    private func edge(_ x: CGFloat, _ y: CGFloat, radius: CGFloat = 16) -> MiniWindowEdge? {
        MiniWindowEdge.at(CGPoint(x: x, y: y), in: card, radius: radius)
    }

    func testTheOutlineIsTheEdgeAndTheInsideIsNot() {
        XCTAssertEqual(edge(2, 61), MiniWindowEdge(horizontal: -1, vertical: 0))
        XCTAssertEqual(edge(338, 61), MiniWindowEdge(horizontal: 1, vertical: 0))
        XCTAssertEqual(edge(170, 3), MiniWindowEdge(horizontal: 0, vertical: -1), "y upwards: the bottom")
        XCTAssertEqual(edge(170, 120), MiniWindowEdge(horizontal: 0, vertical: 1))
        XCTAssertNil(edge(170, 61))
        XCTAssertNil(edge(8, 61), "deeper than the edge")
        XCTAssertNil(edge(-3, 61))
    }

    func testACornerIsWhereItsOutlineIs() {
        XCTAssertEqual(edge(7, 7), MiniWindowEdge(horizontal: -1, vertical: -1))
        XCTAssertNil(edge(1, 1), "out of the rounded corner")
        XCTAssertEqual(edge(1, 1, radius: 0), MiniWindowEdge(horizontal: -1, vertical: -1), "in a square one")
        XCTAssertEqual(edge(335, 117), MiniWindowEdge(horizontal: 1, vertical: 1))
    }

    func testACirclesEdgeIsItsRim() {
        let size = CGSize(width: 224, height: 224)
        func at(_ degrees: CGFloat, inside: CGFloat) -> MiniWindowEdge? {
            let angle = degrees * .pi / 180
            let radius = 112 - inside
            return MiniWindowEdge.at(CGPoint(x: 112 + radius * cos(angle), y: 112 + radius * sin(angle)), in: size,
                                     radius: 112)
        }
        XCTAssertEqual(at(0, inside: 3), MiniWindowEdge(horizontal: 1, vertical: 0))
        XCTAssertEqual(at(45, inside: 3), MiniWindowEdge(horizontal: 1, vertical: 1))
        XCTAssertEqual(at(90, inside: 3), MiniWindowEdge(horizontal: 0, vertical: 1))
        XCTAssertEqual(at(200, inside: 3), MiniWindowEdge(horizontal: -1, vertical: 0))
        XCTAssertNil(at(45, inside: 9))
        XCTAssertNil(at(45, inside: -2))
    }

    func testTheSidesThatAreNotDraggedStay() {
        let start = CGRect(x: 100, y: 200, width: 340, height: 122)
        let corner = MiniWindowEdge(horizontal: -1, vertical: 1)
        let size = corner.size(from: start.size, moved: CGSize(width: -60, height: 20), square: false)
        XCTAssertEqual(size, CGSize(width: 400, height: 142))
        XCTAssertEqual(corner.frame(from: start, size: size), CGRect(x: 40, y: 200, width: 400, height: 142))
        let side = MiniWindowEdge(horizontal: 1, vertical: 0)
        XCTAssertEqual(side.size(from: start.size, moved: CGSize(width: 30, height: 50), square: false),
                       CGSize(width: 370, height: 122), "a side moves one way only")
    }

    func testASquareFollowsTheSideThatIsDragged() {
        let start = CGRect(x: 100, y: 200, width: 224, height: 224)
        let bottom = MiniWindowEdge(horizontal: 0, vertical: -1)
        let size = bottom.size(from: start.size, moved: CGSize(width: 5, height: -40), square: true)
        XCTAssertEqual(size, CGSize(width: 264, height: 264))
        XCTAssertEqual(bottom.frame(from: start, size: size), CGRect(x: 80, y: 160, width: 264, height: 264),
                       "its top stays, and its middle from side to side")
    }
}

@MainActor
final class MiniPlayerMenuTests: XCTestCase {
    private func makeMenu(pro: Bool = true, _ change: (inout MiniPlayerOptions) -> Void = { _ in })
        -> (NSMenu, AppModel, FakeCoreClient) {
        let client = FakeCoreClient()
        change(&client.state.settings.miniPlayer)
        client.state.pro.active = pro
        let model = AppModel(client: client)
        model.start()
        return (MiniPlayerMenu.make(for: model), model, client)
    }

    private func choose(_ item: NSMenuItem) {
        NSApplication.shared.sendAction(item.action!, to: item.target, from: item)
    }

    func testItHasTheSettingsAndTheChoicesInUseAreChecked() throws {
        let (menu, model, _) = makeMenu {
            $0.layout = .bar
            $0.shape = .capsule
            $0.keepOnTop = false
        }
        defer { model.shutdown() }
        XCTAssertEqual(menu.items.map(\.title), ["Layout", "Shape", "Size", "", "Keep on Top", "Show Lyrics Line",
                                                 "Hide at the Screen’s Edge", "", "Open Jellyfesh", "Close Mini Player"])
        func choices(_ index: Int) throws -> [String] {
            try XCTUnwrap(menu.items[index].submenu).items.map { ($0.state == .on ? "✓" : "") + $0.title }
        }
        XCTAssertEqual(try choices(0), ["Card", "Cover", "✓Bar"])
        XCTAssertEqual(try choices(1), ["Rounded", "Square", "✓Capsule"])
        XCTAssertEqual(try choices(2), ["Small", "✓Medium", "Large"], "Custom only once it was dragged")
        XCTAssertEqual(menu.items[4...6].map(\.state), [.off, .on, .on])
        XCTAssertNil(menu.items[6].badge)
    }

    func testAChoiceIsKeptAtOnce() throws {
        let (menu, model, client) = makeMenu { $0.size = .custom }
        defer { model.shutdown() }
        let sizes = try XCTUnwrap(menu.items[2].submenu).items
        XCTAssertEqual(sizes.map(\.title), ["Small", "Medium", "Large", "Custom"])
        XCTAssertEqual(sizes[3].state, .on)
        choose(sizes[2])
        choose(menu.items[4])
        var sent: [MiniPlayerOptions] = []
        for case .setSettings(let settings) in client.sent { sent.append(settings.miniPlayer) }
        XCTAssertEqual(sent.map(\.size), [.large, .large])
        XCTAssertEqual(sent.map(\.keepOnTop), [true, false])
    }

    func testWithoutProHidingOpensTheProSheet() {
        let (menu, model, client) = makeMenu(pro: false)
        defer { model.shutdown() }
        XCTAssertEqual(menu.items[6].state, .off, "off whatever the setting says")
        XCTAssertNotNil(menu.items[6].badge)
        choose(menu.items[6])
        XCTAssertTrue(model.pro.sheetShown)
        XCTAssertFalse(client.sent.contains { if case .setSettings = $0 { true } else { false } })
    }
}

/// The real panel, on a display of the tests' own: 900 × 700 at the computer's own origin.
@MainActor
final class MiniPlayerWindowTests: XCTestCase {
    private let display = DisplayArea(frame: CGRect(x: 0, y: 0, width: 900, height: 700),
                                      visibleFrame: CGRect(x: 0, y: 0, width: 900, height: 675))
    private var pointer = CGPoint(x: 450, y: 100)

    private func open(_ window: MiniWindowSpec = .standard) -> (MiniPlayerWindow, MiniPlayerStore, AppModel) {
        let model = AppModel(client: FakeCoreClient())
        let player = model.miniPlayer
        player.follow(window)
        let host = MiniPlayerWindow(player: player, content: { AnyView(MiniPlayerView().stores(model)) },
                                    tab: { AnyView(MiniPlayerTab().stores(model)) }, menu: { NSMenu() },
                                    movement: { Moves(movement: .calm) }, placeName: nil)
        host.displays = { [display] in [display] }
        host.pointer = { [unowned self] in self.pointer }
        player.attach(host)
        player.open()
        return (host, player, model)
    }

    private func close(_ host: MiniPlayerWindow, _ model: AppModel) {
        model.miniPlayer.close()
        host.panel?.close()
        host.tab?.close()
    }

    /// Presses the background at `from` and lets go at `to`.
    private func move(_ host: MiniPlayerWindow, from: CGPoint, to: CGPoint, edge: MiniWindowEdge? = nil) {
        pointer = from
        host.press(edge)
        pointer = CGPoint(x: (from.x + to.x) / 2, y: (from.y + to.y) / 2)
        host.dragged()
        pointer = to
        host.dragged()
        host.released()
    }

    private func hiding() -> MiniWindowSpec {
        var window = MiniWindowSpec.standard
        window.hideAtEdge = true
        return window
    }

    func testItOpensInTheTopCornerAndIsMovedByItsBackground() throws {
        let (host, player, model) = open()
        defer { close(host, model) }
        let panel = try XCTUnwrap(host.panel)
        XCTAssertEqual(panel.frame, CGRect(x: 900 - 24 - 340, y: 675 - 24 - 122, width: 340, height: 122))
        XCTAssertTrue(panel.isVisible)
        move(host, from: CGPoint(x: 600, y: 600), to: CGPoint(x: 500, y: 400))
        XCTAssertEqual(panel.frame.origin, CGPoint(x: 436, y: 329))
        // A click that hardly moves is none.
        move(host, from: CGPoint(x: 500, y: 400), to: CGPoint(x: 501, y: 401))
        XCTAssertEqual(panel.frame.origin, CGPoint(x: 436, y: 329))
        move(host, from: CGPoint(x: 500, y: 400), to: CGPoint(x: 500, y: 690))
        XCTAssertEqual(panel.frame.maxY, 675, "never under the menu bar")
        XCTAssertNil(host.dock, "it stays where it is put")
        XCTAssertFalse(player.resizing)
    }

    func testItsEdgeIsDraggedToASizeOfItsOwn() throws {
        let (host, player, model) = open()
        defer { close(host, model) }
        var kept: [CGSize] = []
        player.keepSize = { kept.append($0) }
        let panel = try XCTUnwrap(host.panel)
        let start = panel.frame
        move(host, from: CGPoint(x: start.minX, y: start.midY), to: CGPoint(x: start.minX - 60, y: start.midY + 9),
             edge: MiniWindowEdge(horizontal: -1, vertical: 0))
        XCTAssertEqual(panel.frame, CGRect(x: start.minX - 60, y: start.minY, width: 400, height: 122))
        XCTAssertEqual(player.window.size, panel.frame.size)
        XCTAssertEqual(kept, [CGSize(width: 400, height: 122)])

        // Another layout grows into the screen: the sides nearest to the screen's stay.
        var bar = MiniWindowSpec.standard
        bar.layout = .bar
        player.follow(MiniWindowGeometry.sized(bar, to: CGSize(width: 520, height: 64)))
        XCTAssertEqual(panel.frame.maxX, start.maxX)
        XCTAssertEqual(panel.frame.maxY, start.maxY)
        XCTAssertEqual(panel.frame.size, CGSize(width: 520, height: 64))
    }

    func testAtAnEdgeItSlidesAwayAndItsTabBringsItBack() async throws {
        let (host, player, model) = open(hiding())
        defer { close(host, model) }
        let panel = try XCTUnwrap(host.panel)
        move(host, from: CGPoint(x: 600, y: 600), to: CGPoint(x: 66, y: 400))
        let dock = try XCTUnwrap(host.dock)
        XCTAssertEqual(dock.edge, .left)
        XCTAssertEqual(panel.frame, dock.shown)
        // The pointer let it go there: it stays while the pointer is with it.
        try await Task.sleep(for: .milliseconds(800))
        XCTAssertFalse(host.hiding.hidden)
        pointer = CGPoint(x: 700, y: 60)
        await eventually { host.hiding.hidden && !panel.isVisible }
        let tab = try XCTUnwrap(host.tab)
        XCTAssertTrue(tab.isVisible)
        XCTAssertEqual(tab.frame, dock.tab)

        pointer = CGPoint(x: dock.tab.midX, y: dock.tab.midY)
        player.pointTab(true)
        await eventually { !host.hiding.hidden && panel.frame == dock.shown }
        XCTAssertTrue(panel.isVisible)
        XCTAssertFalse(tab.isVisible)

        // Dragged away from the edge it is an ordinary window again.
        player.point(true)
        move(host, from: CGPoint(x: 60, y: 400), to: CGPoint(x: 400, y: 300))
        XCTAssertNil(host.dock)
        player.point(false)
        try await Task.sleep(for: .milliseconds(800))
        XCTAssertTrue(panel.isVisible)
    }

    /// The tab hears of the pointer that moves on it, each time it shows: it came under the pointer, or the
    /// last one was hidden under it.
    func testPointingAtTheTabBringsItBackEachTime() async throws {
        let (host, _, model) = open(hiding())
        defer { close(host, model) }
        let panel = try XCTUnwrap(host.panel)
        move(host, from: CGPoint(x: 600, y: 600), to: CGPoint(x: 66, y: 400))
        let dock = try XCTUnwrap(host.dock)
        for _ in 1...2 {
            pointer = CGPoint(x: 700, y: 60)
            await eventually { host.hiding.hidden && !panel.isVisible }
            let tab = try XCTUnwrap(host.tab)
            XCTAssertTrue(tab.isVisible)
            await eventually { hoverView(in: tab.contentView) != nil }
            let hover = try XCTUnwrap(hoverView(in: tab.contentView))
            pointer = CGPoint(x: dock.tab.midX, y: dock.tab.midY)
            hover.mouseMoved(with: try XCTUnwrap(NSEvent.mouseEvent(
                with: .mouseMoved, location: NSPoint(x: dock.tab.width / 2, y: dock.tab.height / 2), modifierFlags: [],
                timestamp: 0, windowNumber: tab.windowNumber, context: nil, eventNumber: 0, clickCount: 0, pressure: 0)))
            await eventually { !host.hiding.hidden && panel.frame == dock.shown }
            XCTAssertFalse(tab.isVisible)
        }
    }

    /// The pointer came to the tab's place while the window still slid there, and rests.
    func testAPointerThatIsThereBeforeTheTabBringsItBack() async throws {
        let (host, _, model) = open(hiding())
        defer { close(host, model) }
        let panel = try XCTUnwrap(host.panel)
        move(host, from: CGPoint(x: 600, y: 600), to: CGPoint(x: 66, y: 400))
        let dock = try XCTUnwrap(host.dock)
        pointer = CGPoint(x: 700, y: 60)
        await eventually { host.hiding.hidden }
        pointer = CGPoint(x: dock.tab.midX, y: dock.tab.midY)
        await eventually { !host.hiding.hidden && panel.frame == dock.shown }
    }

    /// What hears the pointer in a panel's content.
    private func hoverView(in view: NSView?) -> PointerHoverReader.HoverView? {
        if let found = view as? PointerHoverReader.HoverView { return found }
        for part in view?.subviews ?? [] {
            if let found = hoverView(in: part) { return found }
        }
        return nil
    }

    func testWithoutProItNeverHides() async throws {
        let (host, _, model) = open()
        defer { close(host, model) }
        move(host, from: CGPoint(x: 600, y: 600), to: CGPoint(x: 66, y: 400))
        XCTAssertNil(host.dock)
        pointer = CGPoint(x: 700, y: 60)
        try await Task.sleep(for: .milliseconds(800))
        XCTAssertFalse(host.hiding.hidden)
    }

    func testClosedWhileItIsHiddenItOpensWhereItShows() async throws {
        let (host, player, model) = open(hiding())
        defer { close(host, model) }
        let panel = try XCTUnwrap(host.panel)
        move(host, from: CGPoint(x: 600, y: 600), to: CGPoint(x: 66, y: 400))
        let dock = try XCTUnwrap(host.dock)
        pointer = CGPoint(x: 700, y: 60)
        await eventually { host.hiding.hidden && !panel.isVisible }
        player.close()
        XCTAssertFalse(try XCTUnwrap(host.tab).isVisible)
        player.open()
        XCTAssertTrue(panel.isVisible)
        XCTAssertEqual(panel.frame, dock.shown)
        // It is seen there first, and hides once the pointer has been on it.
        try await Task.sleep(for: .milliseconds(800))
        XCTAssertFalse(host.hiding.hidden)
        player.point(true)
        player.point(false)
        await eventually { host.hiding.hidden && !panel.isVisible }
    }

    func testAnEdgeThatIsFreeSinceADisplayWentShowsItFirst() async throws {
        let (host, player, model) = open(hiding())
        defer { close(host, model) }
        let beside = DisplayArea(frame: CGRect(x: 900, y: 0, width: 900, height: 700),
                                 visibleFrame: CGRect(x: 900, y: 0, width: 900, height: 675))
        host.displays = { [display] in [display, beside] }
        move(host, from: CGPoint(x: 600, y: 600), to: CGPoint(x: 622, y: 400))
        XCTAssertNil(host.dock, "past the edge is the other display")
        pointer = CGPoint(x: 100, y: 60)
        host.displays = { [display] in [display] }
        NotificationCenter.default.post(name: NSApplication.didChangeScreenParametersNotification, object: nil)
        XCTAssertEqual(host.dock?.edge, .right)
        try await Task.sleep(for: .milliseconds(800))
        XCTAssertFalse(host.hiding.hidden, "the person did not put it at an edge")
        player.point(true)
        player.point(false)
        await eventually { host.hiding.hidden }
    }

    /// What takes the pointer: the outline is dragged for a size, the buttons are pressed, and everything
    /// else moves the window.
    func testTheEdgeTheButtonsAndTheBackgroundTakeTheirClicks() async throws {
        for layout in MiniPlayerLayoutOption.allCases {
            var window = MiniWindowSpec.standard
            window.layout = layout
            window = MiniWindowGeometry.sized(window, to: layout == .bar ? CGSize(width: 400, height: 52)
                : layout == .cover ? CGSize(width: 224, height: 224) : CGSize(width: 340, height: 122))
            let (host, player, model) = open(window)
            defer { close(host, model) }
            player.point(true)
            let panel = try XCTUnwrap(host.panel)
            let content = try XCTUnwrap(panel.contentView)
            try await Task.sleep(for: .milliseconds(300))
            content.layoutSubtreeIfNeeded()
            XCTAssertEqual(content.frame.size, window.size, "\(layout)")
            func hit(_ x: CGFloat, _ y: CGFloat) -> NSView? { content.hitTest(NSPoint(x: x, y: y)) }
            XCTAssertTrue(hit(2, window.height / 2) is MiniWindowRim, "\(layout): its left side")
            // Between the lines and the buttons, or on the picture.
            let ground: CGPoint
            switch layout {
            case .card: ground = CGPoint(x: window.padding + window.cover + window.gap + 40, y: 98)
            case .cover: ground = CGPoint(x: 112, y: 150)
            case .bar: ground = CGPoint(x: window.padding + window.cover + window.gap + 30, y: 26)
            }
            XCTAssertTrue(hit(ground.x, ground.y) is MiniWindowGround.GroundView,
                          "\(layout): \(String(describing: hit(ground.x, ground.y)))")
            // Close, wherever it is.
            let insets = window.closeInsets
            let close = CGPoint(x: window.width - insets.trailing - window.close / 2,
                                y: window.closeAt == .end ? window.height / 2 : window.height - insets.top - window.close / 2)
            XCTAssertFalse(hit(close.x, close.y) is MiniWindowGround.GroundView, "\(layout): Close")
        }
    }
}
