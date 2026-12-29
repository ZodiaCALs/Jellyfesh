// The lyrics views' rules (docs/macos.md, "Lyrics"): how the lines look where the core says the lyrics
// stay (CoreClient/DrawingTime.swift, Support/LyricsLayout.swift), the pieces and the sweep of a line
// whose words are timed (Support/LyricPieces.swift), and what a click on a line does. The rule for the
// pauses itself is the core's, with its own tests. The views are drawn and clicked in
// LyricLineTests.swift.

import SwiftUI
import XCTest
@testable import Jellyfesh

final class LyricPlaceTests: XCTestCase {
    /// How the lines on show look at a time: + the current one, - sung, . to come.
    private func look(_ lyrics: TimedLyrics, _ ms: UInt32) -> String {
        let place = lyrics.timeline.place(atMs: ms)
        var look = ""
        for index in lyrics.document.lines.indices where lyrics.timeline.kind(of: index) != .end {
            switch LyricsLayout.role(of: index, at: place) {
            case .active: look += "+"
            case .sung: look += "-"
            case .upcoming: look += "."
            }
        }
        return look
    }

    /// The line the pane keeps at its anchor.
    private func scrollLine(_ lyrics: TimedLyrics, _ ms: UInt32) -> Int? {
        lyrics.timeline.scrollLine(at: lyrics.timeline.place(atMs: ms))
    }

