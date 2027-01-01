// The lyrics' own look (ADR-0059): the rows of the lyrics' menu and of Settings › Appearance › Lyrics, what each does in
// either place, what Reset to Defaults puts back, where the menu stands over Now Playing, and what closes it. The words
// as they are sung are in LyricsTests.swift and LyricLineTests.swift.

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

@MainActor
final class LyricsLookTests: XCTestCase {
    private let client = FakeCoreClient()
    private lazy var settings = SettingsStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
    private let look = LookStore()
    private lazy var pro = ProStore(client: client, tracker: CommandTracker())

    private func editor(tries: Bool = false) -> LyricsLookEditor {
        LyricsLookEditor(settings: settings, look: look, pro: pro, tries: tries)
    }

    private func activatePro() {
        var active = ProState.inactive
        active.version = 1
        active.active = true
        active.origin = .preview
        pro.apply(active)
    }

    // MARK: The rows

    func testTheRowsStandInTheirOrder() {
        var settings = AppSettings.defaults
        XCTAssertEqual(LyricsLookRow.shown(settings), [
            .size, .font, .weight, .colour, .wordByWord, .wordsRise, .longNotesGrow, .estimate, .alignment, .translations,
            .romanization, .gradual,
        ])
        settings.wordByWord = false
        XCTAssertEqual(LyricsLookRow.shown(settings), [
            .size, .font, .weight, .colour, .wordByWord, .alignment, .translations, .romanization, .gradual, .reset,
        ], "nothing to say about words that light with their line, and something to put back")
    }

    func testWhatIsPutBackIsTheLyricsLookAndNothingElse() {
        let changes: [(inout AppSettings) -> Void] = [
            { $0.lyricsScale = 1.5 }, { $0.lyricsFont = "serif" }, { $0.lyricsWeight = .heavy },
            { $0.lyricsColour = .custom(rgb: 0xFF9F0A) }, { $0.wordByWord = false }, { $0.wordRise = false },
            { $0.wordGrow = false }, { $0.wordEstimate = true }, { $0.lyricsAlign = .center }, { $0.showTranslation.toggle() },
            { $0.showRomanization.toggle() }, { $0.lyricsGradual.toggle() },
        ]
        XCTAssertFalse(AppSettings.defaults.hasOwnLyricsLook)
        for (index, change) in changes.enumerated() {
            var settings = AppSettings.defaults
            change(&settings)
            XCTAssertTrue(settings.hasOwnLyricsLook, "change \(index)")
            settings.resetLyricsLook()
            XCTAssertEqual(settings, .defaults, "change \(index)")
        }
        var settings = AppSettings.defaults
        settings.showLyricsBar.toggle()
        settings.appearance = .dark
        XCTAssertFalse(settings.hasOwnLyricsLook, "the lyrics bar and the theme are other things")
        settings.lyricsScale = 2
        let others = settings
        settings.resetLyricsLook()
        XCTAssertEqual(settings.appearance, others.appearance)
        XCTAssertEqual(settings.showLyricsBar, others.showLyricsBar)
    }

    // MARK: What they do

    func testTheMenuSavesAndSettingsTries() {
        editor().change { $0.lyricsScale = 1.2 }
        guard case .setSettings(let saved) = client.sent.last else { return XCTFail("saved at once: \(client.sent)") }
        XCTAssertEqual(saved.lyricsScale, 1.2)
        editor(tries: true).change { $0.lyricsFont = "serif" }
        guard case .trySettings(let tried) = client.sent.last else { return XCTFail("tried first: \(client.sent)") }
        XCTAssertEqual(tried.lyricsFont, "serif")
    }

