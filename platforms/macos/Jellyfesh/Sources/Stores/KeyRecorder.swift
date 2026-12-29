// Recording a shortcut key in Customize's Shortcut Keys (ADR-0052 §7; docs/shortcut-keys.md, "The rows of
// Customize's Shortcut Keys"): one row at a time listens, every key pressed then goes to the core, and what
// it answers is done: the settings it changes are tried on the whole app as the form tries every change
// (ADR-0046), a key of another command's is asked about, and a key nobody can have says why.

import Foundation
import Observation

@MainActor
@Observable
final class KeyRecorder {
    /// A row of a plugin's form.
    struct Row: Hashable {
        var plugin: String
        var command: KeyCommand
    }

    /// What the line under a row says.
    enum Line: Equatable {
        /// It listens: how to stop.
        case listening
        /// It listens on: the last key could not be had.
        case refused(KeyChord?, KeyRefusal)
        /// Another command has the key: Replace makes the changes, Cancel none.
        case inUse(KeyChord, by: KeyCommand, [KeyChange])
    }

    private(set) var row: Row?
    private(set) var line: Line?

    private let client: CoreClient
    private let sources: SourcesStore
    /// The row that a click on it stopped, which the same click does not start again.
    @ObservationIgnored private var stoppedByClick: Row?

    init(client: CoreClient, sources: SourcesStore) {
        self.client = client
        self.sources = sources
    }

    /// Every key press is the row's.
    var isListening: Bool {
        switch line {
        case .listening?, .refused?: return true
        case .inUse?, nil: return false
        }
    }

    func isListening(_ row: Row) -> Bool { self.row == row && isListening }

    func line(of row: Row) -> Line? { self.row == row ? line : nil }

    /// The row's button was pressed: it starts to listen, or stops.
    func toggle(_ row: Row) {
        defer { stoppedByClick = nil }
        if isListening(row) {
            stop()
        } else if stoppedByClick != row {
            self.row = row
            line = .listening
        }
    }

    /// A key while the row listens.
    func press(_ key: ReportedKey) {
        guard isListening, let row else { return }
        take(answer(row, .press(key)), for: row)
    }

    /// Use Default: the Mac's own key again.
    func useDefault(_ row: Row) {
        stop()
        take(answer(row, .reset), for: row)
    }

    /// Replace: the key goes from the other command to this one.
    func replace() {
        guard let row, case .inUse(_, _, let changes)? = line else { return }
        stop()
        make(changes, in: row.plugin)
    }

    /// Stops, with nothing changed: Cancel, a click elsewhere, the window without the keyboard, the page left.
    func stop() {
        row = nil
        line = nil
    }

    /// The mouse was pressed somewhere.
    func clicked() {
        stoppedByClick = nil
        guard isListening else { return }
        stoppedByClick = row
        stop()
    }

    private func answer(_ row: Row, _ choice: KeyChoice) -> KeyAnswer {
        client.chooseKey(plugin: row.plugin, settingsJSON: sources.formSettingsJSON(of: row.plugin),
                         command: row.command, choice: choice)
    }

    private func take(_ answer: KeyAnswer, for row: Row) {
        switch answer {
        case .waiting:
            break
        case .cancelled:
            stop()
        case .done(let changes):
            stop()
            make(changes, in: row.plugin)
        case .inUse(let chord, let other, let changes):
            self.row = row
            line = .inUse(chord, by: other, changes)
        case .refused(let chord, let reason):
            // Use Default is never refused; a key is, and the row listens on.
            guard isListening else { return }
            line = .refused(chord, reason)
        }
    }

    private func make(_ changes: [KeyChange], in plugin: String) {
        guard !changes.isEmpty else { return }
        sources.setSettings(plugin, changes.map { (key: $0.setting, value: JSONValue.string($0.value)) })
    }
}