    func testTheLineJustSungStaysTheCurrentOneUntilTheNextBegins() {
        let song = TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000), Fixture.line("Evening tide", 5_000, 7_000),
            Fixture.line("Night", 7_000, 9_000),
        ])
        XCTAssertEqual(song.timeline.place(atMs: 999), .nowhere)
        XCTAssertEqual(look(song, 999), "...")
        XCTAssertEqual(look(song, 1_000), "+..")
        // The pause from 3 to 5 seconds changes nothing.
        XCTAssertNil(song.timeline.position(atMs: 4_999).line)
        XCTAssertEqual(song.timeline.place(atMs: 4_999), song.timeline.place(atMs: 1_000))
        XCTAssertEqual(look(song, 4_999), "+..")
        XCTAssertEqual(look(song, 5_000), "-+.")
        XCTAssertEqual(look(song, 7_000), "--+")
    }

    func testALongPauseDimsTheLineAndTheListStaysWhereItIs() {
        let song = TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000), Fixture.line("Evening tide", 11_000, 13_000),
        ])
        XCTAssertEqual(look(song, 2_999), "+.")
        XCTAssertEqual(look(song, 3_000), "-.", "the lines sung stay dim: none looks as one to come")
        XCTAssertEqual(look(song, 10_999), "-.")
        XCTAssertEqual(scrollLine(song, 10_999), 0, "nothing moves")
        XCTAssertEqual(look(song, 11_000), "-+")
    }

    func testAnInstrumentalIsTheCurrentLineAsDots() {
        let song = TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000), Fixture.line("", 3_000, 7_000),
            Fixture.line("Evening tide", 7_000),
        ])
        XCTAssertEqual((0..<3).map(song.timeline.kind(of:)), [.words, .dots, .words])
        XCTAssertEqual((0..<3).map(song.timeline.row(of:)), [0, 1, 2])
        XCTAssertEqual(look(song, 2_999), "+..")
        XCTAssertEqual(look(song, 3_000), "-+.")
        XCTAssertEqual(look(song, 7_000), "--+")
    }

    func testALineThatOnlyEndsAnotherIsNotShown() {
        let song = TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000), Fixture.line("", 3_000, 6_900),
            Fixture.line("Evening tide", 6_900),
        ])
        XCTAssertEqual((0..<3).map(song.timeline.kind(of:)), [.words, .end, .words])
        XCTAssertEqual((0..<3).map(song.timeline.row(of:)), [0, 1, 1], "and takes no row of its own")
        XCTAssertEqual(look(song, 6_899), "+.")
        XCTAssertEqual(look(song, 6_900), "-+")
    }

    func testTheListWaitsAtTheFirstLineOnShow() {
        let song = TimedLyrics([Fixture.line("", 0, 2_000), Fixture.line("Morning light", 2_000)])
        XCTAssertNil(song.timeline.place(atMs: 0).line)
        XCTAssertEqual(look(song, 0), ".")
        XCTAssertEqual(scrollLine(song, 0), 1)
    }

    func testTheShorterOfTwoVoicesDoesNotLookLikeOneToCome() {
        let song = TimedLyrics([
            Fixture.line("Morning light, morning light", 1_000, 9_000), Fixture.line("and evening", 3_000, 5_000),
            Fixture.line("Night", 12_000, 14_000),
        ])
        XCTAssertEqual(look(song, 2_000), "+..")
        XCTAssertEqual(look(song, 4_000), "-+.")
        XCTAssertEqual(look(song, 6_000), "+-.", "back to the longer line; the shorter one is over")
        XCTAssertEqual(scrollLine(song, 6_000), 0, "the one being sung, not the last begun")
        XCTAssertEqual(look(song, 9_500), "+-.")
        XCTAssertEqual(look(song, 12_000), "--+")
    }

    func testLyricsWithoutTimesHaveNoPlaces() {
        let song = TimedLyrics([Fixture.line("One", nil), Fixture.line("Two", nil)], endMs: 60_000)
        XCTAssertEqual(song.timeline.place(atMs: 10_000), .nowhere)
        XCTAssertNil(song.timeline.bar(atMs: 10_000).line)
        XCTAssertEqual(song.timeline.kind(of: 1), .words)
        XCTAssertEqual(song.timeline.row(of: 1), 1)
    }

    /// The lyrics the tests make have the arrays the core makes, pauses included: the golden documents
    /// of core/jf-lyrics against the contract recorded from them.
    func testTheTestsLyricsAreAsTheCoreMakesThem() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() } // the file, Tests, macos, platforms
        func json(_ path: String) throws -> [String: Any] {
            let data = try Data(contentsOf: root.appendingPathComponent(path))
            return try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        }
        func ms(_ value: Any?) -> UInt32? { (value as? NSNumber)?.uint32Value }
        func words(_ value: Any?) -> [LyricsWord] {
            (value as? [[String: Any]] ?? []).map {
                LyricsWord(startMs: ms($0["start_ms"]) ?? 0, endMs: ms($0["end_ms"]) ?? 0,
                           text: $0["text"] as? String ?? "", joinsNext: $0["joins_next"] as? Bool ?? false)
            }
        }
        let cases = try XCTUnwrap(json("tests/contract/lyrics-cursor.json")["cases"] as? [[String: Any]])
        // With the length its song has in the contract (core/jf-lyrics/tests/contract.rs), if any.
        let songs: [(name: String, endMs: UInt32?)] = [("lrc/basic", nil), ("lrc/enhanced_words", nil),
                                                       ("lrc/pauses", 45_000)]
        for (name, endMs) in songs {
            let document = try json("core/jf-lyrics/tests/golden/\(name).json")
            let lines = try XCTUnwrap(document["lines"] as? [[String: Any]]).map {
                Fixture.line($0["text"] as? String ?? "", ms($0["start_ms"]), ms($0["end_ms"]),
                             words: words($0["words"]), background: words($0["background"]))
            }
            let timeline = TimedLyrics(lines, endMs: endMs).timeline
            let recorded = try XCTUnwrap(cases.first { $0["name"] as? String == "\(name).lrc" })
            for query in try XCTUnwrap(recorded["queries"] as? [[String: Any]]) {
                let t = try XCTUnwrap(ms(query["t"]))
                let place = timeline.place(atMs: t)
                XCTAssertEqual(place.line, (query["place"] as? NSNumber)?.intValue, "\(name): place at \(t)")
                XCTAssertEqual(place.current, query["current"] as? Bool, "\(name): current at \(t)")
                XCTAssertEqual(timeline.position(atMs: t).line, (query["line"] as? NSNumber)?.intValue,
                               "\(name): line at \(t)")
            }
            let kinds = try XCTUnwrap((recorded["timeline"] as? [String: Any])?["line_kinds"] as? [String])
            XCTAssertEqual(lines.indices.map { "\(timeline.kind(of: $0))" }, kinds.map { $0.lowercased() }, name)
        }
    }
}

