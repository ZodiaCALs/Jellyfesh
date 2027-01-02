// Shortcut keys (ADR-0052; docs/shortcut-keys.md): what a key press is reported as, on keyboards of several
// languages; which presses the app takes and which it leaves to the menus, the controls and the sheets; the
// menus' keys; and recording a key in Customize's rows. The keys themselves, and which command one is for,
// are the core's, tested there.

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

/// The Mac's own keys, as the core lists them when nobody recorded any (the golden list of
/// core/jf-plugin-model/src/shortcuts/tests.rs), for tests and pictures without a core.
enum MacKeys {
    private static let table: [(KeyCommand, [String])] = [
        (.playPause, ["Space"]), (.stop, ["Cmd+."]), (.next, ["Cmd+Right"]), (.previous, ["Cmd+Left"]),
        (.skipForward, ["Shift+Right", "Cmd+Alt+Right"]), (.skipBack, ["Shift+Left", "Cmd+Alt+Left"]),
        (.volumeUp, ["Cmd+Up"]), (.volumeDown, ["Cmd+Down"]), (.mute, ["Cmd+Alt+Down"]), (.shuffle, []), (.repeat, []),
        (.like, []), (.nowPlaying, ["Cmd+L"]), (.lyrics, ["Cmd+Alt+L"]), (.queue, ["Cmd+Alt+U"]),
        (.translations, ["Cmd+Alt+T"]), (.desktopLyrics, []), (.miniPlayer, ["Cmd+Alt+M"]), (.refresh, ["Cmd+R"]),
        (.home, ["Cmd+1"]), (.forYou, []), (.albums, ["Cmd+2"]), (.artists, ["Cmd+3"]), (.songs, ["Cmd+4"]),
        (.playlists, ["Cmd+5"]), (.favourites, ["Cmd+6"]), (.downloads, ["Cmd+7"]), (.search, ["Cmd+F"]),
        (.sources, ["Cmd+8"]), (.settings, ["Cmd+,"]), (.back, ["Esc"]),
    ]

    static let own: [CommandKeys] = table.map { CommandKeys(command: $0.0, chords: $0.1.map(chord)) }

    /// A stored key with its parts and its caps in the Mac's order.
    static func chord(_ text: String) -> KeyChord {
        let parts = text.split(separator: "+").map(String.init)
        let key = parts.last ?? ""
        let symbols = ["Left": "←", "Right": "→", "Up": "↑", "Down": "↓"]
        let held = [("Ctrl", "⌃"), ("Alt", "⌥"), ("Shift", "⇧"), ("Cmd", "⌘")].filter { parts.dropLast().contains($0.0) }
        return KeyChord(caps: held.map(\.1) + [symbols[key] ?? key], text: text, ctrl: parts.contains("Ctrl"),
                        cmd: parts.contains("Cmd"), alt: parts.contains("Alt"), shift: parts.contains("Shift"), key: key,
                        whileTyping: parts.contains("Cmd"))
    }
}

final class KeyReadingTests: XCTestCase {
    /// What a layout types for a key: alone, with Shift, with ⌘, and with both.
    private func press(_ code: UInt16, _ held: NSEvent.ModifierFlags, alone: String, shifted: String = "",
                       command: String? = nil) -> ReportedKey {
        ReportedKey(code: code, held: held) { modifiers in
            if modifiers.contains(.command) { return command ?? alone }
            return modifiers.contains(.shift) ? shifted : alone
        }
    }

    func testKeysWithANameAreReportedByIt() {
        XCTAssertEqual(press(49, [], alone: " "), ReportedKey(key: "Space"))
        XCTAssertEqual(press(124, [.shift, .numericPad, .function], alone: "\u{F703}"), ReportedKey(shift: true, key: "Right"))
        XCTAssertEqual(press(53, .capsLock, alone: "\u{1B}"), ReportedKey(key: "Escape"), "Caps Lock changes nothing")
        XCTAssertEqual(press(96, .function, alone: "\u{F708}"), ReportedKey(key: "F5"))
        XCTAssertEqual(press(76, .numericPad, alone: "\u{3}"), ReportedKey(key: "Enter"))
        XCTAssertEqual(press(51, [], alone: "\u{7F}"), ReportedKey(key: "Backspace"))
    }

