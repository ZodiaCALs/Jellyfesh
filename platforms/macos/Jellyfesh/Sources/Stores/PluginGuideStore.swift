// The plugin guide's sheet (ADR-0048; PluginGuideSheet draws it): it opens by itself once, while the core's
// `pluginGuideSeen` is off and nothing is in its way: after the welcome guide, and after a sheet that is open.
// Closing it, however it is closed, sends the settings with it seen, and the core keeps that from then on.
// Plugin Guide… in Settings opens it again.

import Foundation
import Observation

/// A page of the guide.
enum PluginGuidePage: Hashable, CaseIterable {
    case whatPluginsAre, addSource, unofficial, manage, install

    /// The pages of a build: one that installs no plugins (the App Store's) has no unofficial ones.
    static func pages(installs: Bool) -> [PluginGuidePage] {
        allCases.filter { $0 != .unofficial || installs }
    }
}

@MainActor
@Observable
final class PluginGuideStore {
    /// The sheet is open.
    private(set) var shown = false
    /// The page shown, among those of this build.
    private(set) var page = 0
    /// It is still to open by itself.
    private(set) var waits = false

    /// At launch, once the core's settings are in: like the welcome guide, never under XCTest.
    func start(seen: Bool, automated: Bool = WelcomeInfo.automated()) {
        waits = WelcomeInfo.opensAtLaunch(seen: seen, automated: automated)
    }

    /// Opens it, if it waits and nothing is in its way.
    func open(whenFree free: Bool) {
        guard waits, free else { return }
        show()
    }

    /// Plugin Guide… in Settings › Sources, Extensions and About.
    func show() {
        waits = false
        page = 0
        shown = true
    }

    /// Continue and Back, → and ←.
    func turn(by pages: Int, of count: Int) {
        page = min(max(page + pages, 0), max(count - 1, 0))
    }

    /// What was installed while the guide was open: the last page shows it under Install from File….
    static func installed(since before: Set<String>?, in plugins: [SourcePlugin]) -> [SourcePlugin] {
        guard let before else { return [] }
        return plugins.filter { !before.contains($0.id) }
    }

    func close(settings: SettingsStore) {
        shown = false
        waits = false
        settings.setPluginGuideSeen()
    }
}