    func testWeightAndColourAreJellyfeshPros() {
        editor().choose(weight: .heavy)
        editor().choose(colour: .accent)
        XCTAssertTrue(client.sent.isEmpty, "nothing changes without it")
        XCTAssertTrue(pro.sheetShown, "its sheet opens")

        pro.sheetShown = false
        editor(tries: true).choose(weight: .heavy)
        XCTAssertFalse(pro.sheetShown, "in Settings a look is tried without it; Keep asks")
        guard case .trySettings(let tried) = client.sent.last else { return XCTFail("tried: \(client.sent)") }
        XCTAssertEqual(tried.lyricsWeight, .heavy)

        activatePro()
        editor().choose(colour: .custom(rgb: 0x64D2FF))
        guard case .setSettings(let saved) = client.sent.last else { return XCTFail("saved: \(client.sent)") }
        XCTAssertEqual(saved.lyricsColour, .custom(rgb: 0x64D2FF))
    }

    func testTheArrowsChangeARow() {
        activatePro()
        let editor = editor()
        editor.step(.size, by: 1)
        XCTAssertEqual(settings.current.lyricsScale, 1.05, accuracy: 1e-5)
        editor.step(.size, by: -1)
        editor.step(.size, by: -1)
        XCTAssertEqual(settings.current.lyricsScale, 0.95, accuracy: 1e-5)
        editor.change { $0.lyricsScale = 2 }
        editor.step(.size, by: 1)
        XCTAssertEqual(settings.current.lyricsScale, 2, "no further than it goes")

        // From what is drawn: the look's weight and colour, which are nobody's choice yet.
        editor.step(.weight, by: 1)
        XCTAssertEqual(settings.current.lyricsWeight, .heavy)
        editor.step(.colour, by: 1)
        XCTAssertEqual(settings.current.lyricsColour, .accent)
        editor.step(.alignment, by: 1)
        XCTAssertEqual(settings.current.lyricsAlign, .center)
        editor.step(.alignment, by: -1)
        XCTAssertEqual(settings.current.lyricsAlign, .start)

        for row in LyricsLookRow.allCases {
            guard let flag = row.flag else { continue }
            editor.step(row, by: 1)
            XCTAssertTrue(settings.current[keyPath: flag], "\(row) on")
            editor.step(row, by: -1)
            XCTAssertFalse(settings.current[keyPath: flag], "\(row) off")
        }
    }

    func testReturnTurnsASwitchOverAndResets() {
        let editor = editor()
        XCTAssertTrue(editor.press(.wordByWord))
        XCTAssertFalse(settings.current.wordByWord)
        XCTAssertTrue(editor.press(.reset))
        XCTAssertEqual(settings.current, .defaults)
        for row in [LyricsLookRow.size, .font, .weight, .colour, .alignment] {
            XCTAssertFalse(editor.press(row), "\(row) has nothing to turn over")
        }
    }

    func testTheColourBesideOneOfTheirOwnIsTheLast() {
        let offered = LyricsColours.offered
        XCTAssertEqual(offered.count, 10)
        XCTAssertEqual(Set(offered).count, 10)
        XCTAssertNil(LyricsLookEditor.beside(offered[0], in: offered, by: -1))
        XCTAssertNil(LyricsLookEditor.beside(offered[9], in: offered, by: 1))
        XCTAssertEqual(LyricsLookEditor.beside(LookHighlight.custom(rgb: 1), in: offered, by: -1), offered[9])
        XCTAssertTrue(LyricsColours.isOwn(.custom(rgb: 1)))
        XCTAssertFalse(offered.contains(where: LyricsColours.isOwn))
        XCTAssertEqual(Set(offered.map(LyricsColours.name(of:))).count, 10, "each has a name of its own")
    }

    func testTheFontsAreCustomizesAndTheAppsOwn() {
        XCTAssertEqual(LyricsFontChoice.presets.compactMap(\.value.stringValue), ["", "system", "rounded", "serif", "mono"])
        XCTAssertNil(LyricsFontChoice.setting(LyricsFontChoice.same), "the app's own font is no choice")
        XCTAssertEqual(LyricsFontChoice.setting("Charter"), "Charter")
        let list = FontChoices.list(presets: LyricsFontChoice.presets, installed: ["Avenir", "Charter", "serif"], query: "")
        XCTAssertEqual(list.values, ["", "system", "rounded", "serif", "mono", "Avenir", "Charter"])
        XCTAssertEqual(FontChoices.list(presets: LyricsFontChoice.presets, installed: ["Avenir", "Charter"], query: "char").values,
                       ["Charter"])
    }

