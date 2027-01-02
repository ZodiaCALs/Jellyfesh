// How much moves, and what each movement is at a level (ADR-0056; docs/ui.md, "Movement"): the rule and the springs
// against what the core recorded (tests/contract/movement.json), and the numbers each row of the table has.

import SwiftUI
import XCTest
@testable import Jellyfesh

/// What a passage moves, on a real window: it goes on the passage's own curve, whatever is on its way around it.
@MainActor
final class PassageTests: XCTestCase {
    @MainActor
    @Observable
    fileprivate final class Scene {
        var away = false
    }

    /// A view of AppKit's, which can be asked for its place.
    private final class SpotView: NSView {
        override var isFlipped: Bool { true }
    }

    private struct Spot: NSViewRepresentable {
        func makeNSView(context: Context) -> SpotView { SpotView() }
        func updateNSView(_ view: SpotView, context: Context) {}
    }

    private struct Moved: View {
        var scene: Scene
        var passage: Passage

        var body: some View {
            Spot()
                .frame(width: 20, height: 20)
                .at(passage, away: scene.away)
                .frame(width: 100, height: 300, alignment: .top)
        }
    }

    /// Where the view is after the change, each time it is looked at, until it is there or 1.5 seconds are over.
    private func way(_ move: Animation?, around: Animation?) async throws -> [CGFloat] {
        let scene = Scene()
        let passage = Passage(shift: CGSize(width: 0, height: 200), opacity: 1, move: move)
        let host = NSHostingView(rootView: Moved(scene: scene, passage: passage))
        let window = NSWindow(contentRect: CGRect(x: 120, y: 120, width: 100, height: 300), styleMask: [.borderless],
                              backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = host
        window.orderFrontRegardless()
        defer { window.close() }
        host.layoutSubtreeIfNeeded()
        let spot = try XCTUnwrap(host.all(SpotView.self).first)
        func place() -> CGFloat { spot.convert(spot.bounds, to: host).minY }
        XCTAssertEqual(place(), 0, accuracy: 0.5)
        withAnimation(around) { scene.away = true }
        var places: [CGFloat] = []
        let start = CACurrentMediaTime()
        while CACurrentMediaTime() - start < 1.5, abs((places.last ?? 0) - 200) > 0.5 {
            try await Task.sleep(for: .milliseconds(20))
            places.append(place())
        }
        return places
    }

    func testWhatMovesAtOnceIsNotHeldUpByWhatMovesAroundIt() async throws {
        let places = try await way(nil, around: .linear(duration: 20))
        XCTAssertEqual(places.last ?? 0, 200, accuracy: 0.5, "\(places)")
    }

    func testAPassageGoesOnItsOwnCurve() async throws {
        let alone = try await way(.linear(duration: 0.6), around: nil)
        XCTAssertEqual(alone.last ?? 0, 200, accuracy: 0.5)
        XCTAssertTrue(alone.contains { $0 > 5 && $0 < 195 }, "it is seen on its way: \(alone)")
        let inAnother = try await way(.linear(duration: 0.3), around: .linear(duration: 20))
        XCTAssertEqual(inAnother.last ?? 0, 200, accuracy: 0.5, "\(inAnother)")
    }
}

final class MovementTests: XCTestCase {
    /// The repository's contract file, found from this file's place in it.
    private func contract() throws -> [String: Any] {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..")
        let data = try Data(contentsOf: root.appendingPathComponent("tests/contract/movement.json").standardizedFileURL)
        return try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
    }

    func testHowMuchMovesIsTheCoresRule() throws {
        let allowed = try XCTUnwrap(contract()["allowed"] as? [[String: Any]])
        XCTAssertEqual(allowed.count, 24)
        for row in allowed {
            let chosen = try XCTUnwrap((row["animations"] as? String).flatMap(AnimationsOption.init(rawValue:)))
            let movement = Movement(chosen, systemLess: row["system_less"] as? Bool == true,
                                    systemNone: row["system_none"] as? Bool == true,
                                    reduceEffects: row["reduce_effects"] as? Bool == true)
            XCTAssertEqual(movement.rawValue, row["movement"] as? String, "\(row)")
            XCTAssertEqual(movement.travels, movement == .lively || movement == .calm)
        }
    }

