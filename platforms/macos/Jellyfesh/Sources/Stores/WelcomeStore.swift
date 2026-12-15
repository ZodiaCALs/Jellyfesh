// The welcome guide's sheet (ADR-0042; WelcomeSheet draws it): open at launch while the core's
// `welcomeSeen` is off, and from Settings › About › Welcome Guide…. Closing it, however it is
// closed, sends the settings with it seen; the core keeps it on from then on.

import Foundation
import Observation

@MainActor
@Observable
final class WelcomeStore {
    /// The sheet is open.
    private(set) var shown = false

    /// At launch, once the core's settings are in.
    func start(seen: Bool, automated: Bool = WelcomeInfo.automated()) {
        if WelcomeInfo.opensAtLaunch(seen: seen, automated: automated) {
            shown = true
        }
    }

    /// Settings › About › Welcome Guide….
    func show() {
        shown = true
    }

    func close(settings: SettingsStore) {
        shown = false
        settings.setWelcomeSeen()
    }
}