    // MARK: Words that are only estimated

    func testLyricsWithTimesForLinesOnlySaySo() {
        let store = LyricsStore()
        XCTAssertFalse(store.hasLines)
        XCTAssertFalse(store.linesOnly)
        let found = TimedLyrics([Fixture.line("Morning light", 1_000, 3_000), Fixture.line("Night", 3_000, 5_000)])
        var state = LyricsState(uid: 1, document: found.document, timeline: found.timeline)
        store.apply(state)
        XCTAssertTrue(store.hasLines)
        XCTAssertTrue(store.linesOnly)
        // Their words are a guess now; what was found is still timed by the line.
        state.document?.timing = .word
        state.estimated = true
        XCTAssertEqual(state.timing, .line)
        state.estimated = false
        XCTAssertEqual(state.timing, .word)
        store.apply(LyricsState(uid: 2))
        XCTAssertFalse(store.hasLines)
    }

    // MARK: Where the menu stands

    func testTheMenuLeavesTheLyricsInSight() {
        for height in [CGFloat(520), 684, 760, 1_000, 1_400] {
            for width in stride(from: CGFloat(600), through: 2_400, by: 20) {
                let narrow = width <= ShellLayout.narrowMax
                for layout in [LookNowPlayingLayout.stage, .lyrics, .artwork] {
                    let arrangement = LuminousGeometry.nowPlayingArrangement(layout, panel: .lyrics, narrow: narrow)
                    let place = LuminousGeometry.lookMenu(arrangement, width: width, height: height)
                    let at = "\(layout) \(Int(width)) × \(Int(height))"
                    XCTAssertGreaterThanOrEqual(place.x, 12, at)
                    XCTAssertLessThanOrEqual(place.x + place.width, width - 12, at)
                    XCTAssertGreaterThan(place.most, 0, at)
                    let top = place.low ? place.y - place.most : place.y
                    XCTAssertGreaterThanOrEqual(top, LuminousGeometry.stageBarHeight, "\(at): under the bar")
                    XCTAssertLessThanOrEqual(top + place.most, height - LuminousGeometry.dockMargin - LuminousGeometry.dockHeight,
                                             "\(at): over the dock")
                    guard arrangement != .cover else {
                        XCTAssertFalse(place.low, "\(at): the line being sung is at the foot of the page")
                        continue
                    }
                    let spaces = LuminousGeometry.stageSpaces(arrangement, width: width)
                    let cover = arrangement == .stage ? LuminousGeometry.stageArtworkSide(width: width, height: height)
                        : LuminousGeometry.cornerCover
                    let lyrics = spaces.margin + cover + spaces.between
                    if place.low {
                        // The line being sung stands at 38 % of the pane.
                        let pane = height - LuminousGeometry.stageBarHeight - LuminousGeometry.dockMargin
                            - LuminousGeometry.dockHeight - Tokens.Space.s2 - Tokens.Space.s5
                        XCTAssertGreaterThan(top, LuminousGeometry.stageBarHeight + Tokens.Space.s2
                            + pane * Tokens.Lyrics.anchorPosition, "\(at): under the line being sung")
                    } else if place.x < lyrics {
                        XCTAssertLessThanOrEqual(place.x + place.width, lyrics, "\(at): before them")
                    } else {
                        XCTAssertGreaterThanOrEqual(place.x - lyrics, LuminousGeometry.lookMenuBeside, "\(at): over their ends")
                    }
                }
            }
        }
        XCTAssertFalse(LuminousGeometry.lookMenu(.stage, width: 1_180, height: 760).low, "over the artwork in the window's own size")
        XCTAssertTrue(LuminousGeometry.lookMenu(.widePane, width: 600, height: 760).low, "on the dock in the smallest")
    }

