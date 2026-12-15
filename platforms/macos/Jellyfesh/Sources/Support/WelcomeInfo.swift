// The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide"): when it opens by itself and what it says
// about Jellyfesh Pro in this build. Whether it has been seen is the core's setting (`welcomeSeen`);
// the rules are the other apps' too (platforms/linux/src/logic/welcome.rs, WelcomeModel on Android).

import Foundation

enum WelcomeInfo {
    /// A line of the guide's Jellyfesh Pro part about how Pro is unlocked.
    enum ProLine: Equatable {
        /// "Pro features are free in this preview build."
        case preview
        /// "Unlock it with a code: Settings › Extensions › Jellyfesh Pro › Enter Code…"
        case code
        /// "Buy it in Settings › Extensions › Jellyfesh Pro."
        case store
        /// "App Store and Google Play copies of Jellyfesh sell Pro in their store and take no code."
        case storeCopies
    }

    /// Whether the guide opens at launch: until it has been seen, but never under XCTest, whose
    /// unit and screenshot tests picture the app as it is (a test opens it itself).
    static func opensAtLaunch(seen: Bool, automated: Bool) -> Bool {
        !seen && !automated
    }

    /// How Pro is unlocked: free in a Pro Preview build; else a code where the build takes codes,
    /// and the store where it sells Pro (the direct download says the app stores' copies sell it
    /// there instead).
    static func proLines(preview: Bool, codes: Bool, sellsInStore: Bool) -> [ProLine] {
        if preview { return [.preview] }
        var lines: [ProLine] = []
        if codes { lines.append(.code) }
        lines.append(sellsInStore ? .store : .storeCopies)
        return lines
    }

    static func proLines(_ pro: ProState) -> [ProLine] {
        proLines(preview: pro.preview, codes: pro.codes, sellsInStore: !pro.stores.isEmpty)
    }

    /// Whether this process runs XCTest's tests (the test host is the app itself).
    static func automated(environment: [String: String] = ProcessInfo.processInfo.environment) -> Bool {
        environment["XCTestConfigurationFilePath"] != nil || environment["XCTestSessionIdentifier"] != nil
    }

    /// Where Jellyfesh is installed: the app bundle's own path (`/Applications/Jellyfesh.app`, or
    /// wherever the person put it).
    static func installPath(bundle: Bundle = .main) -> String {
        bundle.bundleURL.standardizedFileURL.path
    }
}
