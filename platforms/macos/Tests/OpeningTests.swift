// v0.1.2: the opening animation (ADR-0047): when each part starts, the drawing and the colours it takes from the
// tokens and the brand's artwork, when it plays (a cold start, by the copy of the settings the last one left,
// and never under tests), and the real cover: it ends by itself in its time, a click ends it sooner and
// reaches nothing underneath, and it never takes the focus.

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

final class OpeningTimelineTests: XCTestCase {
    private func ms(_ seconds: Double) -> Int { Int((seconds * 1000).rounded()) }

    func testEveryPartIsOverWithTheWhole() {
        XCTAssertEqual(ms(OpeningTimeline.total), 1_500)
        XCTAssertEqual(ms(OpeningTimeline.leave.end), 1_500)
        var parts = [OpeningTimeline.tile, OpeningTimeline.glow, OpeningTimeline.core, OpeningTimeline.innerArc,
                     OpeningTimeline.outerArc, OpeningTimeline.name, OpeningTimeline.swim]
        for tentacle in Tokens.Opening.tentacleX.indices {
            parts.append(OpeningTimeline.drawing(tentacle: tentacle))
            parts.append(OpeningTimeline.trailing(tentacle: tentacle))
        }
        for part in parts {
            XCTAssertGreaterThan(part.length, 0)
            XCTAssertLessThanOrEqual(part.end, OpeningTimeline.total)
        }
        XCTAssertEqual(ms(OpeningTimeline.stillOut.delay), 800)
        XCTAssertLessThan(OpeningTimeline.stillIn.end, OpeningTimeline.stillOut.delay)
    }

    func testTheTentaclesFollowTheMiddleOne() {
        let tentacles = Tokens.Opening.tentacleX.indices
        XCTAssertEqual(tentacles.map { ms(OpeningTimeline.drawing(tentacle: $0).delay) }, [560, 510, 460, 510, 560])
        XCTAssertEqual(tentacles.map { ms(OpeningTimeline.trailing(tentacle: $0).delay) }, [920, 890, 860, 890, 920])
    }

    func testTheGlyphIsTheIconsOnItsCanvas() {
        // As large as the canvas: the tokens' own numbers.
        let glyph = OpeningGlyph(side: 1024)
        XCTAssertEqual(glyph.center, CGPoint(x: 512, y: 478))
        XCTAssertEqual(glyph.stroke, 36)
        let halves = glyph.arc(radius: Tokens.Opening.arcOuter)
        XCTAssertEqual(halves.count, 2)
        box(halves[0].boundingBoxOfPath, CGRect(x: 266, y: 232, width: 246, height: 246))
        box(halves[1].boundingBoxOfPath, CGRect(x: 512, y: 232, width: 246, height: 246))
        for (half, end) in zip(halves, [CGPoint(x: 266, y: 478), CGPoint(x: 758, y: 478)]) {
            XCTAssertEqual(half.currentPoint.x, end.x, accuracy: 0.01, "drawn from the top down")
            XCTAssertEqual(half.currentPoint.y, end.y, accuracy: 0.01)
        }
        // The half disc is over its base.
        box(glyph.core.boundingBoxOfPath, CGRect(x: 420, y: 386, width: 184, height: 92))
        box(glyph.tentacle(2).boundingBoxOfPath, CGRect(x: 512, y: 524, width: 0, height: 262))
        XCTAssertEqual(OpeningGlyph(side: 128).tentacle(0).currentPoint, CGPoint(x: 44, y: 79.25))
    }

    private func box(_ actual: CGRect, _ expected: CGRect, line: UInt = #line) {
        XCTAssertEqual(actual.minX, expected.minX, accuracy: 0.05, line: line)
        XCTAssertEqual(actual.minY, expected.minY, accuracy: 0.05, line: line)
        XCTAssertEqual(actual.width, expected.width, accuracy: 0.05, line: line)
        XCTAssertEqual(actual.height, expected.height, accuracy: 0.05, line: line)
    }

