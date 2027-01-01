// v0.2.0: what is new in the core's contract goes to it and back whole.

import JellyfeshFFI
import XCTest
@testable import Jellyfesh

final class V020ContractTests: XCTestCase {
    func testTheNewSettingsGoToTheCoreAndBack() {
        var settings = AppSettings.defaults
        XCTAssertEqual(AppSettings(settings.ffi), settings)
        settings.lyricsScale = 1.35
        settings.lyricsFont = "Charter"
        settings.lyricsWeight = .heavy
        settings.lyricsColour = .custom(rgb: 0xFF9F0A)
        settings.wordByWord = false
        settings.wordRise = false
        settings.wordGrow = false
        settings.wordEstimate = true
        settings.animations = .calm
        settings.proxy = ProxyOptions(mode: .custom, address: "socks5://127.0.0.1:1080", name: "ada", hasPassword: true)
        XCTAssertEqual(AppSettings(settings.ffi), settings)

        for weight in [LookLyricsWeight.regular, .medium, .semibold, .bold, .heavy] {
            settings.lyricsWeight = weight
            XCTAssertEqual(AppSettings(settings.ffi).lyricsWeight, weight)
        }
        for colour in [LookHighlight.artwork, .accent] {
            settings.lyricsColour = colour
            XCTAssertEqual(AppSettings(settings.ffi).lyricsColour, colour)
        }
        for animations in [AnimationsOption.lively, .calm, .off] {
            settings.animations = animations
            XCTAssertEqual(AppSettings(settings.ffi).animations, animations)
        }
        for mode in [ProxyModeOption.system, .none, .custom] {
            settings.proxy.mode = mode
            XCTAssertEqual(AppSettings(settings.ffi).proxy.mode, mode)
        }
    }

    func testAnAppWithoutTheCoreHasTheCoresDefaults() {
        let defaults = AppSettings.defaults
        XCTAssertEqual(defaults.lyricsScale, 1)
        XCTAssertNil(defaults.lyricsFont)
        XCTAssertNil(defaults.lyricsWeight)
        XCTAssertNil(defaults.lyricsColour)
        XCTAssertTrue(defaults.wordByWord && defaults.wordRise && defaults.wordGrow)
        XCTAssertFalse(defaults.wordEstimate)
        XCTAssertEqual(defaults.animations, .lively)
        XCTAssertEqual(defaults.proxy, ProxyOptions())
    }

    func testThePasswordGoesOnItsOwn() {
        XCTAssertEqual(CoreCommand.setProxyPassword("word").ffi, .setProxyPassword(password: "word"))
    }

    func testLongNotesAreTheCores() {
        let timeline = LyricsTimeline(lineStarts: [0, 4_000], lineEnds: [4_000, 8_000], segmentStarts: [0, 4_000, 8_000],
                                      segmentLines: [0, 1, .max], wordOffsets: [0, 2, 3], wordStarts: [0, 1_000, 4_000],
                                      wordEnds: [1_000, 2_500, 8_000], wordHeld: [false, true, false])
        XCTAssertEqual(timeline.words(of: 0), 0..<2)
        XCTAssertEqual(timeline.words(of: 1), 2..<3)
        XCTAssertEqual(timeline.words(of: 2), 0..<0)
        XCTAssertEqual((0..<4).map(timeline.isHeld(word:)), [false, true, false, false])
    }
}
