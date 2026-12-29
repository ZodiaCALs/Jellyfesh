// v0.1.2: the plugin guide (ADR-0048; docs/ui.md, "Plugin Guide"): when it opens by itself, its pages in each
// build, turning them, that closing it sends the settings with it seen, once, and the real sheets on a window:
// the welcome guide first, then this one, with its keys.

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

@MainActor
final class PluginGuideTests: XCTestCase {
    func testItOpensByItselfOnceNothingIsInItsWay() {
        let guide = PluginGuideStore()
        guide.start(seen: false, automated: false)
        XCTAssertTrue(guide.waits)
        guide.open(whenFree: false)
        XCTAssertFalse(guide.shown, "a sheet is open")
        guide.open(whenFree: true)
        XCTAssertTrue(guide.shown)
        XCTAssertFalse(guide.waits, "once")
    }

    func testItStaysShutOnceSeenAndUnderTests() {
        let seen = PluginGuideStore()
        seen.start(seen: true, automated: false)
        seen.open(whenFree: true)
        XCTAssertFalse(seen.shown)
        let tested = PluginGuideStore()
        tested.start(seen: false)
        tested.open(whenFree: true)
        XCTAssertFalse(tested.shown, "these tests run under XCTest")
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
        guide.open(whenFree: true)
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

    func testOpenedFromSettingsItWaitsNoMore() {
        let guide = PluginGuideStore()
        guide.start(seen: false, automated: false)
        guide.show()
        XCTAssertTrue(guide.shown)
        XCTAssertFalse(guide.waits)
    }

    func testWhatIsInstalledMeanwhileIsShown() {
        let before: Set<String> = ["org.example.subsonic"]
        let now = [Fixture.plugin(), Fixture.plugin("org.example.new", badge: .community)]
        XCTAssertEqual(PluginGuideStore.installed(since: before, in: now).map(\.id), ["org.example.new"])
        XCTAssertEqual(PluginGuideStore.installed(since: nil, in: now), [], "not open yet")
    }

    /// The real sheets on a window. A new person meets the welcome guide first; this one follows when it closes.
    func testTheSheetFollowsTheWelcomeGuideAndAnswersItsKeys() async throws {
        let client = FakeCoreClient()
        client.state.sources = PluginGuideSample.sources
        let model = AppModel(client: client)
        model.start()
        let view = NSHostingView(rootView: Color.clear.frame(width: 700, height: 660)
            .welcomeSheet()
            .pluginGuideSheet()
            .stores(model))
        view.sizingOptions = []
        let window = NSWindow(contentRect: CGRect(x: 60, y: 60, width: 700, height: 660), styleMask: [.titled],
                              backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = view
        model.system.mainWindow = window
        defer {
            window.close()
            model.shutdown()
        }
        window.makeKeyAndOrderFront(nil)
        model.welcome.start(seen: false, automated: false)
        model.pluginGuide.start(seen: false, automated: false)

        let welcome = await soon { window.attachedSheet != nil }
        XCTAssertTrue(welcome, "the welcome guide opens")
        try await Task.sleep(for: .milliseconds(700))
        XCTAssertTrue(model.welcome.shown)
        XCTAssertFalse(model.pluginGuide.shown, "not over the welcome guide")
        model.welcome.close(settings: model.settings)
        let followed = await soon { model.pluginGuide.shown && window.attachedSheet != nil }
        XCTAssertTrue(followed, "the plugin guide follows it")
        try await Task.sleep(for: .milliseconds(700))
        let sheet = try XCTUnwrap(window.attachedSheet)
        XCTAssertEqual(sheet.contentLayoutRect.width, PluginGuideSheet.size.width, accuracy: 1)
        XCTAssertEqual(sheet.contentLayoutRect.height, PluginGuideSheet.size.height, accuracy: 1)

        XCTAssertTrue(press("\u{F703}", code: 124, in: sheet), "→ goes on")
        await settle()
        XCTAssertEqual(model.pluginGuide.page, 1)
        XCTAssertTrue(press("\r", code: 36, in: sheet), "so does Return")
        await settle()
        XCTAssertEqual(model.pluginGuide.page, 2)
        XCTAssertTrue(press("\u{F702}", code: 123, in: sheet), "← goes back")
        await settle()
        XCTAssertEqual(model.pluginGuide.page, 1)
        for _ in 0..<3 {
            XCTAssertTrue(press("\u{F703}", code: 124, in: sheet))
            await settle()
        }
        XCTAssertEqual(model.pluginGuide.page, 4)
        XCTAssertTrue(press("\u{1B}", code: 53, in: sheet), "Esc closes the last page too")
        let closed = await soon { !model.pluginGuide.shown && window.attachedSheet == nil }
        XCTAssertTrue(closed)
        guard case .setSettings(let sent)? = client.sent.last else {
            return XCTFail("closing sends the settings: \(client.sent)")
        }
        XCTAssertTrue(sent.pluginGuideSeen)
    }

    private func press(_ characters: String, code: UInt16, in window: NSWindow) -> Bool {
        let arrow = code == 123 || code == 124
        guard let event = NSEvent.keyEvent(with: .keyDown, location: .zero,
                                           modifierFlags: arrow ? [.numericPad, .function] : [],
                                           timestamp: ProcessInfo.processInfo.systemUptime,
                                           windowNumber: window.windowNumber, context: nil, characters: characters,
                                           charactersIgnoringModifiers: characters, isARepeat: false, keyCode: code)
        else { return false }
        return window.performKeyEquivalent(with: event)
    }

    /// The page's crossfade and SwiftUI's next pass, after which the new page's buttons have their keys.
    private func settle() async {
        try? await Task.sleep(for: .milliseconds(400))
    }

    private func soon(_ condition: () -> Bool) async -> Bool {
        for _ in 0..<100 {
            if condition() { return true }
            try? await Task.sleep(for: .milliseconds(50))
        }
        return condition()
    }
}
