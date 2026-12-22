// Trying looks (ADR-0046): the trial bar's rules, Keep (with the Pro sheet for a Pro look while Pro
// is off) and Undo, leaving the page, the looks Settings › Appearance tries instead of saving,
// Customize's settings tried before they are kept, and the conversions of the core's types.

import XCTest
import JellyfeshFFI
@testable import Jellyfesh

@MainActor
final class TrialTests: XCTestCase {
    private func trial(version: UInt64 = 1, active: Bool = true, needsPro: Bool = false, plugin: String? = nil,
                       json: String? = nil) -> TrialState {
        let change: TrialChangeKind = plugin == nil ? .theme : .plugin
        return TrialState(version: version, active: active, changes: active ? [change] : [], plugin: plugin,
                          pluginSettingsJSON: json, needsPro: needsPro, keeping: false)
    }

    func testTheBarShowsWhileLooksAreTried() {
        XCTAssertNil(TrialRules.note(.none))
        XCTAssertEqual(TrialRules.note(trial()), .keepOrUndo)
        XCTAssertEqual(TrialRules.note(trial(needsPro: true)), .needsPro)
        XCTAssertEqual(TrialRules.keep(trial()), .save)
        XCTAssertEqual(TrialRules.keep(trial(needsPro: true)), .proSheet)
    }

    func testKeepOpensTheProSheetOnlyForAProLookWhileProIsOff() {
        let client = FakeCoreClient()
        let store = TrialStore(client: client)
        var sheets = 0
        store.apply(trial(needsPro: true))
        XCTAssertEqual(store.note, .needsPro)
        store.keep { sheets += 1 }
        XCTAssertEqual(sheets, 1)
        // The core is told too: it keeps the trial once a code turns Pro on.
        XCTAssertEqual(client.sent, [.keepTrial])
        store.apply(trial(version: 2))
        store.keep { sheets += 1 }
        XCTAssertEqual(sheets, 1, "a free look is kept without the sheet")
        XCTAssertEqual(client.sent, [.keepTrial, .keepTrial])
    }

    func testLeavingThePageUndoesWhatWasNotKept() {
        let client = FakeCoreClient()
        let store = TrialStore(client: client)
        store.leave()
        XCTAssertTrue(client.sent.isEmpty, "nothing tried, nothing to undo")
        store.apply(trial())
        store.leave()
        XCTAssertEqual(client.sent, [.undoTrial])
        store.apply(trial(version: 2, active: false))
        XCTAssertNil(store.note)
    }

    func testAnOlderSliceIsIgnoredAndChangesAreReported() {
        let store = TrialStore(client: FakeCoreClient())
        var reported: [(TrialState, TrialState)] = []
        store.onChange = { before, after in reported.append((before, after)) }
        store.apply(trial(version: 3))
        store.apply(trial(version: 2, active: false))
        XCTAssertTrue(store.state.active)
        store.apply(trial(version: 3))
        XCTAssertEqual(reported.count, 1, "the same slice again is no change")
        XCTAssertEqual(reported.first?.0, TrialState.none)
    }

    func testAppearanceTriesLooksInsteadOfSavingThem() {
        let client = FakeCoreClient()
        let settings = SettingsStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        var shown: [AppearanceOption] = []
        settings.onChange = { shown.append($0.appearance) }
        settings.tryLooks { $0.appearance = .dark }
        XCTAssertEqual(settings.current.appearance, .dark, "the page shows the tried look at once")
        XCTAssertEqual(shown, [.dark], "and the app applies it")
        guard case .trySettings(let tried) = client.sent.last else {
            return XCTFail("tried, not saved: \(client.sent)")
        }
        XCTAssertEqual(tried.appearance, .dark)
        XCTAssertFalse(client.sent.contains { if case .setSettings = $0 { return true } else { return false } })
        settings.tryLooks { $0.appearance = .dark }
        XCTAssertEqual(client.sent.count, 1, "the same look is not tried again")
    }

    func testCustomizesSettingsAreTriedBeforeTheyAreKept() {
        let client = FakeCoreClient()
        let store = SourcesStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        var customize = Fixture.plugin(LookStore.customizeID, methods: [], settings: #"{"density":"standard"}"#)
        customize.capabilities = ["appearance"]
        customize.isExtension = true
        customize.requiresPro = true
        let source = Fixture.plugin(settings: "{}")
        store.apply(SourcesState(version: 1, plugins: [source, customize], allowCommunity: false))
        var current = TrialState.none
        store.trialState = { current }
        XCTAssertTrue(store.triesSettings(customize.id))
        XCTAssertFalse(store.triesSettings(source.id), "a source's settings are saved at once")

        store.setSetting(customize.id, key: "density", value: .string("compact"))
        XCTAssertEqual(client.sent.last, .tryPluginSettings(id: customize.id, json: #"{"density":"compact"}"#))

        // The core tries them: the form shows them in place of the stored ones.
        let before = current
        current = trial(needsPro: true, plugin: customize.id, json: #"{"density":"compact"}"#)
        store.trialChanged(before: before, after: current)
        XCTAssertEqual(store.shownSettingsJSON(of: customize), #"{"density":"compact"}"#)
        XCTAssertEqual(store.shownSettingsJSON(of: source), "{}")

        // Undo: the stored settings show again, and the next change builds on them.
        let tried = current
        current = trial(version: 2, active: false)
        store.trialChanged(before: tried, after: current)
        XCTAssertEqual(store.shownSettingsJSON(of: customize), #"{"density":"standard"}"#)
        store.setSetting(customize.id, key: "highlight", value: .string("accent"))
        XCTAssertEqual(client.sent.last,
                       .tryPluginSettings(id: customize.id, json: #"{"density":"standard","highlight":"accent"}"#))

        // Reset to Defaults is tried like any change; a source's settings are still saved.
        store.resetSettings(customize.id)
        XCTAssertEqual(client.sent.last, .tryPluginSettings(id: customize.id, json: "{}"))
        store.setSetting(source.id, key: "quality", value: .string("high"))
        XCTAssertEqual(client.sent.last, .setPluginSettings(id: source.id, json: #"{"quality":"high"}"#))
    }

    func testTheCoresTrialTypesConvert() {
        let snapshot = TrialSnapshot(version: 4, active: true, changes: [.glassStyle, .backdrop, .plugin],
                                     plugin: "org.jellyfesh.customize", pluginSettingsJson: #"{"glass":1}"#,
                                     needsPro: true, keeping: false)
        let state = TrialState(snapshot)
        XCTAssertEqual(state.changes, [.glassStyle, .backdrop, .plugin])
        XCTAssertEqual(state.plugin, "org.jellyfesh.customize")
        XCTAssertEqual(state.pluginSettingsJSON, #"{"glass":1}"#)
        XCTAssertTrue(state.needsPro)
        XCTAssertEqual(CoreEvent(Event.trial(snapshot: snapshot)), .trial(state))
        XCTAssertEqual(CoreCommand.tryPluginSettings(id: "p", json: "{}").ffi,
                       .tryPluginSettings(id: "p", settingsJson: "{}"))
        XCTAssertEqual(CoreCommand.keepTrial.ffi, .keepTrial)
        XCTAssertEqual(CoreCommand.undoTrial.ffi, .undoTrial)
        XCTAssertEqual(CoreCommand.trySettings(.defaults).ffi, .trySettings(settings: AppSettings.defaults.ffi))
    }
}
