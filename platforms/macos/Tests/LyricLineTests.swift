// The lyrics views drawn and clicked (docs/macos.md, "Lyrics"): a line keeps its breaks, its width and
// its height while it is sung, only the part sung is lit (Views/Common/LyricLineText.swift), and a
// click anywhere on a timed line of the Lyrics pane plays from it, where a drag does nothing.

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

@MainActor
final class LyricLineDrawingTests: XCTestCase {
    private let store = PlaybackStore(client: FakeCoreClient(), tracker: CommandTracker())

    /// A line and how it is set: its words are sung one after another, half a second each from 1 s.
    private struct Setting {
        var words: [String]
        var joined = false
        var size: CGFloat = 40
        var weight: Font.Weight = .bold
        var width: CGFloat = 420
        var rows: HorizontalAlignment? = .leading

        var text: String { words.joined(separator: joined ? "" : " ") }
        var name: String { "\(text), \(size) pt in \(width)" }
    }

    /// The line at a time, drawn in these inks; nil: before it begins, all of it in one ink. `held`: its words are
    /// long notes.
    private func line(_ setting: Setting, at ms: UInt32?, sung: Color, unsung: Color, edge: CGFloat = 0,
                      style: WordStyle = WordStyle(light: .fills), held: Bool = false) -> some View {
        let words = Fixture.words(setting.words, from: 1_000, each: 500, joined: setting.joined)
        let song = TimedLyrics([Fixture.line(setting.text, 1_000, 60_000, words: words)])
        let line = song.document.lines[0]
        let timeline = held ? song.timeline.withLongNotes : song.timeline
        let drawn = ms.flatMap {
            LyricWords(line: line, index: 0, timeline: timeline, style: style, atMs: $0, goesOn: false)
        }
        return LyricLineText(pieces: LyricPiece.pieces(of: line), inks: LyricInks(ink: sung, unsung: unsung),
                             words: drawn, rows: setting.rows, size: setting.size, edge: edge)
            .font(.system(size: setting.size, weight: setting.weight))
            .frame(width: setting.rows == nil ? nil : setting.width)
            .environment(store)
    }

    private struct Picture {
        var width: Int
        var height: Int
        /// Red, green, blue and alpha of each pixel, row after row from the top.
        var bytes: [UInt8]

        func value(_ x: Int, _ y: Int, _ channel: Int) -> Int { Int(bytes[(y * width + x) * 4 + channel]) }
    }

    private func picture(of view: some View) throws -> Picture {
        let image = try XCTUnwrap(ImageRenderer(content: view).cgImage)
        let (width, height) = (image.width, image.height)
        var bytes = [UInt8](repeating: 0, count: width * height * 4)
        let drawn = bytes.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                                          bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        XCTAssertTrue(drawn)
        return Picture(width: width, height: height, bytes: bytes)
    }

    private static let settings: [Setting] = [
        Setting(words: ["Every", "rope", "and", "mast", "remembers", "night"]),
        Setting(words: ["Every", "rope", "and", "mast", "remembers", "night"], rows: .center),
        // Pairs that are set closer together, and letters that become one glyph.
        Setting(words: ["AV,", "To", "Wa", "“Ty”", "office", "waffle"], size: 28, weight: .heavy, width: 260),
        Setting(words: ["Donaudampfschifffahrtsgesellschaft", "fährt"], size: 34, weight: .semibold, width: 300),
        Setting(words: ["清", "晨", "把", "港", "湾", "折", "进", "光", "里"], joined: true, width: 250),
        Setting(words: ["海の", "灯が", "ゆれる", "静かな", "夜に"], joined: true, size: 36, width: 330),
        // One row at its own width: the player bar, the mini player and Desktop Lyrics.
        Setting(words: ["Every", "rope", "and", "mast"], size: 13, weight: .semibold, rows: nil),
    ]