    func testTheSpringsAreTheCores() throws {
        let springs = try XCTUnwrap(contract()["springs"] as? [[String: Any]])
        XCTAssertEqual(springs.count, 2)
        for recorded in springs {
            let spring = recorded["name"] as? String == "standard" ? Moves.standardSpring : Moves.snappySpring
            XCTAssertEqual(spring.stiffness, try XCTUnwrap(recorded["stiffness"] as? Double), accuracy: 0.01)
            XCTAssertEqual(spring.dampingRatio, try XCTUnwrap(recorded["damping_ratio"] as? Double), accuracy: 1e-5)
            for point in try XCTUnwrap(recorded["at"] as? [[Double]]) {
                XCTAssertEqual(spring.value(target: 1.0, initialVelocity: 0, time: point[0] / 1_000), point[1],
                               accuracy: 0.002, "\(recorded["name"] ?? "") at \(point[0]) ms")
            }
        }
    }

    private let (lively, calm) = (Moves(movement: .lively), Moves(movement: .calm))
    private let (fades, none) = (Moves(movement: .fades), Moves(movement: .none))

    func testAPlaceComesFromItsSideOfTheList() {
        XCTAssertEqual(lively.page(.onward).comes.shift, CGSize(width: 0, height: 24))
        XCTAssertEqual(lively.page(.back).comes.shift, CGSize(width: 0, height: -24))
        XCTAssertEqual(lively.page(.onward).goes.shift, .zero, "the page left only fades")
        // Calm: as v0.1.2, always from below.
        XCTAssertEqual(calm.page(.back).comes.shift, CGSize(width: 0, height: 8))
        XCTAssertEqual(calm.page(.onward).comes.fade, Motion.fluid(Tokens.Switching.pageInMs))
        // Less movement: a fade of its own length, at most dur-1, and nothing travels.
        XCTAssertEqual(fades.page(.onward).comes, Passage(fade: Motion.fluid(Tokens.Motion.dur1Ms)))
        XCTAssertEqual(none.page(.onward), .atOnce)
    }

    func testAPageThatWasCoveredComesFromAbove() {
        XCTAssertEqual(lively.covered(flying: false).comes.shift, CGSize(width: 0, height: -24))
        XCTAssertNotNil(lively.covered(flying: false).comes.move)
        XCTAssertNil(lively.covered(flying: true).comes.move, "its cover comes back: it stands still")
        XCTAssertEqual(calm.covered(flying: false).comes, Passage(fade: Motion.fluid(Tokens.Switching.pageBackMs)))
        XCTAssertEqual(none.covered(flying: false), .atOnce)
    }

    func testASectionComesFromTheSideItsTabIsOn() {
        XCTAssertEqual(lively.section(.onward).comes.shift.width, 32)
        XCTAssertEqual(lively.section(.onward).goes.shift.width, -16, "the one left goes half as far the other way")
        XCTAssertEqual(lively.section(.back).comes.shift.width, -32)
        XCTAssertEqual(calm.section(.onward).comes.shift.width, 8)
        XCTAssertEqual(calm.section(.onward).goes, Passage(fade: Motion.fluid(Tokens.Switching.paneMs)))
        XCTAssertEqual(fades.section(.back).comes.shift, .zero)
    }

    func testOnlyALivelyListComesInRowAfterRow() throws {
        let first = try XCTUnwrap(lively.cascade(0, covers: false))
        XCTAssertEqual(first.shift.height, 16)
        XCTAssertEqual(first.scale, 1)
        XCTAssertEqual(try XCTUnwrap(lively.cascade(0, covers: true)).scale, 0.97, accuracy: 1e-9)
        XCTAssertNotEqual(lively.cascade(1, covers: false)?.move, first.move, "a moment later")
        XCTAssertEqual(lively.cascade(13, covers: false), lively.cascade(400, covers: false), "the rest with the last")
        for moves in [calm, fades, none] { XCTAssertNil(moves.cascade(0, covers: false)) }
    }