final class LyricPieceTests: XCTestCase {
    private func pieces(_ text: String, _ words: [LyricsWord]) -> [LyricPiece] {
        LyricPiece.pieces(of: Fixture.line(text, 0, words: words))
    }

    /// Words by their texts; one ending in "+" joins the next.
    private func words(_ texts: String...) -> [LyricsWord] {
        texts.map { LyricsWord(startMs: 0, endMs: 0, text: $0.replacingOccurrences(of: "+", with: ""),
                               joinsNext: $0.hasSuffix("+")) }
    }

    func testTextWithoutATimeStandsWithTheWordBeforeIt() {
        XCTAssertEqual(pieces("(ooh), yeah !", words("yeah")), [
            LyricPiece(text: "(ooh), ", word: -1, timed: false), LyricPiece(text: "yeah", word: 0, timed: true),
            LyricPiece(text: " !", word: 0, timed: false),
        ])
    }

    func testSyllablesAndHanJoinWithoutASpace() {
        XCTAssertEqual(pieces("wonderful night", words("won+", "der+", "ful", "night")), [
            LyricPiece(text: "won", word: 0, timed: true), LyricPiece(text: "der", word: 1, timed: true),
            LyricPiece(text: "ful", word: 2, timed: true), LyricPiece(text: " ", word: 2, timed: false),
            LyricPiece(text: "night", word: 3, timed: true),
        ])
        XCTAssertEqual(pieces("海の灯", words("海の+", "灯")).map(\.text), ["海の", "灯"])
    }

    func testAWordIsFoundAtTheStartOfAWordNotInsideAnother() {
        XCTAssertEqual(pieces("that at", words("at")), [
            LyricPiece(text: "that ", word: -1, timed: false), LyricPiece(text: "at", word: 0, timed: true),
        ])
        XCTAssertEqual(pieces("la la la", words("la", "la", "la")).map(\.word), [0, 0, 1, 1, 2])
    }

    func testALineWithoutWordTimesIsOnePiece() {
        XCTAssertEqual(pieces("five six", []), [LyricPiece(text: "five six", word: -1, timed: false)])
        XCTAssertEqual(pieces("", []), [])
    }

    func testWordsThatAreNotInTheTextStandAlone() {
        XCTAssertEqual(pieces("something else", words("one", "two+", "three")).map(\.text).joined(), "one twothree")
    }

    /// Every line of the lyrics parsers' own documents (core/jf-lyrics/tests/golden): the pieces are
    /// its text, so it has the same letters whether it is being sung or not.
    func testThePiecesAreTheLinesTextInEveryGoldenDocument() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() } // the file, Tests, macos, platforms
        var timed = 0
        for format in ["lrc", "ttml", "vtt", "plain"] {
            let folder = root.appendingPathComponent("core/jf-lyrics/tests/golden/\(format)")
            for file in try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
            where file.pathExtension == "json" {
                let json = try JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any]
                for case let line as [String: Any] in json?["lines"] as? [Any] ?? [] {
                    let text = try XCTUnwrap(line["text"] as? String)
                    let words = (line["words"] as? [[String: Any]] ?? []).map {
                        LyricsWord(startMs: 0, endMs: 0, text: $0["text"] as? String ?? "",
                                   joinsNext: $0["joins_next"] as? Bool ?? false)
                    }
                    let split = pieces(text, words)
                    XCTAssertEqual(split.map(\.text).joined(), text, file.lastPathComponent)
                    XCTAssertEqual(split.filter(\.timed).map(\.text), words.map(\.text), file.lastPathComponent)
                    XCTAssertEqual(split.filter(\.timed).map(\.word), Array(words.indices), file.lastPathComponent)
                    timed += words.count
                }
            }
        }
        XCTAssertGreaterThan(timed, 50)
    }
}

final class LyricSweepTests: XCTestCase {
    private typealias Run = LyricSweepGeometry.Run
    private typealias Row = LyricSweepGeometry.Row

    private func word(_ index: Int, _ minX: CGFloat, _ maxX: CGFloat, rightToLeft: Bool = false) -> Run {
        Run(word: index, timed: true, minX: minX, maxX: maxX, rightToLeft: rightToLeft)
    }