    /// The line is drawn in one ink before it begins, in the middle of its words and once it is sung: its
    /// letters are in the same places each time. Only along the edge of the part sung, where the two
    /// copies meet, may a column of pixels a row differ. Along a soft edge they add up to the one ink.
    func testALineKeepsItsBreaksAndItsSizeWhileItIsSung() throws {
        try keepsItsLetters(edge: 0)
    }

    func testALineWithASoftEdgeIsAsStrongThereAsElsewhere() throws {
        try keepsItsLetters(edge: Tokens.Lyrics.sweepEdge)
    }

    /// `edge`: in letters' sizes.
    private func keepsItsLetters(edge: Double) throws {
        for setting in Self.settings {
            let still = try picture(of: line(setting, at: nil, sung: .black, unsung: .black))
            XCTAssertGreaterThan(still.bytes.filter { $0 > 128 }.count, 50, "\(setting.name): nothing drawn")
            let end = 1_000 + UInt32(setting.words.count) * 500
            for ms in [1_000, 1_250, 1_500, 1_730, 2_000, end - 100, end + 500] {
                let sung = try picture(of: line(setting, at: ms, sung: .black, unsung: .black,
                                                edge: setting.size * CGFloat(edge)))
                XCTAssertEqual(sung.width, still.width, "\(setting.name) at \(ms)")
                XCTAssertEqual(sung.height, still.height, "\(setting.name) at \(ms)")
                guard sung.width == still.width, sung.height == still.height else { continue }
                var columns = Set<Int>()
                for y in 0..<still.height {
                    for x in 0..<still.width where abs(sung.value(x, y, 3) - still.value(x, y, 3)) > 24 {
                        columns.insert(x)
                    }
                }
                XCTAssertLessThanOrEqual(columns.count, 2, "\(setting.name) at \(ms): \(columns.sorted().prefix(12))")
            }
        }
    }

    /// The part sung in red, the rest in blue: at the second word's start the first is red and the
    /// second blue, side by side in one row, and one under the other when the line is wrapped.
    func testOnlyThePartSungIsLit() throws {
        let wide = Setting(words: ["mmmm", "mmmm"], width: 600)
        let row = try picture(of: line(wide, at: 1_500, sung: .red, unsung: .blue))
        let columns = inks(row, along: .horizontal)
        XCTAssertLessThan(try XCTUnwrap(columns.sung.max()), try XCTUnwrap(columns.unsung.min()))

        let narrow = Setting(words: ["mmmm", "mmmm"], width: 220)
        let wrapped = try picture(of: line(narrow, at: 1_500, sung: .red, unsung: .blue))
        XCTAssertGreaterThan(wrapped.height, row.height)
        let rows = inks(wrapped, along: .vertical)
        XCTAssertLessThan(try XCTUnwrap(rows.sung.max()), try XCTUnwrap(rows.unsung.min()))

        // Half way through the first word, the red ends about half way through it.
        let half = inks(try picture(of: line(wide, at: 1_250, sung: .red, unsung: .blue)), along: .horizontal)
        let word = CGFloat(try XCTUnwrap(columns.sung.max()) - XCTUnwrap(columns.sung.min()))
        let edge = CGFloat(try XCTUnwrap(half.sung.max()) - XCTUnwrap(half.sung.min()))
        XCTAssertEqual(edge / word, 0.5, accuracy: 0.1)
    }