    func testWhatIsUnderThePointer() {
        XCTAssertEqual(lively.press.scale, 0.95, accuracy: 1e-9)
        XCTAssertEqual(calm.press.scale, 0.98, accuracy: 1e-9)
        XCTAssertEqual(lively.cover.lift, 4)
        XCTAssertEqual(lively.cover.scale, 1.02, accuracy: 1e-9)
        XCTAssertEqual(lively.cover.playScale, 0.8, accuracy: 1e-9)
        XCTAssertEqual(calm.cover.lift, 2)
        XCTAssertEqual(calm.cover.scale, 1)
        XCTAssertEqual(lively.pop?.given ?? 0, 1.3, accuracy: 1e-9)
        XCTAssertEqual(lively.pop?.taken ?? 0, 0.8, accuracy: 1e-9)
        XCTAssertNil(calm.pop, "the shapes change into each other")
        for moves in [fades, none] {
            XCTAssertEqual(moves.press, Giving())
            XCTAssertEqual(moves.cover.lift, 0)
            XCTAssertEqual(moves.paused.scale, 1, "the artwork keeps its size")
        }
        XCTAssertEqual(lively.paused.scale, 0.88)
    }

    func testLightAndDarkCrossfade() {
        XCTAssertEqual(lively.appearance ?? 0, Double(Tokens.Motion.dur4Ms) / 1_000, accuracy: 1e-9)
        XCTAssertEqual(calm.appearance, lively.appearance)
        XCTAssertEqual(fades.appearance ?? 0, Double(Tokens.Motion.dur1Ms) / 1_000, accuracy: 1e-9)
        XCTAssertNil(none.appearance)
        XCTAssertNil(none.value, "numbers and bars are there at once")
        XCTAssertNil(none.loading)
    }

    func testTheNextSongComesFromTheRight() {
        let next = lively.song(.onward)
        XCTAssertEqual(next.comes.shift.width, 72)
        XCTAssertEqual(next.goes.shift.width, -72)
        XCTAssertEqual(next.goes.scale, 0.9, accuracy: 1e-9)
        XCTAssertEqual(lively.song(.back).comes.shift.width, -72)
        XCTAssertEqual(lively.songNames(.onward).comes.shift.width, 12)
        XCTAssertEqual(calm.song(.onward).comes, Passage(fade: Motion.fluid(Tokens.Motion.dur3Ms)))
    }

    func testNowPlayingsPartsComeOneAfterAnother() {
        XCTAssertEqual(lively.stage(1)?.shift.height, 20)
        XCTAssertNotEqual(lively.stage(1)?.move, lively.stage(2)?.move)
        XCTAssertNil(calm.stage(1))
        XCTAssertEqual(calm.nowPlaying.comes.shift.height, 32)
        XCTAssertEqual(calm.nowPlaying.goes.shift.height, 24)
        XCTAssertNotNil(lively.flight)
        for moves in [calm, fades, none] { XCTAssertNil(moves.flight, "no cover flies") }
    }

    func testWithAnimationsOffNothingHasALength() {
        XCTAssertNil(none.holding)
        XCTAssertNil(none.mark)
        XCTAssertNil(none.rows)
        XCTAssertNil(none.value)
        XCTAssertNil(none.loading)
        XCTAssertNil(none.colours)
        XCTAssertNil(none.hover)
        XCTAssertEqual(none.window.fade, 0)
        XCTAssertEqual(none.popup(from: .topTrailing), .atOnce)
        XCTAssertEqual(none.notice(edge: -1), .atOnce)
    }

    func testAFilmIsAsManyTimesSlower() {
        let film = Moves(movement: .lively, slowness: 10)
        XCTAssertEqual(film.holding, lively.holding?.speed(0.1))
        XCTAssertEqual(film.window.spring, 3.4, accuracy: 1e-9)
    }

