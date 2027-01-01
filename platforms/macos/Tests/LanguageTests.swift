// Settings › Appearance › Language (ADR-0055): the choice is kept where System Settings keeps it, and another one
// waits for the next start.

import SwiftUI
import XCTest
@testable import Jellyfesh

final class LanguageTests: XCTestCase {
    private var domain = ""
    private var defaults = UserDefaults.standard

    override func setUpWithError() throws {
        domain = "org.jellyfesh.LanguageTests.\(UUID().uuidString)"
        defaults = try XCTUnwrap(UserDefaults(suiteName: domain))
    }

    override func tearDown() {
        defaults.removePersistentDomain(forName: domain)
    }

    private func language(system: [String] = ["en-GB"], inUse: String = "en") -> AppLanguage {
        AppLanguage(defaults: defaults, domain: domain, systemLanguages: { system }, inUse: inUse)
    }

    func testEachLanguageHasItsOwnNameInItsOwnScript() {
        XCTAssertEqual(LanguageChoice.allCases.dropFirst().map(\.title), ["English", "简体中文", "繁體中文", "日本語"])
        XCTAssertEqual(LanguageChoice.spoken, ["en", "zh-Hans", "zh-Hant", "ja"])
        // The app has the words of each.
        for tag in LanguageChoice.spoken {
            XCTAssertNotNil(Bundle.main.path(forResource: tag, ofType: "lproj"), tag)
        }
    }

    func testTheChoiceIsTheOneSystemSettingsKeeps() {
        let language = language()
        XCTAssertEqual(language.chosen, .system)
        language.choose(.japanese)
        XCTAssertEqual(defaults.persistentDomain(forName: domain)?["AppleLanguages"] as? [String], ["ja"])
        XCTAssertEqual(language.chosen, .japanese)

        // As System Settings writes it, with the region.
        for (tag, choice) in [("zh-Hans-CN", LanguageChoice.simplifiedChinese), ("zh-Hant-TW", .traditionalChinese),
                              ("zh-HK", .traditionalChinese), ("ja-JP", .japanese), ("en-GB", .english)] {
            defaults.set([tag, "fr-FR"], forKey: "AppleLanguages")
            XCTAssertEqual(language.chosen, choice, tag)
        }

        // System: nothing of its own is kept.
        language.choose(.system)
        XCTAssertNil(defaults.persistentDomain(forName: domain)?["AppleLanguages"])
        XCTAssertEqual(language.chosen, .system)
    }

    func testAnotherLanguageWaitsForTheNextStart() {
        let language = language(system: ["ja-JP", "en-GB"], inUse: "ja")
        XCTAssertFalse(language.waitsForRestart)
        language.choose(.english)
        XCTAssertTrue(language.waitsForRestart)
        // What the system says already.
        language.choose(.japanese)
        XCTAssertFalse(language.waitsForRestart)
        language.choose(.system)
        XCTAssertFalse(language.waitsForRestart)
        // A language the app does not speak is English.
        XCTAssertFalse(self.language(system: ["fr-FR"], inUse: "en").waitsForRestart)
    }

    func testRestartNowIsAskedOnce() {
        let reopening = Reopening(defaults: defaults)
        XCTAssertFalse(reopening.take())
        reopening.ask()
        XCTAssertTrue(reopening.take())
        XCTAssertFalse(reopening.take(), "the next start is one like any")
    }

    @MainActor
    func testTheStoreFollowsWhatSystemSettingsChanged() {
        let store = LanguageStore(language: language(), reopening: Reopening(defaults: defaults))
        XCTAssertEqual(store.choice, .system)
        store.choose(.traditionalChinese)
        XCTAssertEqual(store.choice, .traditionalChinese)
        XCTAssertTrue(store.waitsForRestart)
        defaults.set(["en-GB"], forKey: "AppleLanguages")
        store.refresh()
        XCTAssertEqual(store.choice, .english)
        XCTAssertFalse(store.waitsForRestart)
    }

    /// The core has the language before it says anything.
    @MainActor
    func testTheCoreIsToldTheLanguageInUse() {
        let client = FakeCoreClient()
        let model = AppModel(client: client)
        model.start()
        defer { model.shutdown() }
        XCTAssertEqual(client.languages, [LanguageChoice.tag(preferring: Bundle.main.preferredLocalizations)])
    }

    /// Why there is a Restart Now: an app's words are in the language it started in, and the system's menus too.
    /// Were this to change, the language could change at once.
    func testTheWordsAreThoseOfTheStart() throws {
        let inUse = LanguageChoice.tag(preferring: Bundle.main.preferredLocalizations)
        let other = inUse == "ja" ? "en" : "ja"
        let kept = UserDefaults.standard.persistentDomain(forName: Bundle.main.bundleIdentifier ?? "")?["AppleLanguages"]
        defer {
            if let kept {
                UserDefaults.standard.set(kept, forKey: "AppleLanguages")
            } else {
                UserDefaults.standard.removeObject(forKey: "AppleLanguages")
            }
        }
        let before = String(localized: "Settings")
        UserDefaults.standard.set([other], forKey: "AppleLanguages")
        XCTAssertEqual(String(localized: "Settings"), before)
        XCTAssertEqual(LanguageChoice.tag(preferring: Bundle.main.preferredLocalizations), inUse)
        let folder = try XCTUnwrap(Bundle.main.path(forResource: other, ofType: "lproj"))
        let there = try XCTUnwrap(Bundle(path: folder)).localizedString(forKey: "Settings", value: nil, table: nil)
        XCTAssertNotEqual(there, before, "the other language's words are there")
    }
}