    func testACharacterIsWhatTheKeyTypesAloneNotWhatCame() {
        // ⇧1 on a US keyboard, which types "!".
        XCTAssertEqual(press(18, .shift, alone: "1", shifted: "!"),
                       ReportedKey(shift: true, key: "1", shifted: "!", latin: "1"))
        // ⌥K, which would type "˚".
        XCTAssertEqual(press(40, .option, alone: "k", shifted: "K"),
                       ReportedKey(alt: true, key: "k", shifted: "K", latin: "k"))
        // The digits of a French keyboard need Shift.
        XCTAssertEqual(press(18, .shift, alone: "&", shifted: "1"),
                       ReportedKey(shift: true, key: "&", shifted: "1", latin: "&"))
    }

    func testAnotherScriptSaysItsLatinLetterToo() {
        // The key of K on a Russian keyboard, which types Latin letters while ⌘ is down.
        XCTAssertEqual(press(40, [], alone: "л", shifted: "Л", command: "k"),
                       ReportedKey(key: "л", shifted: "Л", latin: "k"))
        XCTAssertEqual(press(40, .command, alone: "л", shifted: "Л", command: "k").key, "k", "the menus go by those")
    }

    func testAKeyThatTypesNothingByItselfHasNoCharacter() {
        XCTAssertEqual(press(33, [], alone: "", shifted: "").key, "", "a dead key")
        XCTAssertEqual(press(114, [], alone: "\u{F746}").key, "", "Help, which has AppKit's own number")
    }

    /// The same from real events of this machine's keyboard layout.
    func testAnEventIsReadByItsKeyCode() throws {
        func event(_ code: UInt16, _ characters: String, _ held: NSEvent.ModifierFlags) throws -> NSEvent {
            try XCTUnwrap(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: held, timestamp: 0,
                                           windowNumber: 0, context: nil, characters: characters,
                                           charactersIgnoringModifiers: characters, isARepeat: false, keyCode: code))
        }
        XCTAssertEqual(ReportedKey(event: try event(123, "\u{F702}", [.command, .option, .numericPad])),
                       ReportedKey(cmd: true, alt: true, key: "Left"))
        let letter = ReportedKey(event: try event(40, "K", [.command, .shift]))
        print("[keys] ⇧⌘K on this machine: \(letter)")
        XCTAssertTrue(letter.cmd && letter.shift)
        XCTAssertEqual(letter.key.lowercased(), "k")
    }
}

@MainActor
final class KeyMonitorTests: XCTestCase {
    private let client = FakeCoreClient()
    private var done: [KeyCommand] = []
    private var refuses: Set<KeyCommand> = []

    private func answers(_ model: AppModel) -> KeyMonitor.Answers {
        KeyMonitor.Answers(command: { [client] in client.command(for: $0, typing: $1) }, perform: { [unowned self] command, _ in
            guard !self.refuses.contains(command) else { return false }
            self.done.append(command)
            return true
        }, recorder: model.recorder)
    }

    private func takes(_ press: ReportedKey, repeated: Bool = false, typing: Bool = false,
                       in place: KeyMonitor.Place = .window, access: Bool = false, model: AppModel) -> Bool {
        KeyMonitor.takes(press, repeated: repeated, typing: typing, in: place, fullKeyboardAccess: access,
                         answers: answers(model))
    }