    /// ADR-0045: the switching tokens, shorter than the dur-2 and dur-3 they replaced, are what Calm does.
    func testCalmIsQuickerThanMistysDurations() {
        XCTAssertLessThan(Tokens.Switching.pageInMs, Tokens.Motion.dur2Ms)
        XCTAssertLessThan(Tokens.Switching.pageBackMs, Tokens.Motion.dur1Ms)
        XCTAssertLessThan(Tokens.Switching.nowPlayingOpenMs, 320, "Misty's Deeper was 320 ms")
        XCTAssertLessThan(Tokens.Switching.nowPlayingCloseMs, Tokens.Switching.nowPlayingOpenMs, "closing is quicker")
        // The player's strings name the same lengths.
        XCTAssertEqual(Tokens.Player.openNowPlaying, "Deeper \(Tokens.Switching.nowPlayingOpenMs) ms")
        XCTAssertEqual(Tokens.Player.closeNowPlaying, "Back \(Tokens.Switching.nowPlayingCloseMs) ms")
    }

    // MARK: Which way, and which rows

    func testWhichWayAPlaceLies() {
        let travel = Travel<SidebarItem>()
        let places = SidebarItem.inOrder(for: .luminous, places: .sidebar)
        XCTAssertEqual(places.last, .settings)
        XCTAssertLessThan(places.firstIndex(of: .search)!, places.firstIndex(of: .sources)!)
        travel.go(to: .home, in: places)
        XCTAssertFalse(travel.isWithin(\.isLibraryPlace))
        travel.go(to: .songs, in: places)
        XCTAssertEqual(travel.way, .onward)
        travel.go(to: .songs, in: places)
        XCTAssertEqual(travel.before, .home, "drawn again with the same place")
        travel.go(to: .albums, in: places)
        XCTAssertEqual(travel.way, .back)
        XCTAssertTrue(travel.isWithin(\.isLibraryPlace))
        // In the top bar the search field stands after the places.
        let bar = SidebarItem.inOrder(for: .luminous, places: .topBar)
        XCTAssertGreaterThan(bar.firstIndex(of: .search)!, bar.firstIndex(of: .sources)!)
    }

    func testOnlyAFewRowsGlide() {
        XCTAssertTrue(RowChange.isSmall(from: [1, 2, 3], to: [1, 3]))
        XCTAssertTrue(RowChange.isSmall(from: [1, 2, 3], to: [3, 1, 2]), "moved")
        XCTAssertFalse(RowChange.isSmall(from: [], to: [1, 2]), "a list that comes")
        XCTAssertFalse(RowChange.isSmall(from: Array(0..<50), to: Array(0..<150)), "another page of it")
        XCTAssertFalse(RowChange.isSmall(from: Array(0..<400), to: Array(1..<400)), "a long list")
    }

    @MainActor
    func testAListComesInOnce() {
        var now = ContinuousClock.now
        let entrance = ListEntrance(now: { now })
        XCTAssertTrue(entrance.takes())
        now = now.advanced(by: .milliseconds(20))
        XCTAssertTrue(entrance.takes(), "the rows of one screen are made together")
        now = now.advanced(by: .milliseconds(400))
        XCTAssertFalse(entrance.takes(), "scrolled to")
        XCTAssertFalse(ListEntrance(over: true).takes())
    }

    @MainActor
    func testTheNextSongsWay() {
        let client = FakeCoreClient()
        let playback = PlaybackStore(client: client, tracker: CommandTracker())
        func play(_ uid: UInt64, at position: UInt32, of length: UInt32 = 5) {
            playback.apply(queue: Fixture.queue(position: position, length: length, current: Fixture.entry(uid, track: 1),
                                                upNext: []))
            playback.apply(nowPlaying: NowPlayingInfo(uid: uid, track: .library(id: 1), path: nil, title: "S\(uid)",
                                                      artist: nil, album: nil, durationMs: nil, artwork: nil, format: nil))
        }
        play(1, at: 2)
        play(2, at: 3)
        XCTAssertEqual(playback.songWay, .onward)
        play(1, at: 2)
        XCTAssertEqual(playback.songWay, .back, "an earlier song of the queue")
        playback.next()
        play(9, at: 1)
        XCTAssertEqual(playback.songWay, .onward, "Next was pressed")
        play(3, at: 4)
        play(4, at: 0)
        XCTAssertEqual(playback.songWay, .onward, "the first after the last")
    }
}
