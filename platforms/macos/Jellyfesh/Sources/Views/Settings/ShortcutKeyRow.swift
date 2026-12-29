// A row of Customize's Shortcut Keys (ADR-0052; docs/shortcut-keys.md, "The rows of Customize's Shortcut
// Keys"): what the command does, and a button with its keys. The button listens for a key; the line under
// the row says how to stop, whose key it is, or why it cannot be had (KeyRecorder). What is chosen is tried
// on the whole app like every other setting of the form.

import Accessibility
import SwiftUI

struct ShortcutKeyRow: View {
    var plugin: String
    var field: SchemaField
    var keys: CommandKeys
    /// What the plugin calls the other commands.
    var titles: [KeyCommand: String]

    @Environment(KeyRecorder.self) private var recorder
    @Environment(\.palette) private var palette

    private var row: KeyRecorder.Row { KeyRecorder.Row(plugin: plugin, command: keys.command) }

    var body: some View {
        let listening = recorder.isListening(row)
        let line = recorder.line(of: row)
        VStack(alignment: .leading, spacing: 0) {
            SettingsRow(title: Text(verbatim: field.title), help: help) {
                HStack(spacing: Tokens.Space.s2) {
                    if keys.changed {
                        Button("Use Default") {
                            recorder.useDefault(row)
                        }
                        .buttonStyle(.pillSmall)
                    }
                    Button {
                        recorder.toggle(row)
                    } label: {
                        ShortcutKeyFace(keys: keys, listening: listening)
                    }
                    .buttonStyle(ShortcutKeyButtonStyle(listening: listening))
                    .accessibilityLabel(Text(field.title))
                    .accessibilityValue(value(listening: listening))
                    .accessibilityHint(Text("Changes the shortcut key."))
                }
            }
            if let line {
                under(line)
                    .padding(.bottom, Tokens.Space.s3)
            }
        }
        // Said as it changes, for VoiceOver.
        .onChange(of: line) { _, now in
            guard let now else { return }
            AccessibilityNotification.Announcement(words(now)).post()
        }
        .onDisappear {
            if recorder.line(of: row) != nil { recorder.stop() }
        }
    }

    /// What the command does.
    private var help: Text? {
        guard let description = field.description, !description.isEmpty else { return nil }
        return Text(verbatim: description)
    }

    private func value(listening: Bool) -> Text {
        if listening { return Text("Press the keys…") }
        guard !keys.chords.isEmpty else { return Text("No Key") }
        return Text(verbatim: keys.chords.map(\.sentence).joined(separator: ", "))
    }

    /// The line under the row, with its two answers when another command has the key.
    private func under(_ line: KeyRecorder.Line) -> some View {
        HStack(spacing: Tokens.Space.s2) {
            Text(verbatim: words(line))
                .lookFont(size: 13)
                .foregroundStyle(isRefusal(line) ? palette[Tokens.Semantic.danger] : palette[Tokens.Ink.ink70])
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            if case .inUse = line {
                Button("Cancel") {
                    recorder.stop()
                }
                .buttonStyle(.pillSmall)
                Button("Replace") {
                    recorder.replace()
                }
                .buttonStyle(.pillSmallProminent)
            }
        }
    }

    private func isRefusal(_ line: KeyRecorder.Line) -> Bool {
        if case .refused = line { return true }
        return false
    }

    private func words(_ line: KeyRecorder.Line) -> String {
        switch line {
        case .listening:
            return String(localized: "Esc cancels, \("⌫") removes the key.")
        case .refused(let chord, let reason):
            return ShortcutKeyText.refusal(reason, keys: chord?.sentence)
        case .inUse(let chord, let other, _):
            return String(localized: "\(chord.sentence) is used for \(titles[other] ?? other.title).")
        }
    }
}

/// The button's face: every key the command has, No Key, or what to do while it listens.
private struct ShortcutKeyFace: View {
    var keys: CommandKeys
    var listening: Bool

    @Environment(\.palette) private var palette

    var body: some View {
        if listening {
            Text("Press the keys…")
                .font(.system(size: 12, weight: .semibold))
                .foregroundStyle(palette[Tokens.Accent.accentText])
                .padding(.horizontal, Tokens.Space.s2)
        } else if keys.chords.isEmpty {
            Text("No Key")
                .font(.system(size: 12, weight: .semibold))
                .foregroundStyle(palette[Tokens.Ink.ink50])
                .padding(.horizontal, Tokens.Space.s2)
        } else {
            HStack(spacing: Tokens.Space.s2) {
                ForEach(keys.chords, id: \.self) { chord in
                    KeyCaps(chord: chord)
                }
            }
        }
    }
}

/// A capsule around the key caps: a soft fill under the pointer, the accent's while it listens.
private struct ShortcutKeyButtonStyle: ButtonStyle {
    var listening: Bool

    func makeBody(configuration: Configuration) -> some View {
        ShortcutKeyButtonBody(configuration: configuration, listening: listening)
    }
}

private struct ShortcutKeyButtonBody: View {
    let configuration: ButtonStyleConfiguration
    let listening: Bool
    @State private var hovering = false
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects

    var body: some View {
        let shape = Capsule()
        configuration.label
            .padding(.horizontal, 5)
            .frame(minHeight: 34)
            .background(shape.fill(fill))
            .overlay {
                shape.strokeBorder(palette[listening ? Tokens.Accent.accent : Tokens.Line.lineSoft],
                                   lineWidth: listening ? 2 : 1)
            }
            .contentShape(shape)
            .contentShape(.focusEffect, shape)
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(Motion.unless(!effects.animates, Motion.press), value: configuration.isPressed)
            .animation(Motion.unless(!effects.animates, Motion.hover), value: hovering)
            .onHover { hovering = $0 }
    }

    private var fill: Color {
        if listening { return palette[Tokens.Accent.accentSoft] }
        return palette[hovering ? Tokens.Ink.ink10 : Tokens.Ink.ink06]
    }
}

/// Why a command cannot have a key, in words.
enum ShortcutKeyText {
    static func refusal(_ reason: KeyRefusal, keys: String?) -> String {
        guard let keys else { return String(localized: "Jellyfesh can’t use this key.") }
        switch reason {
        case .unknownKey: return String(localized: "Jellyfesh can’t use this key.")
        case .textEditing: return String(localized: "\(keys) is for editing text.")
        case .navigation: return String(localized: "\(keys) is for moving around in Jellyfesh.")
        case .system: return String(localized: "Your system uses \(keys).")
        case .browser: return String(localized: "Your browser uses \(keys).")
        case .app: return String(localized: "Jellyfesh uses \(keys) for something else.")
        }
    }
}