    func testTheAppDoesWhatTheCoreSaysAndLeavesTheRest() {
        let model = AppModel(client: client)
        let space = ReportedKey(key: "Space")
        client.commands = [space: .playPause, ReportedKey(key: "Escape"): .back]
        XCTAssertTrue(takes(space, model: model))
        XCTAssertFalse(takes(ReportedKey(key: "q", latin: "q"), model: model), "no command of ours")
        refuses = [.back]
        XCTAssertFalse(takes(ReportedKey(key: "Escape"), model: model), "nothing to go back to: the key goes on")
        XCTAssertEqual(done, [.playPause])
        _ = takes(space, typing: true, model: model)
        XCTAssertEqual(client.keysAsked.last?.typing, true, "the core hears that a text field has the focus")
    }

    func testSheetsPanelsAndFullKeyboardAccessKeepTheirKeys() {
        let model = AppModel(client: client)
        let space = ReportedKey(key: "Space")
        client.commands = [space: .playPause]
        XCTAssertFalse(takes(space, in: .sheetOrPanel, model: model))
        XCTAssertFalse(takes(space, access: true, model: model), "Space presses the focused control")
        XCTAssertEqual(done, [])
    }

    func testAMenusKeyIsLeftToTheMenu() {
        let model = AppModel(client: client)
        let next = ReportedKey(cmd: true, key: "Right")
        let like = ReportedKey(cmd: true, shift: true, key: "l", shifted: "L", latin: "l")
        let pause = ReportedKey(ctrl: true, key: "p", shifted: "P", latin: "p")
        client.commands = [next: .next, like: .like, pause: .playPause]
        XCTAssertFalse(takes(next, model: model), "Controls › Next has it")
        XCTAssertTrue(takes(like, model: model), "the heart has no item")
        XCTAssertTrue(takes(pause, model: model), "an item shows only a key with ⌘")
        XCTAssertEqual(done, [.like, .playPause])
    }

    func testHeldDownOnlyTheSkipsAndTheVolumeGoOn() {
        let model = AppModel(client: client)
        let skip = ReportedKey(shift: true, key: "Right")
        let space = ReportedKey(key: "Space")
        client.commands = [skip: .skipForward, space: .playPause]
        XCTAssertTrue(takes(skip, repeated: true, model: model))
        XCTAssertTrue(takes(space, repeated: true, model: model), "taken, and nothing done")
        XCTAssertEqual(done, [.skipForward])
        XCTAssertEqual(KeyCommand.allCases.filter(\.goesOn), [.skipForward, .skipBack, .volumeUp, .volumeDown])
    }

    func testWhileARowListensEveryKeyIsTheRows() {
        let model = AppModel(client: client)
        let quit = ReportedKey(cmd: true, key: "q", shifted: "Q", latin: "q")
        client.commands = [ReportedKey(key: "Space"): .playPause]
        client.keyAnswers = [.press(quit): .refused(MacKeys.chord("Cmd+Q"), .system)]
        model.recorder.toggle(KeyRecorder.Row(plugin: LookStore.customizeID, command: .like))
        XCTAssertTrue(takes(quit, in: .sheetOrPanel, model: model), "it does not quit")
        XCTAssertTrue(takes(quit, repeated: true, model: model))
        XCTAssertEqual(client.keyChoices.map(\.choice), [.press(quit)], "once, however long it is held")
        XCTAssertEqual(done, [])
    }
}

@MainActor
final class KeyRecorderTests: XCTestCase {
    private let client = FakeCoreClient()
    private let row = KeyRecorder.Row(plugin: LookStore.customizeID, command: .like)
    private let key = ReportedKey(ctrl: true, key: "k", shifted: "K", latin: "k")
    private let chord = MacKeys.chord("Ctrl+K")

    private func makeModel() -> AppModel {
        client.state.sources.plugins = [CustomizeSample.plugin]
        let model = AppModel(client: client)
        model.start()
        return model
    }

    /// The settings that were tried, each time.
    private var tried: [String] {
        client.sent.compactMap { command -> String? in
            if case .tryPluginSettings(_, let json) = command { return json }
            return nil
        }
    }

