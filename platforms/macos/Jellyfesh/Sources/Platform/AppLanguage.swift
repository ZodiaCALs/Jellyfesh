// The language Jellyfesh is shown in (ADR-0055). macOS keeps one for each app itself: System Settings ›
// General › Language & Region › Applications writes `AppleLanguages` into the app's defaults. Settings ›
// Appearance › Language reads and writes that one place, so the two never disagree; the core only hears
// which language is in use.
//
// An app's words, and those of the system in its menus (Edit, Services, Quit…), are in the language it
// started in, so another one holds from the next start: Restart Now closes Jellyfesh and opens it again
// where it was.

import AppKit

/// What Settings offers, in its order.
enum LanguageChoice: Hashable, CaseIterable {
    /// What the system says.
    case system
    case english, simplifiedChinese, traditionalChinese, japanese

    /// The language's tag, as the app's catalogue and the core name it; nil for the system's.
    var tag: String? {
        switch self {
        case .system: return nil
        case .english: return "en"
        case .simplifiedChinese: return "zh-Hans"
        case .traditionalChinese: return "zh-Hant"
        case .japanese: return "ja"
        }
    }

    /// Its name, in its own language and script whatever the app is in.
    var title: String {
        switch self {
        case .system: return String(localized: "System")
        case .english: return "English"
        case .simplifiedChinese: return "简体中文"
        case .traditionalChinese: return "繁體中文"
        case .japanese: return "日本語"
        }
    }

    /// The tags of the languages the app speaks.
    static let spoken = allCases.compactMap(\.tag)

    /// The choice that a list of preferred languages comes to (`zh-HK` is Traditional Chinese).
    init(preferring languages: [String]) {
        let tag = Self.tag(preferring: languages)
        self = Self.allCases.first { $0.tag == tag } ?? .english
    }

    /// The one of the app's languages that suits a list of preferred ones best, as the system picks it.
    static func tag(preferring languages: [String]) -> String {
        Bundle.preferredLocalizations(from: spoken, forPreferences: languages).first ?? "en"
    }
}

struct AppLanguage {
    /// The defaults and the app's own domain in them.
    var defaults = UserDefaults.standard
    var domain = Bundle.main.bundleIdentifier ?? "org.jellyfesh.Jellyfesh"
    /// The person's languages for every app, the first preferred.
    var systemLanguages: () -> [String] = Self.ofTheSystem
    /// The tag of the language the app is shown in since it started.
    var inUse = LanguageChoice.tag(preferring: Bundle.main.preferredLocalizations)

    private static let key = "AppleLanguages"

    /// What was chosen for Jellyfesh, here or in System Settings.
    var chosen: LanguageChoice {
        guard let own = defaults.persistentDomain(forName: domain)?[Self.key] as? [String], !own.isEmpty
        else { return .system }
        return LanguageChoice(preferring: own)
    }

    func choose(_ choice: LanguageChoice) {
        if let tag = choice.tag {
            defaults.set([tag], forKey: Self.key)
        } else {
            defaults.removeObject(forKey: Self.key)
        }
    }

    /// The language the next start is in is another than the one in use.
    var waitsForRestart: Bool {
        (chosen.tag ?? LanguageChoice.tag(preferring: systemLanguages())) != inUse
    }

    private static func ofTheSystem() -> [String] {
        CFPreferencesCopyValue(key as CFString, kCFPreferencesAnyApplication, kCFPreferencesCurrentUser,
                               kCFPreferencesAnyHost) as? [String] ?? Locale.preferredLanguages
    }
}

/// Where Jellyfesh opens after Restart Now: on the page it was closed from, without the opening animation.
struct Reopening {
    var defaults = UserDefaults.standard

    private static let key = "reopensAtLanguage"

    /// The app was closed by Restart Now, and has not opened since.
    var isDue: Bool { defaults.bool(forKey: Self.key) }

    func ask() {
        defaults.set(true, forKey: Self.key)
    }

    /// Whether this start is one; it is asked once.
    func take() -> Bool {
        defer { defaults.removeObject(forKey: Self.key) }
        return isDue
    }

    /// Opens the app again as another instance; `then` is called once it is on its way, or could not open.
    @MainActor
    static func open(then: @escaping @MainActor () -> Void) {
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.createsNewApplicationInstance = true
        NSWorkspace.shared.openApplication(at: Bundle.main.bundleURL, configuration: configuration) { _, _ in
            Task { @MainActor in then() }
        }
    }
}