    /// Half way through a word the red turns into the blue over 0.8 of the letters' size.
    func testASoftEdgeTurnsOneInkIntoTheOther() throws {
        let wide = Setting(words: ["mmmmmm", "mmmm"], width: 700)
        let (red, blue) = (Color(.sRGB, red: 1, green: 0, blue: 0), Color(.sRGB, red: 0, green: 0, blue: 1))
        func mixed(_ edge: CGFloat) throws -> Set<Int> {
            let drawn = try picture(of: line(wide, at: 1_250, sung: red, unsung: blue, edge: edge))
            var columns = Set<Int>()
            for y in 0..<drawn.height {
                for x in 0..<drawn.width where drawn.value(x, y, 3) > 200 {
                    if drawn.value(x, y, 0) > 40, drawn.value(x, y, 2) > 40 { columns.insert(x) }
                }
            }
            return columns
        }
        XCTAssertLessThanOrEqual(try mixed(0).count, 2, "a sharp edge")
        let soft = try mixed(32)
        XCTAssertGreaterThan(soft.count, 12)
        XCTAssertLessThanOrEqual(try XCTUnwrap(soft.max()) - XCTUnwrap(soft.min()), 32)
    }

    // MARK: Words that rise, and long notes (ADR-0059)

    /// The pixels' rows that have something in them, for the columns of a picture from `from` to `to` of its width.
    private func rows(_ picture: Picture, from: Double = 0, to: Double = 1) -> ClosedRange<Int>? {
        var found: [Int] = []
        for y in 0..<picture.height
        where (Int(from * Double(picture.width))..<Int(to * Double(picture.width))).contains(where: { picture.value($0, y, 3) > 128 }) {
            found.append(y)
        }
        return found.first.flatMap { first in found.last.map { first...$0 } }
    }

    func testAWordGoesUpAsItBeginsAndTheLineKeepsItsSize() throws {
        let setting = Setting(words: ["mmmm", "mmmm"], size: 100, width: 900)
        let rising = WordStyle(light: .fills, rises: true)
        let still = try picture(of: line(setting, at: nil, sung: .black, unsung: .black))
        let flat = try picture(of: line(setting, at: 1_500, sung: .black, unsung: .black))
        let up = try picture(of: line(setting, at: 1_500, sung: .black, unsung: .black, style: rising))
        XCTAssertEqual(CGSize(width: up.width, height: up.height), CGSize(width: still.width, height: still.height))
        // The first word is all the way up, 6 % of 100 pt, and the second has just begun.
        let scale = Double(still.width) / 900
        let (before, after) = (try XCTUnwrap(rows(flat, to: 0.3)), try XCTUnwrap(rows(up, to: 0.3)))
        XCTAssertEqual(Double(before.lowerBound - after.lowerBound), 6 * scale, accuracy: 1.5)
        XCTAssertEqual(Double(before.upperBound - after.upperBound), 6 * scale, accuracy: 1.5)
        XCTAssertEqual(rows(flat, from: 0.55, to: 0.8), rows(up, from: 0.55, to: 0.8), "the next word stands")
        // Half way through, on the way up.
        let half = try XCTUnwrap(rows(try picture(of: line(setting, at: 1_100, sung: .black, unsung: .black, style: rising)),
                                      to: 0.3))
        XCTAssertLessThan(half.lowerBound, before.lowerBound)
        XCTAssertGreaterThan(half.lowerBound, after.lowerBound)
    }

    func testTheLettersOfALongNoteSwellOneAfterAnother() throws {
        let setting = Setting(words: ["lllll"], size: 120, width: 600)
        let swelling = WordStyle(light: .fills, grows: true)
        func tops(_ ms: UInt32, held: Bool) throws -> [Int] {
            let drawn = try picture(of: line(setting, at: ms, sung: .black, unsung: .black, style: swelling, held: held))
            let columns = (0..<drawn.width).filter { x in (0..<drawn.height).contains { drawn.value(x, $0, 3) > 128 } }
            // The stems, from left to right, each with its top.
            var stems: [[Int]] = []
            for x in columns {
                if let last = stems.last?.last, last == x - 1 { stems[stems.count - 1].append(x) } else { stems.append([x]) }
            }
            return stems.map { stem in
                stem.compactMap { x in (0..<drawn.height).first { drawn.value(x, $0, 3) > 128 } }.min() ?? 0
            }
        }
        let flat = try tops(1_250, held: false)
        XCTAssertEqual(flat.count, 5)
        let middle = try tops(1_250, held: true)
        XCTAssertEqual(middle.count, 5)
        XCTAssertEqual(middle.firstIndex(of: middle.min()!), 2, "half way through the third letter is the tallest")
        XCTAssertLessThan(middle[2], flat[2] - 4)
        let early = try tops(1_100, held: true)
        XCTAssertLessThan(early.firstIndex(of: early.min()!)!, 2)
        XCTAssertEqual(try tops(1_700, held: true), flat, "and all is as it was once it is sung")
    }

