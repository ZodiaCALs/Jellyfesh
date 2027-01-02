// Settings › Appearance › Language (ADR-0055): the choice as the system keeps it for Jellyfesh, and Restart
// Now, which another language waits for (Platform/AppLanguage.swift).

import AppKit
import Observation

@MainActor
@Observable
final class LanguageStore {
    private(set) var choice: LanguageChoice
    /// The next start is in another language than this one.
    private(set) var waitsForRestart: Bool
    /// Settings › Appearance goes to the Language card when it opens, once: after Restart Now.
    var reveals = false

    @ObservationIgnored private let language: AppLanguage
    @ObservationIgnored private let reopening: Reopening

    init(language: AppLanguage = AppLanguage(), reopening: Reopening = Reopening()) {
        self.language = language
        self.reopening = reopening
        choice = language.chosen
        waitsForRestart = language.waitsForRestart
    }

    /// The language Jellyfesh is in now, as the core is told it.
    var inUse: String { language.inUse }

    func choose(_ choice: LanguageChoice) {
        language.choose(choice)
        refresh()
    }

    /// System Settings keeps the same choice, and may have changed it meanwhile.
    func refresh() {
        choice = language.chosen
        waitsForRestart = language.waitsForRestart
    }

    /// The app closes and opens again where it is: this start was asked for so.
    func reopen() {
        reopening.ask()
    }
}