    func testAKeyThatCanBeHadIsTriedOnTheWholeApp() {
        let model = makeModel()
        defer { model.shutdown() }
        let recorder = model.recorder
        client.keyAnswers = [.press(key): .done([KeyChange(setting: "shortcut_like", value: "Ctrl+K")])]
        recorder.toggle(row)
        XCTAssertTrue(recorder.isListening(row))
        XCTAssertEqual(recorder.line(of: row), .listening)
        recorder.press(key)
        XCTAssertFalse(recorder.isListening)
        XCTAssertNil(recorder.line(of: row))
        XCTAssertEqual(client.keyChoices.first?.command, .like)
        XCTAssertEqual(tried.count, 1)
        XCTAssertEqual(try JSONValue.parse(tried[0])["shortcut_like"]?.stringValue, "Ctrl+K")
    }

    func testEscStopsAndOnlyModifiersGoOn() {
        let model = makeModel()
        defer { model.shutdown() }
        let recorder = model.recorder
        let held = ReportedKey(shift: true, key: "Shift")
        client.keyAnswers = [.press(held): .waiting, .press(ReportedKey(key: "Escape")): .cancelled]
        recorder.toggle(row)
        recorder.press(held)
        XCTAssertTrue(recorder.isListening(row))
        recorder.press(ReportedKey(key: "Escape"))
        XCTAssertFalse(recorder.isListening)
        XCTAssertEqual(tried, [])
    }

    func testARefusedKeySaysWhyAndTheRowListensOn() {
        let model = makeModel()
        defer { model.shutdown() }
        let recorder = model.recorder
        client.keyAnswers = [.press(key): .refused(chord, .system)]
        recorder.toggle(row)
        recorder.press(key)
        XCTAssertTrue(recorder.isListening(row))
        XCTAssertEqual(recorder.line(of: row), .refused(chord, .system))
        XCTAssertEqual(ShortcutKeyText.refusal(.system, keys: chord.sentence), "Your system uses ⌃K.")
        XCTAssertEqual(ShortcutKeyText.refusal(.unknownKey, keys: nil), "Jellyfesh can’t use this key.")
    }

    func testAKeyOfAnotherCommandIsAskedAbout() {
        let model = makeModel()
        defer { model.shutdown() }
        let recorder = model.recorder
        let changes = [KeyChange(setting: "shortcut_like", value: "Ctrl+K"), KeyChange(setting: "shortcut_repeat", value: "none")]
        client.keyAnswers = [.press(key): .inUse(chord, by: .repeat, changes)]
        recorder.toggle(row)
        recorder.press(key)
        XCTAssertFalse(recorder.isListening, "it asks")
        XCTAssertEqual(recorder.line(of: row), .inUse(chord, by: .repeat, changes))
        recorder.stop()
        XCTAssertEqual(tried, [], "Cancel makes none of them")

        recorder.toggle(row)
        recorder.press(key)
        recorder.replace()
        XCTAssertEqual(tried.count, 1, "both in one change of the form")
        let json = try? JSONValue.parse(tried.first ?? "")
        XCTAssertEqual(json?["shortcut_like"]?.stringValue, "Ctrl+K")
        XCTAssertEqual(json?["shortcut_repeat"]?.stringValue, "none")
    }

    func testUseDefaultCanAskToo() {
        let model = makeModel()
        defer { model.shutdown() }
        client.keyAnswers = [.reset: .inUse(chord, by: .repeat, [])]
        model.recorder.useDefault(row)
        XCTAssertEqual(client.keyChoices.map(\.choice), [.reset])
        XCTAssertEqual(model.recorder.line(of: row), .inUse(chord, by: .repeat, []))
    }