    /// Where the picture is red (sung) and blue: the pixels' columns or rows.
    private func inks(_ picture: Picture, along axis: Axis) -> (sung: [Int], unsung: [Int]) {
        var sung = Set<Int>()
        var unsung = Set<Int>()
        for y in 0..<picture.height {
            for x in 0..<picture.width where picture.value(x, y, 3) > 128 {
                let place = axis == .horizontal ? x : y
                if picture.value(x, y, 0) > picture.value(x, y, 2) { sung.insert(place) } else { unsung.insert(place) }
            }
        }
        return (Array(sung), Array(unsung))
    }
}

/// A window that takes every click, whether the test host is the active app or not.
private final class ClickedWindow: NSWindow {
    override var isKeyWindow: Bool { true }
}

@MainActor
final class LyricClickInPaneTests: XCTestCase {
    private let size = CGSize(width: 640, height: 480)

    /// The Lyrics pane with one-row lines, 2 seconds each from the second on; the third is being sung.
    private func pane(status: PlaybackStatus) async throws -> (NSWindow, FakeCoreClient, AppModel) {
        let client = FakeCoreClient()
        let song = TimedLyrics(["One", "Two", "Three", "Four", "Five", "Six"].enumerated().map { index, text in
            Fixture.line(text, UInt32(index + 1) * 2_000, UInt32(index + 2) * 2_000, id: UInt32(index))
        })
        var state = CoreState.offline
        state.nowPlaying = NowPlayingInfo(uid: 1, track: .library(id: 1), path: nil, title: "Song", artist: nil,
                                          album: nil, durationMs: 200_000, artwork: nil, format: nil)
        state.playback = Fixture.playback(status: status, positionUs: 6_500_000, monoNs: client.nowNs,
                                          rate: status == .playing ? 1 : 0)
        state.lyrics = LyricsState(uid: 1, document: song.document, timeline: song.timeline, origin: .embedded)
        client.state = state
        let model = AppModel(client: client)
        model.start()

        let view = LyricsPanel().stores(model).frame(width: size.width, height: size.height)
        let host = NSHostingView(rootView: view)
        host.sizingOptions = []
        let window = ClickedWindow(contentRect: CGRect(origin: CGPoint(x: 80, y: 80), size: size),
                                   styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = host
        window.makeKeyAndOrderFront(nil)
        host.layoutSubtreeIfNeeded()
        // The pane scrolls the line being sung to its place.
        try await Task.sleep(for: .milliseconds(900))
        return (window, client, model)
    }

    /// Presses at `point` (from the pane's top left), moves the pointer by `moved` and releases.
    private func press(_ window: NSWindow, at point: CGPoint, moved: CGSize = .zero) async throws {
        func send(_ type: NSEvent.EventType, _ at: CGPoint) throws {
            let event = NSEvent.mouseEvent(with: type, location: NSPoint(x: at.x, y: size.height - at.y),
                                           modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                                           windowNumber: window.windowNumber, context: nil, eventNumber: 0,
                                           clickCount: 1, pressure: type == .leftMouseUp ? 0 : 1)
            window.sendEvent(try XCTUnwrap(event))
        }
        try send(.leftMouseDown, point)
        let end = CGPoint(x: point.x + moved.width, y: point.y + moved.height)
        if moved != .zero {
            try send(.leftMouseDragged, CGPoint(x: point.x + moved.width / 2, y: point.y + moved.height / 2))
            try send(.leftMouseDragged, end)
        }
        try send(.leftMouseUp, end)
        try await Task.sleep(for: .milliseconds(100))
    }

    private func seeks(_ client: FakeCoreClient) -> [CoreCommand] {
        client.sent.filter { command in
            if case .seek = command { return true }
            return command == .play
        }
    }

    /// The line being sung stands at 38 % of the pane's height: a click on its text, and on its row to
    /// the pane's both edges, plays from its start.
    func testAClickOnEveryPartOfALinePlaysFromIt() async throws {
        let (window, client, model) = try await pane(status: .playing)
        defer { window.close(); model.shutdown() }
        let y = size.height * Tokens.Lyrics.anchorPosition
        for x in [4, 30, size.width / 2, size.width - 6] {
            let before = seeks(client).count
            try await press(window, at: CGPoint(x: x, y: y))
            XCTAssertEqual(seeks(client).dropFirst(before), [.seek(positionMs: 6_000)], "at x \(x)")
        }
    }

    func testAClickPlaysOnWhenPaused() async throws {
        let (window, client, model) = try await pane(status: .paused)
        defer { window.close(); model.shutdown() }
        try await press(window, at: CGPoint(x: 40, y: size.height * Tokens.Lyrics.anchorPosition))
        XCTAssertEqual(seeks(client), [.seek(positionMs: 6_000), .play])
    }

    func testADragPlaysNothing() async throws {
        let (window, client, model) = try await pane(status: .playing)
        defer { window.close(); model.shutdown() }
        let point = CGPoint(x: 200, y: size.height * Tokens.Lyrics.anchorPosition)
        try await press(window, at: point, moved: CGSize(width: 0, height: 24))
        try await press(window, at: point, moved: CGSize(width: -90, height: 2))
        XCTAssertEqual(seeks(client), [])
    }
}

/// The appearance the lyrics are drawn in, to change under them.
@MainActor
@Observable
private final class DrawnAppearance {
    var palette = Palette.fallbackLight
    /// The line drawn as pointed at.
    var pointed: Int?
}

private struct AppearanceStage: View {
    var appearance: DrawnAppearance
    /// As pictures are taken: every change at once.
    var picture: PictureMode?

