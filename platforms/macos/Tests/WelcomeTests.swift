// v0.1.1: the welcome guide (ADR-0042; docs/ui.md "Welcome Guide"): when it opens by itself, what it
// says about Jellyfesh Pro and about what a code sends in each build, the app's own path, and that
// closing it sends the settings with it seen, once.

import XCTest
@testable import Jellyfesh

@MainActor
final class WelcomeTests: XCTestCase {
    func testTheGuideOpensAtLaunchUntilSeenButNotUnderTests() {
        XCTAssertTrue(WelcomeInfo.opensAtLaunch(seen: false, automated: false))
        XCTAssertFalse(WelcomeInfo.opensAtLaunch(seen: true, automated: false))
        XCTAssertFalse(WelcomeInfo.opensAtLaunch(seen: false, automated: true))
        XCTAssertTrue(WelcomeInfo.automated(environment: ["XCTestConfigurationFilePath": "/tmp/x.xctestconfiguration"]))
        XCTAssertFalse(WelcomeInfo.automated(environment: [:]))
        // These tests run under XCTest: the guide stays shut at launch.
        XCTAssertTrue(WelcomeInfo.automated())
    }

    func testProIsUnlockedAsTheBuildAllows() {
        // The direct download: a code, and the app stores' copies sell Pro there.
        XCTAssertEqual(WelcomeInfo.proLines(.inactive), [.code, .storeCopies])
        // The Mac App Store build sells Pro and takes no code.
        var appStore = ProState.inactive
        appStore.codes = false
        appStore.stores = [.appStore]
        XCTAssertEqual(WelcomeInfo.proLines(appStore), [.store])
        XCTAssertEqual(WelcomeInfo.proLines(preview: false, codes: true, sellsInStore: true), [.code, .store])
        // With accounts (ADR-0057) the line speaks of both.
        var accounts = ProState.inactive
        accounts.accounts = true
        XCTAssertEqual(WelcomeInfo.proLines(accounts), [.account, .storeCopies])
        var preview = ProState.inactive
        preview.preview = true
        XCTAssertEqual(WelcomeInfo.proLines(preview), [.preview])
    }

    func testThePrivacySentenceSaysWhatACodeSendsInThisBuild() {
        // Without a Pro server: the public list. Made with one: the Mac signs in with it (ADR-0043 §8).
        XCTAssertEqual(WelcomeInfo.codeCheck(.inactive), .list)
        var server = ProState.inactive
        server.signsIn = true
        XCTAssertEqual(WelcomeInfo.codeCheck(server), .server)
    }

    func testTheInstallPathIsTheBundlesOwn() {
        XCTAssertEqual(WelcomeInfo.installPath(), Bundle.main.bundleURL.standardizedFileURL.path)
        XCTAssertTrue(WelcomeInfo.installPath().hasSuffix(".app") || WelcomeInfo.installPath().hasSuffix("/"),
                      "the test host is an app bundle")
    }

    func testClosingTheGuideSendsItSeenOnce() {
        let client = FakeCoreClient()
        let settings = SettingsStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        let welcome = WelcomeStore()
        welcome.start(seen: false, automated: false)
        XCTAssertTrue(welcome.shown)
        welcome.close(settings: settings)
        XCTAssertFalse(welcome.shown)
        guard case .setSettings(let sent)? = client.sent.last else {
            return XCTFail("closing sends the settings: \(client.sent)")
        }
        XCTAssertTrue(sent.welcomeSeen)
        // Already seen (the change in flight): nothing more is sent.
        let count = client.sent.count
        welcome.show()
        welcome.close(settings: settings)
        XCTAssertEqual(client.sent.count, count)
        welcome.start(seen: true, automated: false)
        XCTAssertFalse(welcome.shown)
    }
}
