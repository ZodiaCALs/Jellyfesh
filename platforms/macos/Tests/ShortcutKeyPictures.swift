// Pictures of Customize's Shortcut Keys (ADR-0052): the form's rows in their card at rest, with one that
// listens, one whose key another command has, and one whose key cannot be had. The words are the plugin's
// own schema's, and the keys the Mac's.

import SwiftUI
@testable import Jellyfesh

@MainActor
struct ShortcutKeySheet {
    var name: String
    var dark = false
    /// What was done in the row of Repeat.
    var setUp: (_ recorder: KeyRecorder, _ client: FakeCoreClient) -> Void = { _, _ in }

    static let commands: [KeyCommand] = [.playPause, .next, .skipForward, .repeat, .like, .nowPlaying]
    private static let row = KeyRecorder.Row(plugin: LookStore.customizeID, command: .repeat)

    /// Add to Favourites has a recorded key; the rest are the Mac's own.
    static var keys: [CommandKeys] {
        MacKeys.own.map { keys in
            guard keys.command == .like else { return keys }
            return CommandKeys(command: .like, chords: [MacKeys.chord("Cmd+Shift+L")], changed: true)
        }
    }

    private static func press(_ key: ReportedKey, _ answer: KeyAnswer) -> (KeyRecorder, FakeCoreClient) -> Void {
        { recorder, client in
            client.keyAnswers = [.press(key): answer]
            recorder.toggle(row)
            recorder.press(key)
        }
    }

    private static let inUse = press(ReportedKey(cmd: true, key: "Right"),
                                     .inUse(MacKeys.chord("Cmd+Right"), by: .next, []))
    private static let refused = press(ReportedKey(cmd: true, key: "q"), .refused(MacKeys.chord("Cmd+Q"), .system))

    static let all: [ShortcutKeySheet] = [
        ShortcutKeySheet(name: "shortcut-keys-light"),
        ShortcutKeySheet(name: "shortcut-keys-dark", dark: true),
        ShortcutKeySheet(name: "shortcut-keys-listening-light") { recorder, _ in recorder.toggle(row) },
        ShortcutKeySheet(name: "shortcut-keys-listening-dark", dark: true) { recorder, _ in recorder.toggle(row) },
        ShortcutKeySheet(name: "shortcut-keys-in-use-light", setUp: inUse),
        ShortcutKeySheet(name: "shortcut-keys-in-use-dark", dark: true, setUp: inUse),
        ShortcutKeySheet(name: "shortcut-keys-refused-light", setUp: refused),
        ShortcutKeySheet(name: "shortcut-keys-refused-dark", dark: true, setUp: refused),
    ]
}

struct ShortcutKeySheetView: View {
    var dark: Bool

    var body: some View {
        let fields = (try? SchemaForm.fields(schemaJSON: CustomizeSample.schema)) ?? []
        let keys = ShortcutKeySheet.keys
        SettingsCard(title: "Shortcut Keys") {
            ForEach(ShortcutKeySheet.commands, id: \.self) { command in
                if let field = fields.first(where: { $0.key == CustomizeSample.setting(of: command) }),
                   let row = keys.first(where: { $0.command == command }) {
                    if command != ShortcutKeySheet.commands.first {
                        SettingsDivider()
                    }
                    ShortcutKeyRow(plugin: LookStore.customizeID, field: field, keys: row, titles: [.next: "Next Song"])
                }
            }
        }
        .padding(Tokens.Space.s6)
        .frame(maxHeight: .infinity, alignment: .top)
        .background { MistyField() }
        .environment(\.palette, dark ? .fallbackDark : .fallbackLight)
        .environment(\.effects, Effects(still: true))
        .tint((dark ? Palette.fallbackDark : .fallbackLight)[Tokens.Accent.accent])
    }
}