    private func gap(after index: Int, _ minX: CGFloat, _ maxX: CGFloat) -> Run {
        Run(word: index, timed: false, minX: minX, maxX: maxX)
    }

    /// Two rows of 40 pt, 8 pt apart, with two words each.
    private func wrapped() throws -> LyricSweepGeometry {
        try XCTUnwrap(LyricSweepGeometry(rows: [
            Row(minY: 0, maxY: 40, runs: [word(0, 0, 80), gap(after: 0, 80, 90), word(1, 90, 170),
                                          gap(after: 1, 170, 180)]),
            Row(minY: 48, maxY: 88, runs: [word(2, 0, 100), gap(after: 2, 100, 110), word(3, 110, 160)]),
        ]))
    }

    func testTheEdgeMovesThroughAWordInStepWithIt() throws {
        let line = try wrapped()
        XCTAssertEqual(line.bounds, CGRect(x: -20, y: -20, width: 220, height: 128))
        XCTAssertEqual(line.cut([0, 0, 0, 0]).sung, [])
        XCTAssertEqual(line.cut([0.5, 0, 0, 0]).sung, [CGRect(x: -20, y: -20, width: 60, height: 64)])
        XCTAssertEqual(line.cut([1, 0, 0, 0]).sung, [CGRect(x: -20, y: -20, width: 110, height: 64)],
                       "the space after a word goes with it")
        XCTAssertEqual(line.cut([1, 0.25, 0, 0]).sung, [CGRect(x: -20, y: -20, width: 130, height: 64)])
    }

    func testARowIsFilledBeforeTheNextAndTheyMeetHalfway() throws {
        let line = try wrapped()
        let first = CGRect(x: -20, y: -20, width: 220, height: 64)
        XCTAssertEqual(line.cut([1, 1, 0, 0]).sung, [first])
        XCTAssertEqual(line.cut([1, 1, 0.5, 0]).sung, [first, CGRect(x: -20, y: 44, width: 70, height: 64)])
        XCTAssertEqual(line.cut([1, 1, 1, 1]).sung, [first, CGRect(x: -20, y: 44, width: 220, height: 64)],
                       "all of the line, and no point twice")
    }

    func testAWordBrokenOverRowsFillsOneAfterTheOther() throws {
        let line = try XCTUnwrap(LyricSweepGeometry(rows: [
            Row(minY: 0, maxY: 40, runs: [word(0, 0, 300)]), Row(minY: 48, maxY: 88, runs: [word(0, 0, 100)]),
        ]))
        let first = CGRect(x: -20, y: -20, width: 340, height: 64)
        XCTAssertEqual(line.cut([0.5]).sung, [CGRect(x: -20, y: -20, width: 220, height: 64)])
        XCTAssertEqual(line.cut([0.75]).sung, [first])
        XCTAssertEqual(line.cut([0.875]).sung, [first, CGRect(x: -20, y: 44, width: 70, height: 64)])
        XCTAssertEqual(line.cut([1]).sung, [first, CGRect(x: -20, y: 44, width: 340, height: 64)])
    }

    func testAWordThatReadsFromTheRightFillsFromTheRight() throws {
        let line = try XCTUnwrap(LyricSweepGeometry(rows: [
            Row(minY: 0, maxY: 40, runs: [word(0, 0, 50), gap(after: 0, 50, 60), word(1, 60, 120, rightToLeft: true),
                                          gap(after: 1, 120, 130), word(2, 130, 200)]),
        ]))
        XCTAssertEqual(line.cut([1, 0.5, 0]).sung, [CGRect(x: -20, y: -20, width: 80, height: 80),
                                                CGRect(x: 90, y: -20, width: 30, height: 80)])
        XCTAssertEqual(line.cut([1, 1, 0]).sung, [CGRect(x: -20, y: -20, width: 150, height: 80)])
        XCTAssertEqual(line.cut([1, 1, 0.5]).sung, [CGRect(x: -20, y: -20, width: 185, height: 80)])
    }

