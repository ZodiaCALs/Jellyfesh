// The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide"): when it opens by itself and what it says
// about Jellyfesh Pro in this build, and what entering a code sends. Whether it has been seen is the core's setting (`welcomeSeen`);
// the rules are the other apps' too (platforms/linux/src/logic/welcome.rs, WelcomeModel on Android).

import Foundation

enum WelcomeInfo {
    /// A line of the guide's Jellyfesh Pro part about how Pro is unlocked.
    enum ProLine: Equatable {
        /// "Pro features are free in this preview build."
        case preview
        /// "Unlock it with an account or a code: Settings › Extensions › Jellyfesh Pro." (ADR-0057)
        case account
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

    /// How Pro is unlocked: free in a Pro Preview build; else an account or a code where the build has
    /// them, and the store where it sells Pro (the direct download says the app stores' copies sell it
    /// there instead).
    static func proLines(preview: Bool, codes: Bool, accounts: Bool = false, sellsInStore: Bool) -> [ProLine] {
        if preview { return [.preview] }
        var lines: [ProLine] = []
        if accounts { lines.append(.account) } else if codes { lines.append(.code) }
        lines.append(sellsInStore ? .store : .storeCopies)
        return lines
    }

    static func proLines(_ pro: ProState) -> [ProLine] {
        proLines(preview: pro.preview, codes: pro.codes, accounts: pro.accounts, sellsInStore: !pro.stores.isEmpty)
    }

    /// The privacy part's sentence about a Jellyfesh Pro code.
    enum CodeCheck: Equatable {
        /// "A Pro code is checked against a public list on GitHub. The check sends no code and nothing
        /// that identifies you; …"
        case list
        /// "If you sign in to Jellyfesh Pro or enter a code, the Jellyfesh Pro server keeps …": builds made
        /// with a Pro server (ADR-0043 §8).
        case server
    }

    /// What the guide says a code sends: builds made with a Pro server sign the Mac in with it
    /// (`ProState.signsIn`); the others check the public list.
    static func codeCheck(_ pro: ProState) -> CodeCheck {
        pro.signsIn ? .server : .list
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
