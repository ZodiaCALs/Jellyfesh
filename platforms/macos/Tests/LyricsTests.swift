// The lyrics views' rules (docs/macos.md, "Lyrics"): which line is the current one between two lines
// (Support/LyricPlaces.swift, the same cases as the other apps' tests), the pieces and the sweep of a
// line whose words are timed (Support/LyricPieces.swift), and what a click on a line does. The views
// themselves are drawn and clicked in LyricLineTests.swift.

import XCTest
@testable import Jellyfesh

final class LyricPlacesTests: XCTestCase {
    private func rule(for lyrics: TimedLyrics, endMs: UInt32? = nil) -> LyricPlaces {
        LyricPlaces(lines: lyrics.document.lines, timeline: lyrics.timeline, endMs: endMs)
    }

    /// How the lines on show look at a time: + the current one, - sung, . to come.
    private func look(_ places: LyricPlaces, _ ms: UInt32) -> String {
        let place = places.place(atMs: ms)
        var look = ""
        for index in places.kinds.indices where places.kinds[index] != .end {
            switch place.role(of: index) {
            case .active: look += "+"
            case .sung: look += "-"
            case .upcoming: look += "."
            }
        }
        return look
    }

    // MARK: Between two lines

    func testTheLineJustSungStaysTheCurrentOneUntilTheNextBegins() {
        let places = rule(for: TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000), Fixture.line("Evening tide", 5_000, 7_000),
            Fixture.line("Night", 7_000, 9_000),
        ]))
        XCTAssertEqual(places.place(atMs: 999), .nowhere)
        XCTAssertEqual(look(places, 999), "...")
        XCTAssertEqual(look(places, 1_000), "+..")
        XCTAssertEqual(look(places, 2_999), "+..")
        // The gap from 3 to 5 seconds changes nothing.
        XCTAssertEqual(places.place(atMs: 4_999), places.place(atMs: 1_000))
        XCTAssertEqual(look(places, 4_999), "+..")
        XCTAssertEqual(look(places, 5_000), "-+.")
        XCTAssertEqual(look(places, 7_000), "--+")
    }

    func testALongGapDimsTheLineAndTheListStaysWhereItIs() {
        XCTAssertEqual(LyricPlaces.longGapMs, 8_000)
        let long = rule(for: TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000), Fixture.line("Evening tide", 11_000, 13_000),
        ]))
        XCTAssertEqual(look(long, 2_999), "+.")
        XCTAssertEqual(look(long, 3_000), "-.", "the lines sung stay dim: none looks as one to come")
        XCTAssertEqual(look(long, 10_999), "-.")
        XCTAssertEqual(long.scrollLine(at: long.place(atMs: 10_999)), 0, "nothing moves")
        XCTAssertEqual(look(long, 11_000), "-+")

        let shorter = rule(for: TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000), Fixture.line("Evening tide", 10_999, 13_000),
        ]))
        XCTAssertEqual(look(shorter, 10_998), "+.")
    }

    // MARK: Instrumentals the lyrics mark

    func testAMarkedInstrumentalIsTheCurrentLineAsDots() {
        XCTAssertEqual(LyricPlaces.markedGapMs, 4_000)
        let places = rule(for: TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000), Fixture.line("", 3_000, 7_000),
            Fixture.line("Evening tide", 7_000),
        ]))
        XCTAssertEqual(places.kinds, [.words, .dots, .words])
        XCTAssertEqual(look(places, 2_999), "+..")
        XCTAssertEqual(places.place(atMs: 3_000).line, 1)
        XCTAssertEqual(look(places, 3_000), "-+.")
        XCTAssertEqual(look(places, 7_000), "--+")
    }

    func testAShortMarkOnlySaysWhereTheLineBeforeItEnds() {
        let places = rule(for: TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000), Fixture.line("", 3_000, 6_900),
            Fixture.line("Evening tide", 6_900),
        ]))
        XCTAssertEqual(places.kinds, [.words, .end, .words], "it is not shown")
        XCTAssertEqual(places.rows, [0, 1, 1], "and takes no row of its own")
        XCTAssertEqual(places.place(atMs: 3_000).line, 0)
        XCTAssertEqual(look(places, 3_000), "+.")
        XCTAssertEqual(look(places, 6_899), "+.")
        XCTAssertEqual(look(places, 6_900), "-+")
    }

    func testAnInstrumentalStartsWhereTheLyricsPutIt() {
        let places = rule(for: TimedLyrics([
            Fixture.line("Morning light", 1_000, 2_000,
                         words: Fixture.words(["Morning", "light"], from: 1_000, each: 500)),
            Fixture.line("", 5_000, 12_000), Fixture.line("Evening tide", 12_000),
        ]))
        XCTAssertEqual(look(places, 2_000), "+..")
        XCTAssertEqual(look(places, 4_999), "+..")
        XCTAssertEqual(look(places, 5_000), "-+.")
        XCTAssertEqual(look(places, 12_000), "--+")
    }

    func testAGapHasOneRowOfDotsHoweverManyMarks() {
        let places = rule(for: TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000), Fixture.line("", 3_000, 6_000),
            Fixture.line("", 6_000, 12_000), Fixture.line("Evening tide", 12_000),
        ]))
        XCTAssertEqual(places.kinds, [.words, .dots, .end, .words])
        XCTAssertEqual(places.place(atMs: 6_000), places.place(atMs: 3_000))
        XCTAssertEqual(places.place(atMs: 11_999).line, 1)
    }

    func testAnInstrumentalMayComeFirst() {
        let intro = rule(for: TimedLyrics([Fixture.line("", 0, 9_000), Fixture.line("Morning light", 9_000)]))
        XCTAssertEqual(intro.kinds, [.dots, .words])
        XCTAssertEqual(look(intro, 0), "+.")

        let short = rule(for: TimedLyrics([Fixture.line("", 0, 2_000), Fixture.line("Morning light", 2_000)]))
        XCTAssertEqual(short.kinds, [.end, .words])
        XCTAssertNil(short.place(atMs: 0).line)
        XCTAssertEqual(look(short, 0), ".")
        XCTAssertEqual(short.scrollLine(at: short.place(atMs: 0)), 1, "the list waits at the first line on show")
    }

    func testALineOfBackgroundVocalsAloneIsNoInstrumental() {
        let places = rule(for: TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000),
            Fixture.line("", 3_000, 9_000, background: Fixture.words(["ooh"], from: 3_000, each: 1_000)),
            Fixture.line("Evening tide", 9_000, 11_000),
        ]))
        XCTAssertEqual(places.kinds, [.words, .words, .words])
    }

    // MARK: After the last line

    func testTheLastLineStaysToANearEndAndDimsBeforeAFarOne() {
        let song = TimedLyrics([
            Fixture.line("Morning light", 1_000, 3_000), Fixture.line("Evening tide", 4_000, 6_000),
        ])
        XCTAssertEqual(look(rule(for: song, endMs: 13_999), 13_998), "-+")
        XCTAssertEqual(look(rule(for: song, endMs: 14_000), 6_000), "--")
        XCTAssertEqual(rule(for: song, endMs: 14_000).place(atMs: 14_000).line, 1)
        XCTAssertEqual(look(rule(for: song), 6_000), "--", "an end that is not known is far")

        let open = TimedLyrics([Fixture.line("Morning light", 1_000, 3_000), Fixture.line("Evening tide", 3_000)])
        XCTAssertEqual(look(rule(for: open, endMs: 60_000), 59_999), "-+",
                       "a line without an end is sung to the song's")
    }

    func testNoDotsAfterTheLastLine() {
        let song = TimedLyrics([Fixture.line("Morning light", 1_000, 3_000), Fixture.line("", 3_000)])
        XCTAssertEqual(rule(for: song, endMs: 60_000).kinds, [.words, .end], "nothing more is coming")
        XCTAssertEqual(look(rule(for: song, endMs: 60_000), 2_999), "+")
        XCTAssertEqual(look(rule(for: song, endMs: 60_000), 3_000), "-")
        XCTAssertEqual(look(rule(for: song, endMs: 10_000), 9_999), "+")
    }

    // MARK: Two voices, and every change

    func testTheShorterOfTwoVoicesDoesNotLookLikeOneToCome() {
        let places = rule(for: TimedLyrics([
            Fixture.line("Morning light, morning light", 1_000, 9_000), Fixture.line("and evening", 3_000, 5_000),
            Fixture.line("Night", 12_000, 14_000),
        ]))
        XCTAssertEqual(look(places, 2_000), "+..")
        XCTAssertEqual(look(places, 4_000), "-+.")
        XCTAssertEqual(look(places, 6_000), "+-.", "back to the longer line; the shorter one is over")
        XCTAssertEqual(places.scrollLine(at: places.place(atMs: 6_000)), 0, "the one being sung, not the last begun")
        XCTAssertEqual(look(places, 9_500), "+-.")
        XCTAssertEqual(places.bar(atMs: 9_500).next, 2)
        XCTAssertEqual(look(places, 12_000), "--+")
    }

    func testThePlacesChangeOnlyWhereTheTimelineDoes() {
        // The views wake at the timeline's own changes (LyricsSchedule) and miss none of these.
        let songs = [
            TimedLyrics([
                Fixture.line("", 0, 9_000), Fixture.line("One", 9_000, 10_000), Fixture.line("", 10_000, 11_000),
                Fixture.line("Two", 11_000, 20_000), Fixture.line("", 20_000, 31_000),
                Fixture.line("Three", 31_000, 33_000), Fixture.line("", 33_000),
            ]),
            TimedLyrics([
                Fixture.line("One", 1_000, 9_000), Fixture.line("two", 3_000, 5_000),
                Fixture.line("Three", 12_000, 14_000), Fixture.line("Four", 30_000, 31_000),
            ]),
            TimedLyrics([
                Fixture.line("one two", 1_000, 2_000, words: Fixture.words(["one", "two"], from: 1_000, each: 500)),
                Fixture.line("three four", 4_000, 5_000,
                             words: Fixture.words(["three", "four"], from: 4_000, each: 400)),
                Fixture.line("five six", 20_000),
            ]),
        ]
        for song in songs {
            let places = rule(for: song, endMs: 40_000)
            var changes = 0
            for ms in UInt32(1)...40_000 where places.place(atMs: ms) != places.place(atMs: ms - 1) {
                changes += 1
                XCTAssertEqual(song.timeline.nextChange(afterMs: ms - 1), ms)
            }
            XCTAssertGreaterThan(changes, 3)
        }
    }

    func testLyricsWithoutTimesHaveNoPlaces() {
        let places = rule(for: TimedLyrics([Fixture.line("One", nil), Fixture.line("Two", nil)]), endMs: 60_000)
        XCTAssertEqual(places.place(atMs: 10_000), .nowhere)
        XCTAssertNil(places.bar(atMs: 10_000).line)
    }

    // MARK: The one-line views

    func testTheBarIsTheCoresWhereTheLyricsMarkNothing() {
        let song = TimedLyrics([
            Fixture.line("one two", 1_000, 2_000, words: Fixture.words(["one", "two"], from: 1_000, each: 500)),
            Fixture.line("three four", 4_000, 5_000, words: Fixture.words(["three", "four"], from: 4_000, each: 400)),
            Fixture.line("five six", 8_000),
        ])
        let places = rule(for: song)
        for ms in stride(from: UInt32(0), through: 9_000, by: 125) {
            XCTAssertEqual(places.bar(atMs: ms), song.timeline.bar(atMs: ms), "at \(ms)")
        }
    }

    func testTheBarKeepsTheLineAllOfItSungThroughTheMarkForItsEnd() {
        let places = rule(for: TimedLyrics([
            Fixture.line("one two", 1_000, 2_000, words: Fixture.words(["one", "two"], from: 1_000, each: 500)),
            Fixture.line("", 2_000, 4_000), Fixture.line("three", 4_000),
        ]))
        XCTAssertEqual(places.bar(atMs: 1_750), LyricsBarState(line: 0, next: 2, words: [1, 0.5], lineProgress: 0.75))
        XCTAssertEqual(places.bar(atMs: 3_000), LyricsBarState(line: 0, next: 2, words: [1, 1], lineProgress: 1))
        XCTAssertEqual(places.bar(atMs: 4_000).line, 2)
        XCTAssertNil(places.bar(atMs: 4_000).next)
    }

    func testTheBarShowsAnInstrumentalWithTheNextLine() {
        let places = rule(for: TimedLyrics([
            Fixture.line("One", 1_000, 3_000), Fixture.line("", 3_000, 12_000), Fixture.line("Two", 12_000),
        ]))
        XCTAssertNil(places.bar(atMs: 500).line)
        XCTAssertEqual(places.bar(atMs: 500).next, 0)
        XCTAssertEqual(places.bar(atMs: 5_000).line, 1)
        XCTAssertEqual(places.kinds[1], .dots)
        XCTAssertEqual(places.bar(atMs: 5_000).next, 2)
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
        XCTAssertEqual(line.sung([0, 0, 0, 0]), [])
        XCTAssertEqual(line.sung([0.5, 0, 0, 0]), [CGRect(x: -20, y: -20, width: 60, height: 64)])
        XCTAssertEqual(line.sung([1, 0, 0, 0]), [CGRect(x: -20, y: -20, width: 110, height: 64)],
                       "the space after a word goes with it")
        XCTAssertEqual(line.sung([1, 0.25, 0, 0]), [CGRect(x: -20, y: -20, width: 130, height: 64)])
    }

    func testARowIsFilledBeforeTheNextAndTheyMeetHalfway() throws {
        let line = try wrapped()
        let first = CGRect(x: -20, y: -20, width: 220, height: 64)
        XCTAssertEqual(line.sung([1, 1, 0, 0]), [first])
        XCTAssertEqual(line.sung([1, 1, 0.5, 0]), [first, CGRect(x: -20, y: 44, width: 70, height: 64)])
        XCTAssertEqual(line.sung([1, 1, 1, 1]), [first, CGRect(x: -20, y: 44, width: 220, height: 64)],
                       "all of the line, and no point twice")
    }

    func testAWordBrokenOverRowsFillsOneAfterTheOther() throws {
        let line = try XCTUnwrap(LyricSweepGeometry(rows: [
            Row(minY: 0, maxY: 40, runs: [word(0, 0, 300)]), Row(minY: 48, maxY: 88, runs: [word(0, 0, 100)]),
        ]))
        let first = CGRect(x: -20, y: -20, width: 340, height: 64)
        XCTAssertEqual(line.sung([0.5]), [CGRect(x: -20, y: -20, width: 220, height: 64)])
        XCTAssertEqual(line.sung([0.75]), [first])
        XCTAssertEqual(line.sung([0.875]), [first, CGRect(x: -20, y: 44, width: 70, height: 64)])
        XCTAssertEqual(line.sung([1]), [first, CGRect(x: -20, y: 44, width: 340, height: 64)])
    }

    func testAWordThatReadsFromTheRightFillsFromTheRight() throws {
        let line = try XCTUnwrap(LyricSweepGeometry(rows: [
            Row(minY: 0, maxY: 40, runs: [word(0, 0, 50), gap(after: 0, 50, 60), word(1, 60, 120, rightToLeft: true),
                                          gap(after: 1, 120, 130), word(2, 130, 200)]),
        ]))
        XCTAssertEqual(line.sung([1, 0.5, 0]), [CGRect(x: -20, y: -20, width: 80, height: 80),
                                                CGRect(x: 90, y: -20, width: 30, height: 80)])
        XCTAssertEqual(line.sung([1, 1, 0]), [CGRect(x: -20, y: -20, width: 150, height: 80)])
        XCTAssertEqual(line.sung([1, 1, 0.5]), [CGRect(x: -20, y: -20, width: 185, height: 80)])
    }

    func testTextBeforeTheFirstWordLightsWithTheLine() throws {
        let line = try XCTUnwrap(LyricSweepGeometry(rows: [
            Row(minY: 0, maxY: 40, runs: [gap(after: -1, 0, 30), word(0, 30, 90)]),
        ]))
        XCTAssertEqual(line.sung([0]), [CGRect(x: -20, y: -20, width: 50, height: 80)])
        XCTAssertEqual(line.sung([0.5]), [CGRect(x: -20, y: -20, width: 80, height: 80)])
        XCTAssertNil(LyricSweepGeometry(rows: []), "nothing was laid out")
    }

    func testOnlyTheCurrentLineIsSweptWhileWordsAreToCome() {
        let song = TimedLyrics([
            Fixture.line("one two", 1_000, 3_000, words: Fixture.words(["one", "two"], from: 1_000, each: 500)),
            Fixture.line("three", 3_000, 4_000),
            Fixture.line("أربعة", 4_000, 5_000, words: Fixture.words(["أربعة"], from: 4_000, each: 1_000),
                         direction: .rightToLeft),
        ])
        let lines = song.document.lines
        let places = LyricPlaces(lines: lines, timeline: song.timeline, endMs: nil)
        func sweep(_ index: Int, _ ms: UInt32, moving: Bool = true) -> LyricSweep? {
            LyricSweep(line: lines[index], index: index, places: places, atMs: ms, moving: moving)
        }
        XCTAssertNil(sweep(0, 999), "it has not begun")
        XCTAssertEqual(sweep(0, 1_250)?.drawn, [0.5, 0])
        XCTAssertEqual(sweep(0, 1_250)?.live, true)
        XCTAssertEqual(sweep(0, 1_250)?.fills(atMs: 1_375), [0.75, 0], "each frame reads its own time")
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
        let places = LyricPlaces(lines: song.document.lines, timeline: song.timeline, endMs: nil)
        let sweep = LyricSweep(line: song.document.lines[0], index: 0, places: places, atMs: 1_500, moving: true)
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