    func testTextBeforeTheFirstWordLightsWithTheLine() throws {
        let line = try XCTUnwrap(LyricSweepGeometry(rows: [
            Row(minY: 0, maxY: 40, runs: [gap(after: -1, 0, 30), word(0, 30, 90)]),
        ]))
        XCTAssertEqual(line.cut([0]).sung, [CGRect(x: -20, y: -20, width: 50, height: 80)])
        XCTAssertEqual(line.cut([0.5]).sung, [CGRect(x: -20, y: -20, width: 80, height: 80)])
        XCTAssertNil(LyricSweepGeometry(rows: []), "nothing was laid out")
    }

    // MARK: The soft edge (Gradual Change)

    func testASoftEdgeStartsBeforeTheWordAndEndsAfterIt() throws {
        let line = try wrapped()
        XCTAssertEqual(line.cut([0, 0, 0, 0], edge: 20), LyricSweepGeometry.Cut(), "unmarked before it is sung")
        // 80 pt of word and 20 of edge: the edge's end goes from the word's start to 20 pt after it.
        let first = CGRect(x: -20, y: -20, width: 100, height: 64)
        XCTAssertEqual(line.cut([0.125, 0, 0, 0], edge: 20).filling, [.init(rect: first, from: -7.5, to: 12.5)])
        XCTAssertEqual(line.cut([0.5, 0, 0, 0], edge: 20).filling, [.init(rect: first, from: 30, to: 50)])
        XCTAssertEqual(line.cut([0.875, 0, 0, 0], edge: 20).filling, [.init(rect: first, from: 67.5, to: 87.5)])
        XCTAssertEqual(line.cut([1, 0, 0, 0], edge: 20), line.cut([1, 0, 0, 0]), "and all of it once it is")
        // The word before it is whole while the next one fills.
        let second = line.cut([1, 0.25, 0, 0], edge: 20)
        XCTAssertEqual(second.sung, [CGRect(x: -20, y: -20, width: 110, height: 64)])
        XCTAssertEqual(second.filling, [.init(rect: CGRect(x: 90, y: -20, width: 80, height: 64), from: 95, to: 115)])
    }

    func testASoftEdgeGoesOnFromOneRowToTheNext() throws {
        let line = try XCTUnwrap(LyricSweepGeometry(rows: [
            Row(minY: 0, maxY: 40, runs: [word(0, 0, 300)]), Row(minY: 48, maxY: 88, runs: [word(0, 0, 100)]),
        ]))
        let (first, second) = (CGRect(x: -20, y: -20, width: 340, height: 64), CGRect(x: -20, y: 44, width: 340, height: 64))
        // 400 pt of word and 40 of edge.
        XCTAssertEqual(line.cut([0.5], edge: 40), .init(sung: [], filling: [.init(rect: first, from: 180, to: 220)]))
        let across = line.cut([0.75], edge: 40)
        XCTAssertEqual(across.filling, [.init(rect: first, from: 290, to: 330), .init(rect: second, from: -10, to: 30)])
        XCTAssertEqual(line.cut([0.875], edge: 40), .init(sung: [first], filling: [.init(rect: second, from: 45, to: 85)]))
    }

    func testAWordThatReadsFromTheRightHasItsSoftEdgeTheOtherWayRound() throws {
        let line = try XCTUnwrap(LyricSweepGeometry(rows: [
            Row(minY: 0, maxY: 40, runs: [word(0, 0, 50), gap(after: 0, 50, 60), word(1, 60, 120, rightToLeft: true)]),
        ]))
        XCTAssertEqual(line.cut([1, 0.5], edge: 20).filling,
                       [.init(rect: CGRect(x: 60, y: -20, width: 80, height: 80), from: 100, to: 80)])
    }

    func testInksOnTheirWayAreBetweenTheTwo() {
        func rgba(_ alpha: Double) -> Color { Color(.sRGB, red: 0.2, green: 0.4, blue: 0.6, opacity: alpha) }
        let dim = LyricInks(ink: rgba(0.5), unsung: rgba(0.5))
        let lit = LyricInks(ink: rgba(0.9), unsung: rgba(0.7))
        // As SwiftUI goes from the one to the other.
        var way = lit - dim
        way.scale(by: 0.5)
        let middle = (dim + way)
        let (ink, unsung) = (middle.ink.resolve(in: EnvironmentValues()), middle.unsung.resolve(in: EnvironmentValues()))
        XCTAssertEqual(ink.opacity, 0.7, accuracy: 0.001)
        XCTAssertEqual(unsung.opacity, 0.6, accuracy: 0.001)
        XCTAssertEqual(ink.red, 0.2, accuracy: 0.001)
        XCTAssertEqual(ink.blue, 0.6, accuracy: 0.001)
        XCTAssertEqual(LyricInks.zero.magnitudeSquared, 0)
    }

