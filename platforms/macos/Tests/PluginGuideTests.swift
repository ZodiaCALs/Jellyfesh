// v0.1.2: the plugin guide (ADR-0048; docs/ui.md, "Plugin Guide"): when it is to open by itself, its pages in
// each build, turning them, and that closing it sends the settings with it seen, once. Its sheet with its keys
// is in FirstStartTests.

import XCTest
@testable import Jellyfesh

@MainActor
final class PluginGuideTests: XCTestCase {
    func testItIsToOpenByItselfUntilItWasSeenButNotUnderTests() {
        let guide = PluginGuideStore()
        guide.start(seen: false, automated: false)
        XCTAssertTrue(guide.waits)
        XCTAssertFalse(guide.shown, "until nothing is in its way")
        guide.show()
        XCTAssertTrue(guide.shown)
        XCTAssertFalse(guide.waits, "once, however it was opened")

        guide.start(seen: true, automated: false)
        XCTAssertFalse(guide.waits)
        guide.start(seen: false)
        XCTAssertFalse(guide.waits, "these tests run under XCTest")
    }

    func testABuildThatInstallsNothingHasNoUnofficialPlugins() {
        XCTAssertEqual(PluginGuidePage.pages(installs: true),
                       [.whatPluginsAre, .addSource, .unofficial, .manage, .install])
        XCTAssertEqual(PluginGuidePage.pages(installs: false), [.whatPluginsAre, .addSource, .manage, .install])
    }

    func testThePagesTurnAndStopAtTheEnds() {
        let guide = PluginGuideStore()
        guide.show()
        guide.turn(by: -1, of: 5)
        XCTAssertEqual(guide.page, 0)
        for _ in 0..<7 { guide.turn(by: 1, of: 5) }
        XCTAssertEqual(guide.page, 4)
        guide.turn(by: -1, of: 5)
        XCTAssertEqual(guide.page, 3)
        guide.show()
        XCTAssertEqual(guide.page, 0, "it opens at its first page")
    }

    func testClosingItSendsItSeenOnce() {
        let client = FakeCoreClient()
        let settings = SettingsStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        let guide = PluginGuideStore()
        guide.start(seen: false, automated: false)
        guide.show()
        guide.close(settings: settings)
        XCTAssertFalse(guide.shown)
        guard case .setSettings(let sent)? = client.sent.last else {
            return XCTFail("closing sends the settings: \(client.sent)")
        }
        XCTAssertTrue(sent.pluginGuideSeen)
        let count = client.sent.count
        guide.show()
        guide.close(settings: settings)
        XCTAssertEqual(client.sent.count, count, "opened again, it changes nothing")
    }

    func testWhatIsInstalledMeanwhileIsShown() {
        let before: Set<String> = ["org.example.subsonic"]
        let now = [Fixture.plugin(), Fixture.plugin("org.example.new", badge: .community)]
        XCTAssertEqual(PluginGuideStore.installed(since: before, in: now).map(\.id), ["org.example.new"])
        XCTAssertEqual(PluginGuideStore.installed(since: nil, in: now), [], "not open yet")
    }
}