    var body: some View {
        LyricsPanel()
            .stillForPictures(picture)
            .environment(\.palette, appearance.palette)
            .environment(\.effects, Effects(still: picture != nil))
            .environment(\.pointedLyric, appearance.pointed)
    }
}

@MainActor
final class LyricAppearanceTests: XCTestCase {
    /// Five lines with their translations on a window of their own, the third sung.
    @MainActor
    private struct Stage {
        let model: AppModel
        let window: NSWindow

        func close() {
            window.close()
            model.shutdown()
        }
    }

    private func stage(_ appearance: DrawnAppearance, picture: PictureMode? = nil) async throws -> Stage {
        let client = FakeCoreClient()
        let texts = ["One", "Two", "Three", "Four", "Five"]
        let song = TimedLyrics(texts.enumerated().map { index, text in
            Fixture.line(text, UInt32(index + 1) * 2_000, UInt32(index + 2) * 2_000, id: UInt32(index))
        }, tracks: [LyricsAuxTrack(kind: .translation, language: "de",
                                   lines: [0: "Eins", 1: "Zwei", 2: "Drei", 3: "Vier", 4: "Fünf"])])
        var state = CoreState.offline
        state.nowPlaying = NowPlayingInfo(uid: 1, track: .library(id: 1), path: nil, title: "Song", artist: nil,
                                          album: nil, durationMs: 200_000, artwork: nil, format: nil)
        state.playback = Fixture.playback(status: .paused, positionUs: 6_500_000, monoNs: client.nowNs, rate: 0)
        state.lyrics = LyricsState(uid: 1, document: song.document, timeline: song.timeline, origin: .embedded)
        state.settings.showTranslation = true
        client.state = state
        let model = AppModel(client: client)
        model.start()

        let size = CGSize(width: 480, height: 480)
        let host = NSHostingView(rootView: AppearanceStage(appearance: appearance, picture: picture).stores(model)
            .frame(width: size.width, height: size.height))
        host.sizingOptions = []
        let window = NSWindow(contentRect: CGRect(origin: CGPoint(x: 80, y: 80), size: size), styleMask: [.borderless],
                              backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.backgroundColor = NSColor(srgbRed: 0.5, green: 0.5, blue: 0.5, alpha: 1)
        window.contentView = host
        window.orderFrontRegardless()
        try await Task.sleep(for: .milliseconds(900))
        return Stage(model: model, window: window)
    }

    /// The window turns dark while the lyrics are open: every line takes the new inks, and so does
    /// each translation, whose words stay the same.
    func testEveryLineTakesTheInksOfTheNewAppearance() async throws {
        let appearance = DrawnAppearance()
        let shown = try await stage(appearance)
        defer { shown.close() }
        let light = try inks(of: shown.window)
        XCTAssertGreaterThan(light.dark, 200, "dark ink in the light appearance")
        XCTAssertEqual(light.bright, 0)

        appearance.palette = .fallbackDark
        try await Task.sleep(for: .milliseconds(900))
        let dark = try inks(of: shown.window)
        XCTAssertGreaterThan(dark.bright, 200, "bright ink in the dark one")
        XCTAssertEqual(dark.dark, 0, "nothing keeps the ink of the light one")
    }

    /// Pointed at, a line brightens over a soft fill as wide as the pane: when the pointer comes to it, and
    /// when it is there from the start; as people see it, and as pictures are taken.
    func testALineThatIsPointedAtHasItsFill() async throws {
        for picture in [nil, PictureMode()] {
            let appearance = DrawnAppearance()
            let first = try await stage(appearance, picture: picture)
            defer { first.close() }
            let rest = try pixels(of: first.window)
            appearance.pointed = 3
            try await Task.sleep(for: .milliseconds(500))
            let pointed = try pixels(of: first.window)
            XCTAssertGreaterThan(changed(rest, pointed), 480 * 30, "it came to it, picture: \(picture != nil)")

            let there = DrawnAppearance()
            there.pointed = 3
            let second = try await stage(there, picture: picture)
            defer { second.close() }
            let fromTheStart = try pixels(of: second.window)
            XCTAssertGreaterThan(changed(rest, fromTheStart), 480 * 30, "from the start, picture: \(picture != nil)")
        }
    }

    private func changed(_ first: [UInt8], _ second: [UInt8]) -> Int {
        zip(first, second).filter { abs(Int($0) - Int($1)) > 2 }.count
    }

    /// How many pixels are much darker, and much brighter, than the window's grey.
    private func inks(of window: NSWindow) throws -> (dark: Int, bright: Int) {
        let values = try pixels(of: window)
        return (values.filter { $0 < 88 }.count, values.filter { $0 > 168 }.count)
    }

    /// The window's pixels, each as its mean value.
    private func pixels(of window: NSWindow) throws -> [UInt8] {
        window.contentView?.layoutSubtreeIfNeeded()
        window.displayIfNeeded()
        let (image, _) = try XCTUnwrap(WindowPicture.capture(window), "no picture of the window")
        let (width, height) = (image.width, image.height)
        var bytes = [UInt8](repeating: 0, count: width * height * 4)
        bytes.withUnsafeMutableBytes { buffer in
            let context = CGContext(data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                                    bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            context?.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        }
        var means: [UInt8] = []
        means.reserveCapacity(width * height)
        for red in stride(from: 0, to: bytes.count, by: 4) {
            let sum = Int(bytes[red]) + Int(bytes[red + 1]) + Int(bytes[red + 2])
            means.append(UInt8(sum / 3))
        }
        return means
    }
}