    func testOnlyTheCurrentLineIsSweptWhileWordsAreToCome() {
        let song = TimedLyrics([
            Fixture.line("one two", 1_000, 3_000, words: Fixture.words(["one", "two"], from: 1_000, each: 500)),
            Fixture.line("three", 3_000, 4_000),
            Fixture.line("أربعة", 4_000, 5_000, words: Fixture.words(["أربعة"], from: 4_000, each: 1_000),
                         direction: .rightToLeft),
        ])
        let lines = song.document.lines
        func sweep(_ index: Int, _ ms: UInt32, moving: Bool = true) -> LyricSweep? {
            LyricSweep(line: lines[index], index: index, timeline: song.timeline, atMs: ms, moving: moving)
        }
        XCTAssertNil(sweep(0, 999), "it has not begun")
        XCTAssertEqual(sweep(0, 1_250)?.drawn, [0.5, 0])
        XCTAssertEqual(sweep(0, 1_250)?.live, true)
        XCTAssertEqual(sweep(0, 1_250)?.fills(atMs: 1_375), [0.75, 0], "each frame reads its own time")
        XCTAssertEqual(sweep(0, 1_250)?.fills(atMs: 3_001), [1, 1], "the next line has begun: this one is sung")
        XCTAssertEqual(sweep(0, 1_250, moving: false)?.live, false)
        XCTAssertEqual(sweep(0, 1_250, moving: false)?.fills(atMs: 1_375), [0.5, 0], "paused, it stands still")
        XCTAssertNil(sweep(0, 2_000), "every word is sung: the line shows whole")
        XCTAssertNil(sweep(1, 1_250), "another line is the current one")
        XCTAssertNil(sweep(1, 3_500), "no words of its own")
        XCTAssertNil(sweep(2, 4_500), "a right-to-left line lights whole")
    }

    func testAPauseBetweenWordsDrawsNoFrames() {
        let words = [LyricsWord(startMs: 1_000, endMs: 1_200, text: "one", joinsNext: false),
                     LyricsWord(startMs: 2_000, endMs: 2_200, text: "two", joinsNext: false)]
        let song = TimedLyrics([Fixture.line("one two", 1_000, 3_000, words: words)])
        let sweep = LyricSweep(line: song.document.lines[0], index: 0, timeline: song.timeline, atMs: 1_500,
                               moving: true)
        XCTAssertEqual(sweep?.drawn, [1, 0])
        XCTAssertEqual(sweep?.live, false)
    }
}

@MainActor
final class LyricClickTests: XCTestCase {
    func testADragIsNoClick() {
        XCTAssertTrue(LyricsLayout.isClick(moved: .zero))
        XCTAssertTrue(LyricsLayout.isClick(moved: CGSize(width: -4, height: 4)), "a hand is never quite still")
        XCTAssertFalse(LyricsLayout.isClick(moved: CGSize(width: 0, height: 7)))
        XCTAssertFalse(LyricsLayout.isClick(moved: CGSize(width: 40, height: -3)))
    }

    func testAClickPlaysOnFromTheLineWhenPaused() {
        let client = FakeCoreClient()
        let store = PlaybackStore(client: client, tracker: CommandTracker())
        store.apply(Fixture.playback(status: .paused, positionUs: 5_000_000, monoNs: client.nowNs, rate: 0))
        store.play(fromUs: 42_000_000)
        XCTAssertEqual(client.sent, [.seek(positionMs: 42_000), .play])
    }

    func testAClickOnlyMovesPlaybackThatRuns() {
        let client = FakeCoreClient()
        let store = PlaybackStore(client: client, tracker: CommandTracker())
        store.apply(Fixture.playback(positionUs: 5_000_000, monoNs: client.nowNs))
        store.play(fromUs: 42_000_000)
        XCTAssertEqual(client.sent, [.seek(positionMs: 42_000)])
    }
}
