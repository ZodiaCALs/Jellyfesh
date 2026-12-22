// Trying looks (ADR-0046): the core's `Trial` slice, as Settings › Appearance and Customize's
// settings show it. The core holds the trial (TrySettings, TryPluginSettings, KeepTrial, UndoTrial);
// the pages send their looks as tries, and this says what the bar shows, what Keep does (with the
// Pro sheet for a Pro look while Pro is off: the core keeps the trial once a code turns Pro on) and
// what leaving a page undoes.

import Foundation
import Observation

/// What the trial bar says under "Trying a new look.".
enum TrialNote: Equatable, Sendable {
    /// "Keep it, or Undo to go back."
    case keepOrUndo
    /// "Keeping it needs Jellyfesh Pro.": Keep opens the Pro sheet.
    case needsPro
}

/// What Keep does.
enum TrialKeep: Equatable, Sendable {
    /// Sends Keep: the core saves the trial.
    case save
    /// Opens the Pro sheet and sends Keep: the core keeps the trial once Pro is active.
    case proSheet
}

/// The rules of the trial bar, apart from the views so the tests read them.
enum TrialRules {
    /// The bar for the slice; nil hides it.
    nonisolated static func note(_ trial: TrialState) -> TrialNote? {
        guard trial.active else { return nil }
        return trial.needsPro ? .needsPro : .keepOrUndo
    }

    nonisolated static func keep(_ trial: TrialState) -> TrialKeep {
        trial.needsPro ? .proSheet : .save
    }

    /// Whether a plugin's settings are tried before they are kept: an appearance plugin's (Customize).
    nonisolated static func triesSettings(capabilities: [String]) -> Bool {
        capabilities.contains("appearance")
    }

    /// The settings a plugin's form shows: the tried ones while the trial holds them, else `stored`.
    nonisolated static func shownSettings(_ trial: TrialState, plugin: String, stored: String) -> String {
        if trial.active, trial.plugin == plugin, let tried = trial.pluginSettingsJSON { return tried }
        return stored
    }
}

@MainActor
@Observable
final class TrialStore {
    let client: CoreClient

    private(set) var state: TrialState = .none
    /// Called when the trial changes, with the slice before and after (the plugin forms forget
    /// what they sent once the trial no longer holds it).
    @ObservationIgnored var onChange: ((TrialState, TrialState) -> Void)?

    init(client: CoreClient) {
        self.client = client
    }

    func apply(_ state: TrialState) {
        guard state.version >= self.state.version else { return }
        let before = self.state
        self.state = state
        if before != state { onChange?(before, state) }
    }

    var note: TrialNote? { TrialRules.note(state) }

    /// Keep: the Pro sheet first when the trial needs Pro (`requirePro` opens it).
    func keep(requirePro: () -> Void) {
        if TrialRules.keep(state) == .proSheet { requirePro() }
        _ = client.send(.keepTrial)
    }

    func undo() {
        _ = client.send(.undoTrial)
    }

    /// The page that tried looks was left without Keep: they go.
    func leave() {
        if state.active { undo() }
    }
}