    func testOneRowListensAndAClickElsewhereStopsIt() {
        let model = makeModel()
        defer { model.shutdown() }
        let recorder = model.recorder
        let other = KeyRecorder.Row(plugin: LookStore.customizeID, command: .stop)
        recorder.toggle(row)
        // A click on another row: the mouse goes down, then its button is pressed.
        recorder.clicked()
        XCTAssertFalse(recorder.isListening)
        recorder.toggle(other)
        XCTAssertTrue(recorder.isListening(other))
        XCTAssertFalse(recorder.isListening(row))
        // On the row itself the click stops it, and does not start it again.
        recorder.clicked()
        recorder.toggle(other)
        XCTAssertFalse(recorder.isListening)
        recorder.toggle(other)
        XCTAssertTrue(recorder.isListening(other))
    }
}

/// Customize as the core would report it, with the schema of plugins/customize and the Mac's own keys.
enum CustomizeSample {
    static let schema: String = {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() } // the file, Tests, macos, platforms
        let url = root.appendingPathComponent("plugins/customize/settings.schema.json")
        return (try? String(contentsOf: url, encoding: .utf8)) ?? ""
    }()

    static let plugin: SourcePlugin = {
        var plugin = Fixture.plugin(LookStore.customizeID, methods: [], schema: schema)
        plugin.name = "Customize"
        plugin.version = "0.0.9"
        plugin.capabilities = ["appearance"]
        plugin.isExtension = true
        plugin.requiresPro = true
        return plugin
    }()

    /// The rows the core has for it: each shortcut setting with its command's keys.
    static func rows(_ keys: [CommandKeys] = MacKeys.own) -> [KeySetting] {
        keys.map { KeySetting(setting: setting(of: $0.command), keys: $0) }
    }

    /// `skipForward` is `shortcut_skip_forward`.
    static func setting(of command: KeyCommand) -> String {
        "shortcut_" + "\(command)".reduce(into: "") { name, letter in
            name += letter.isUppercase ? "_" + letter.lowercased() : String(letter)
        }
    }
}

final class ShortcutFormTests: XCTestCase {
    func testCustomizeHasARowForEveryCommandAndNoTextField() throws {
        let fields = try SchemaForm.fields(schemaJSON: CustomizeSample.schema)
        let shortcuts = fields.filter { $0.kind == .shortcut }
        XCTAssertEqual(shortcuts.map(\.key), KeyCommand.allCases.map(CustomizeSample.setting(of:)))
        XCTAssertEqual(shortcuts.first?.title, "Play or Pause")
        XCTAssertEqual(shortcuts.map(\.group), Array(repeating: "Shortcut Keys", count: 31))
        XCTAssertEqual(SchemaForm.shown(fields, keys: CustomizeSample.rows()), fields)
        let without = SchemaForm.shown(fields, keys: [])
        XCTAssertEqual(without.count, fields.count - 31, "none without a row of the core's")
        XCTAssertFalse(SchemaForm.groups(without).contains { $0.title == "Shortcut Keys" }, "nor the heading")
    }

    func testTheCommandsNamesAreThePlugins() throws {
        let fields = try SchemaForm.fields(schemaJSON: CustomizeSample.schema)
        for command in KeyCommand.allCases {
            XCTAssertEqual(command.title, fields.first { $0.key == CustomizeSample.setting(of: command) }?.title)
        }
    }
}

final class MenuKeyTests: XCTestCase {
    private func key(_ command: KeyCommand, _ keys: [CommandKeys] = MacKeys.own) -> KeyboardShortcut? {
        keys.first { $0.command == command }?.menuKey
    }

    func testAMenuItemHasTheFirstKeyWithCommand() {
        XCTAssertEqual(key(.next)?.key, .rightArrow)
        XCTAssertEqual(key(.next)?.modifiers, .command)
        XCTAssertEqual(key(.skipForward)?.key, .rightArrow, "⇧→ goes through the monitor")
        XCTAssertEqual(key(.skipForward)?.modifiers, [.command, .option])
        XCTAssertEqual(key(.search)?.key, "f", "a small letter: AppKit reads a capital as one with Shift")
        XCTAssertEqual(key(.settings)?.key, ",")
        XCTAssertNil(key(.playPause), "Space would be taken from text fields")
        XCTAssertNil(key(.shuffle))
        XCTAssertNil(key(.back))
    }