    func testEveryAppIconHasItsColours() {
        XCTAssertEqual(OpeningPalette(icon: "automatic", dark: false), OpeningPalette(icon: "ice", dark: false))
        XCTAssertEqual(OpeningPalette(icon: "automatic", dark: true), OpeningPalette(icon: "steel", dark: true))
        XCTAssertEqual(OpeningPalette(icon: "an icon of a later version", dark: true),
                       OpeningPalette(icon: "steel", dark: true))
        // Only Automatic follows the appearance.
        XCTAssertEqual(OpeningPalette(icon: "royal", dark: true), OpeningPalette(icon: "royal", dark: false))
        let icons = AppIconChoice.allCases.filter { $0 != .automatic }
        XCTAssertEqual(icons.count, 10)
        XCTAssertEqual(Set(icons.map { OpeningPalette(icon: $0.rawValue, dark: false).tileTop }).count, 10)
        let ice = OpeningPalette("#e7f9fd #a4dcea #0058a3 #032e84 #ffffff99")
        XCTAssertEqual(ice, OpeningPalette(icon: "ice", dark: false))
        XCTAssertEqual(ice.tileTop, 0xE7F9_FDFF)
        XCTAssertEqual(ice.light, 0xFFFF_FF99)
    }

    /// The name's outlines and colours are the brand's own (design/brand/wordmark).
    func testTheNameIsTheBrandsArtwork() throws {
        var folder = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { folder.deleteLastPathComponent() } // the file, Tests, macos, platforms
        folder.appendPathComponent("design/brand/wordmark")
        for dark in [false, true] {
            let svg = try String(contentsOf: folder.appendingPathComponent(dark ? "type-dark.svg" : "type-light.svg"),
                                 encoding: .utf8)
            let outlines = try matches(#"translate\(([\d.]+),0\) scale\(1,-1\)" d="([^"]+)""#, in: svg)
            XCTAssertEqual(outlines.map { WordmarkArtwork.Letter(x: CGFloat(Double($0[0]) ?? -1), outline: $0[1]) },
                           WordmarkArtwork.letters)
            let colors = try matches(#"stop-color="(#[0-9a-f]{6})""#, in: svg).map { OpeningPalette.rgba($0[0]) }
            let ours = WordmarkArtwork.colors(dark: dark)
            XCTAssertEqual(colors, [ours.top, ours.bottom])
            XCTAssertTrue(svg.contains(#"viewBox="0 0 889 262""#))
            XCTAssertTrue(svg.contains(#"transform="translate(40,188.0) scale(0.10067)""#))
        }
        // In the artwork's own size: from the capital's top to the y's tail, and as wide as the word.
        let box = WordmarkArtwork.path(height: WordmarkArtwork.size.height).boundingBoxOfPath
        XCTAssertEqual(box.minY, 38, accuracy: 0.1)
        XCTAssertEqual(box.maxY, 188 + 418 * 0.10067, accuracy: 0.1)
        XCTAssertGreaterThan(box.minX, 40)
        XCTAssertLessThan(box.maxX, 889 - 40)
        XCTAssertGreaterThan(box.width, 780)
    }

    private func matches(_ pattern: String, in text: String) throws -> [[String]] {
        let expression = try NSRegularExpression(pattern: pattern)
        return expression.matches(in: text, range: NSRange(text.startIndex..., in: text)).map { match in
            (1..<match.numberOfRanges).compactMap { Range(match.range(at: $0), in: text).map { String(text[$0]) } }
        }
    }
}

final class OpeningCopyTests: XCTestCase {
    func testTheFirstStartPlaysWithAutomaticsIcon() throws {
        let defaults = try XCTUnwrap(UserDefaults(suiteName: "OpeningCopyTests-\(UUID().uuidString)"))
        XCTAssertEqual(OpeningCopy(kept: defaults), OpeningCopy())
        XCTAssertTrue(OpeningCopy().plays)
        XCTAssertEqual(OpeningCopy().icon, "automatic")
    }

    func testTheNextStartGoesByWhatTheSettingsWere() throws {
        let name = "OpeningCopyTests-\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { defaults.removePersistentDomain(forName: name) }
        var settings = AppSettings.defaults
        settings.openingAnimation = false
        settings.appIcon = "royal"
        settings.reduceEffects = true
        OpeningCopy(settings).keep(in: defaults)
        let kept = OpeningCopy(kept: defaults)
        XCTAssertFalse(kept.plays)
        XCTAssertEqual(kept.icon, "royal")
        XCTAssertTrue(kept.reduceEffects)
        settings.openingAnimation = true
        settings.reduceEffects = false
        OpeningCopy(settings).keep(in: defaults)
        XCTAssertEqual(OpeningCopy(kept: defaults), OpeningCopy(settings))
        // Opening Animation is on, but Animations is off.
        settings.openingAnimation = true
        XCTAssertTrue(OpeningCopy(settings).plays)
        settings.animations = .off
        XCTAssertFalse(OpeningCopy(settings).plays)
    }
}

@MainActor
final class OpeningStoreTests: XCTestCase {
    func testItPlaysAtAColdStartWhileItIsOn() {
        let opening = OpeningStore()
        opening.start(OpeningCopy(), reduceMotion: false, automated: false)
        XCTAssertEqual(opening.run?.icon, "automatic")
        XCTAssertEqual(opening.run?.still, false)
        var off = OpeningCopy()
        off.plays = false
        let without = OpeningStore()
        without.start(off, reduceMotion: false, automated: false)
        XCTAssertNil(without.run)
        let tested = OpeningStore()
        tested.start(OpeningCopy(), reduceMotion: false)
        XCTAssertNil(tested.run, "these tests run under XCTest")
        XCTAssertNil(AppModel(client: FakeCoreClient()).opening.run)
    }

    func testItOnlyFadesWhereMotionIsReduced() {
        let system = OpeningStore()
        system.start(OpeningCopy(), reduceMotion: true, automated: false)
        XCTAssertEqual(system.run?.still, true)
        var copy = OpeningCopy()
        copy.reduceEffects = true
        let ours = OpeningStore()
        ours.start(copy, reduceMotion: false, automated: false)
        XCTAssertEqual(ours.run?.still, true)
    }

    func testASkipOnlyCountsWhileItPlays() throws {
        let opening = OpeningStore()
        opening.skip()
        XCTAssertFalse(opening.skipping)
        opening.play(icon: "royal", still: false)
        opening.skip()
        XCTAssertTrue(opening.skipping)
        let first = try XCTUnwrap(opening.run)
        // Turned on again meanwhile: the first one's end is not the second's.
        opening.play(icon: "royal", still: false)
        XCTAssertFalse(opening.skipping)
        opening.ended(first)
        let second = try XCTUnwrap(opening.run)
        XCTAssertNotEqual(first, second)
        opening.ended(second)
        XCTAssertNil(opening.run)
    }

    func testItIsGoneInTimeWhateverBecomesOfItsWindow() async throws {
        let opening = OpeningStore(limit: 0.1)
        opening.play(icon: "ice", still: false)
        try await Task.sleep(for: .milliseconds(600))
        XCTAssertNil(opening.run)
    }

    // MARK: The cover on a window

    private func cover(still: Bool = false, size: CGSize = CGSize(width: 900, height: 640))
        -> (OpeningCoverView, NSWindow) {
        let view = OpeningCoverView(look: OpeningLook(icon: "automatic", palette: .fallbackLight), still: still)
        let window = NSWindow(contentRect: CGRect(origin: CGPoint(x: 40, y: 40), size: size), styleMask: [.borderless],
                              backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        view.frame = CGRect(origin: .zero, size: size)
        window.contentView = view
        window.orderFrontRegardless()
        return (view, window)
    }

    /// How long until the cover says that it has gone, in seconds.
    private func timed(_ view: OpeningCoverView, _ start: () -> Void = {}) async -> Double {
        let from = Date()
        var end: Date?
        view.onEnd = { end = Date() }
        start()
        for _ in 0..<500 where end == nil { try? await Task.sleep(for: .milliseconds(10)) }
        return (end ?? .distantFuture).timeIntervalSince(from)
    }

    func testTheCoverEndsByItselfInItsTime() async {
        let (view, window) = cover()
        defer { window.close() }
        let taken = await timed(view)
        XCTAssertGreaterThan(taken, 1.2)
        XCTAssertLessThan(taken, 3.5, "1.5 s, and what a busy machine adds")
    }

    func testWhereMotionIsReducedItIsShorter() async {
        let (view, window) = cover(still: true)
        defer { window.close() }
        let taken = await timed(view)
        XCTAssertGreaterThan(taken, 0.7)
        XCTAssertLessThan(taken, 2.4)
    }

    func testASkipFadesItAtOnce() async throws {
        let (view, window) = cover()
        defer { window.close() }
        try await Task.sleep(for: .milliseconds(300))
        let taken = await timed(view) { view.skip() }
        XCTAssertLessThan(taken, 0.9, "over 140 ms, and what a busy machine adds")
    }

    /// The icon stands over its name, in a view of SwiftUI's as in AppKit's own.
    func testTheIconStandsOverItsName() async throws {
        let look = OpeningLook(icon: "abyss", palette: .fallbackLight)
        let size = CGSize(width: 300, height: 300)
        let inSwiftUI = NSHostingView(rootView: OpeningCover(run: OpeningStore.Run(id: 1, icon: "abyss", still: false),
                                                             look: look, skipping: false, moment: 1.239,
                                                             onClick: {}, onEnd: {}))
        inSwiftUI.sizingOptions = []
        let views: [NSView] = [inSwiftUI, OpeningCoverView(look: look, still: false, moment: 1.239)]
        for view in views {
            let window = NSWindow(contentRect: CGRect(origin: CGPoint(x: 40, y: 40), size: size), styleMask: [.borderless],
                                  backing: .buffered, defer: false)
            window.isReleasedWhenClosed = false
            window.contentView = view
            window.orderFrontRegardless()
            defer { window.close() }
            try await Task.sleep(for: .milliseconds(500))
            // 112 points of icon, 22 between, 46 of name, all of it in the middle: the tile is from 60 to 172.
            let tile = try XCTUnwrap(WindowPicture.brightness(at: CGPoint(x: 100, y: 120), of: window))
            let between = try XCTUnwrap(WindowPicture.brightness(at: CGPoint(x: 100, y: 183), of: window))
            XCTAssertLessThan(tile, 100, "Abyss is dark: \(type(of: view))")
            XCTAssertGreaterThan(between, 170, "the light field: \(type(of: view))")
        }
    }

    func testAClickIsTheCoversAndTheFocusIsNot() throws {
        let (view, window) = cover()
        defer { window.close() }
        var clicks = 0
        view.onClick = { clicks += 1 }
        for point in [CGPoint(x: 5, y: 5), CGPoint(x: 450, y: 320), CGPoint(x: 895, y: 635)] {
            XCTAssertIdentical(view.hitTest(point), view)
        }
        let click = try XCTUnwrap(NSEvent.mouseEvent(with: .leftMouseDown, location: CGPoint(x: 450, y: 320),
                                                     modifierFlags: [], timestamp: 0, windowNumber: window.windowNumber,
                                                     context: nil, eventNumber: 0, clickCount: 1, pressure: 1))
        view.mouseDown(with: click)
        XCTAssertEqual(clicks, 1)
        XCTAssertFalse(view.acceptsFirstResponder)
        XCTAssertTrue(view.acceptsFirstMouse(for: click))
        XCTAssertFalse(view.isAccessibilityElement())
    }
}
