// Now Playing's names and buttons (Stores/NowPlayingNames.swift, ADR-0038): where each name leads,
// when Show Translations shows, and how the vinyl record turns.

import XCTest
@testable import Jellyfesh

final class NowPlayingNamesTests: XCTestCase {
    func testEachNameWithAPageOpensIt() {
        guard case .artist(let artist) = NowPlayingNames.route(for: .artist(id: 7), title: "Invented Singer") else {
            return XCTFail("the library's artist page")
        }
        XCTAssertEqual(artist.id, 7)
        XCTAssertEqual(artist.name, "Invented Singer")
        guard case .album(let album) = NowPlayingNames.route(for: .album(id: 3), title: "Night Swim") else {
            return XCTFail("the library's album page")
        }
        XCTAssertEqual(album.id, 3)
        XCTAssertEqual(album.title, "Night Swim")
        guard case .browse(let plugin, let node, let title, _, let item, _) =
            NowPlayingNames.route(for: .source(plugin: "org.example.music", kind: .artist, id: "ar9"), title: "Guest")
        else {
            return XCTFail("the source's artist page")
        }
        XCTAssertEqual(plugin, "org.example.music")
        XCTAssertEqual(node, "ar9")
        XCTAssertEqual(title, "Guest")
        XCTAssertEqual(item?.kind, .artist)
        XCTAssertNil(NowPlayingNames.route(for: .track(id: 1), title: "Song"), "only artists and albums")
        XCTAssertNil(NowPlayingNames.route(for: .source(plugin: "p", kind: .playlist, id: "x"), title: "List"))
    }

    private func document(_ tracks: [LyricsAuxTrack]) -> LyricsDocument {
        LyricsDocument(language: "ja", timing: .line, lines: [], tracks: tracks, format: "lrc", origin: nil)
    }

    func testTranslationsShowWithATranslatedLine() {
        XCTAssertTrue(NowPlayingNames.hasTranslation(document([LyricsAuxTrack(kind: .translation, language: "en", lines: [0: "A line"])])))
        XCTAssertFalse(NowPlayingNames.hasTranslation(document([LyricsAuxTrack(kind: .translation, language: "en", lines: [:])])))
        XCTAssertFalse(NowPlayingNames.hasTranslation(document([LyricsAuxTrack(kind: .romanization, language: nil, lines: [0: "ra"])])))
        XCTAssertFalse(NowPlayingNames.hasTranslation(document([])))
        XCTAssertFalse(NowPlayingNames.hasTranslation(nil))
    }

    func testTheRecordTurnsOnlyWhileShownPlayingAndMotionIsAllowed() {
        XCTAssertTrue(VinylMotion.turns(vinyl: true, playing: true, reduceMotion: false))
        XCTAssertFalse(VinylMotion.turns(vinyl: false, playing: true, reduceMotion: false))
        XCTAssertFalse(VinylMotion.turns(vinyl: true, playing: false, reduceMotion: false))
        XCTAssertFalse(VinylMotion.turns(vinyl: true, playing: true, reduceMotion: true))
    }

    func testOneTurnEveryTenSecondsHeldWhilePaused() {
        let start = Date(timeIntervalSinceReferenceDate: 1_000)
        var spin = VinylSpin()
        spin.setTurning(true, at: start)
        XCTAssertEqual(spin.angle(at: start.addingTimeInterval(2.5)), 90, accuracy: 1e-6)
        XCTAssertEqual(spin.angle(at: start.addingTimeInterval(12.5)), 90, accuracy: 1e-6)
        spin.setTurning(false, at: start.addingTimeInterval(5))
        XCTAssertEqual(spin.angle(at: start.addingTimeInterval(60)), 180, accuracy: 1e-6, "still while paused")
        spin.setTurning(true, at: start.addingTimeInterval(60))
        XCTAssertEqual(spin.angle(at: start.addingTimeInterval(62.5)), 270, accuracy: 1e-6)
        XCTAssertEqual(spin.angle(at: start.addingTimeInterval(59)), 180, accuracy: 1e-6, "never backwards")
    }

    func testTheGroovesRunFromTheLabelToTheRimAtLeastTwoPointsApart() {
        let radii = VinylMotion.grooveRadii(diameter: 500)
        XCTAssertEqual(radii[0], 500 * (VinylMotion.label / 2 + 0.02), accuracy: 1e-6)
        XCTAssertLessThanOrEqual(radii.last ?? 1_000, 240)
        XCTAssertEqual(radii[1] - radii[0], 6, accuracy: 1e-9) // 1.2 % of 500
        let small = VinylMotion.grooveRadii(diameter: 72)
        XCTAssertEqual(small[1] - small[0], 2, accuracy: 1e-9)
        XCTAssertTrue(VinylMotion.grooveRadii(diameter: 0).isEmpty)
    }
}
