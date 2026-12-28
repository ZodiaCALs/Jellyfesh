// The lyrics views' rules (docs/macos.md, "Lyrics"): which line is the current one between two lines
// (Support/LyricPlaces.swift, the same cases as the other apps' tests).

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