    func testEveryKindOfKeyHasItsEquivalent() {
        func equivalent(_ text: String) -> Character? { MacKeys.chord(text).keyEquivalent?.character }
        XCTAssertEqual(equivalent("Cmd+F5"), "\u{F708}")
        XCTAssertEqual(equivalent("Cmd+F"), "f")
        XCTAssertEqual(equivalent("Cmd+Ö"), "ö")
        XCTAssertEqual(equivalent("Cmd+Space"), " ")
        XCTAssertEqual(equivalent("Cmd+PageUp"), KeyEquivalent.pageUp.character)
        XCTAssertNil(equivalent("Cmd+Insert"), "a key no menu has")
    }
}

@MainActor
final class KeyCommandTests: XCTestCase {
    private let client = FakeCoreClient()

    private func makeModel(playing: Bool) -> AppModel {
        if playing {
            client.state.nowPlaying = NowPlayingInfo(uid: 1, track: .library(id: 1), path: nil, title: "Song", artist: nil,
                                                     album: nil, durationMs: 200_000, artwork: nil, format: nil)
            client.state.playback = Fixture.playback(status: .playing)
        }
        let model = AppModel(client: client)
        model.start()
        return model
    }

    func testCommandsWithNothingToDoLeaveTheKey() {
        let model = makeModel(playing: false)
        defer { model.shutdown() }
        let sent = client.sent.count
        for command in [KeyCommand.stop, .next, .previous, .skipForward, .skipBack, .like, .nowPlaying, .lyrics, .queue,
                        .translations, .refresh, .back] {
            XCTAssertFalse(model.perform(command), "\(command)")
        }
        XCTAssertEqual(client.sent.count, sent)
    }

    func testBackClosesNowPlayingBeforeItGoesBackAPage() {
        let model = makeModel(playing: true)
        defer { model.shutdown() }
        model.router.select(.playlists)
        model.router.open(.playlist(3))
        XCTAssertTrue(model.perform(.nowPlaying))
        XCTAssertTrue(model.router.nowPlayingShown)
        // The lyrics' menu over it closes first.
        model.router.lyricsLook = .rows
        XCTAssertTrue(model.perform(.back))
        XCTAssertNil(model.router.lyricsLook)
        XCTAssertTrue(model.router.nowPlayingShown)
        XCTAssertTrue(model.perform(.back))
        XCTAssertFalse(model.router.nowPlayingShown)
        XCTAssertEqual(model.router.path, [.playlist(3)])
        XCTAssertTrue(model.perform(.back))
        XCTAssertEqual(model.router.path, [])
        XCTAssertFalse(model.perform(.back))
    }

    func testEveryPlaceOpens() {
        let model = makeModel(playing: true)
        defer { model.shutdown() }
        for command in KeyCommand.allCases {
            guard let place = command.place else { continue }
            XCTAssertTrue(model.perform(command), "\(command)")
            XCTAssertEqual(model.router.selection, place)
        }
        XCTAssertTrue(model.perform(.queue))
        XCTAssertEqual(model.router.panel, .queue)
        XCTAssertTrue(model.router.nowPlayingShown)
    }

    func testTheHeartGoesToTheSongPlaying() async {
        let model = makeModel(playing: true)
        defer { model.shutdown() }
        XCTAssertTrue(model.perform(.like))
        await eventually { self.client.sent.contains(.setFavorite(.library(id: 1), favorite: true)) }
        client.favoriteSet = [.library(id: 1)]
        XCTAssertTrue(model.perform(.like))
        await eventually { self.client.sent.contains(.setFavorite(.library(id: 1), favorite: false)) }
    }

    func testRepeatGoesThroughItsModes() {
        let model = makeModel(playing: true)
        defer { model.shutdown() }
        XCTAssertTrue(model.perform(.repeat))
        XCTAssertTrue(client.sent.contains { if case .setRepeat = $0 { true } else { false } })
    }
}