    // MARK: What closes it

    func testEscGoesBackOneStepAtATime() {
        let router = Router()
        XCTAssertFalse(router.leaveLyricsLook(), "there is none")
        router.showNowPlaying(true, panel: .lyrics)
        router.lyricsLook = .fonts
        XCTAssertTrue(router.leaveLyricsLook())
        XCTAssertEqual(router.lyricsLook, .rows)
        XCTAssertTrue(router.leaveLyricsLook())
        XCTAssertNil(router.lyricsLook)
        XCTAssertFalse(router.leaveLyricsLook())

        router.lyricsLook = .rows
        router.showNowPlaying(false)
        XCTAssertNil(router.lyricsLook, "it goes with Now Playing")
    }

    // MARK: The slider

    private func slider(_ changes: @escaping (Double) -> Void) -> SteppedSlider {
        let slider = SteppedSlider(frame: NSRect(x: 0, y: 0, width: 200, height: 24))
        slider.minValue = 0.6
        slider.maxValue = 2
        slider.step = 0.05
        slider.home = 1
        slider.says = { "\(Int(($0 * 100).rounded()))" }
        slider.onChange = changes
        slider.show(1.3)
        return slider
    }

    func testTheSliderGoesByStepsWithoutMarks() {
        var changes: [Double] = []
        let slider = slider { changes.append($0) }
        XCTAssertEqual(slider.numberOfTickMarks, 0)
        slider.doubleValue = 1.31
        slider.sendAction(slider.action, to: slider.target)
        XCTAssertEqual(slider.doubleValue, 1.3, accuracy: 1e-9, "the knob stays on its step")
        XCTAssertTrue(changes.isEmpty)
        slider.doubleValue = 1.34
        slider.sendAction(slider.action, to: slider.target)
        slider.sendAction(slider.action, to: slider.target)
        XCTAssertEqual(changes.count, 1, "and each step is said once")
        XCTAssertEqual(changes.last ?? 0, 1.35, accuracy: 1e-9)
        XCTAssertTrue(slider.accessibilityPerformIncrement())
        XCTAssertEqual(changes.last ?? 0, 1.4, accuracy: 1e-9)
        XCTAssertTrue(slider.accessibilityPerformDecrement())
        XCTAssertEqual(changes.last ?? 0, 1.35, accuracy: 1e-9)
    }

    func testADoubleClickOnTheSliderIsAHundredPerCent() throws {
        var changes: [Double] = []
        let slider = slider { changes.append($0) }
        let second = try XCTUnwrap(NSEvent.mouseEvent(with: .leftMouseDown, location: NSPoint(x: 150, y: 12), modifierFlags: [],
                                                      timestamp: 0, windowNumber: 0, context: nil, eventNumber: 0, clickCount: 2,
                                                      pressure: 1))
        slider.mouseDown(with: second)
        XCTAssertEqual(slider.doubleValue, 1, accuracy: 1e-9)
        XCTAssertEqual(changes, [1])
    }

    func testTheArrowKeysMoveTheSlider() throws {
        var changes: [Double] = []
        let slider = slider { changes.append($0) }
        func key(_ code: UInt16, _ character: Int) throws -> NSEvent {
            let typed = String(UnicodeScalar(UInt32(character))!)
            return try XCTUnwrap(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0,
                                                  context: nil, characters: typed, charactersIgnoringModifiers: typed,
                                                  isARepeat: false, keyCode: code))
        }
        slider.keyDown(with: try key(124, NSRightArrowFunctionKey))
        XCTAssertEqual(changes.last ?? 0, 1.35, accuracy: 1e-9)
        slider.keyDown(with: try key(123, NSLeftArrowFunctionKey))
        slider.keyDown(with: try key(123, NSLeftArrowFunctionKey))
        XCTAssertEqual(changes.last ?? 0, 1.25, accuracy: 1e-9)
    }
}
