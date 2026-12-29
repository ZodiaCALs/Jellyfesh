// v0.1.2: what opens by itself over the main window at a first start, on a real window: the welcome guide
// (ADR-0042), the plugin guide (ADR-0048) when that closes, and then the offer to sign this Mac in (ADR-0054),
// one after another and each once, with the keys that the two new ones answer.

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

@MainActor
final class FirstStartTests: XCTestCase {
    /// The main window's sheets on a window of their own.
    @MainActor
    private struct Stage {
        let client = FakeCoreClient()
        let model: AppModel
        let window: NSWindow

        init() {
            client.state.sources = PluginGuideSample.sources
            client.state.pro = SignInSample.state(prompt: true)
            model = AppModel(client: client)
            model.start()
            let view = NSHostingView(rootView: Color.clear.frame(width: 700, height: 660)
                .proSheet(in: .main)
                .welcomeSheet()
                .pluginGuideSheet()
                .signInOffer()
                .stores(model))
            view.sizingOptions = []
            window = NSWindow(contentRect: CGRect(x: 60, y: 60, width: 700, height: 660), styleMask: [.titled],
                              backing: .buffered, defer: false)
            window.isReleasedWhenClosed = false
            window.contentView = view
            model.system.mainWindow = window
        }

        func close() {
            window.close()
            model.shutdown()
        }
    }

    func testTheSheetsComeOneAfterAnotherAndAnswerTheirKeys() async throws {
        let stage = Stage()
        defer { stage.close() }
        let (client, model, window) = (stage.client, stage.model, stage.window)
        model.welcome.start(seen: false, automated: false)
        model.pluginGuide.start(seen: false, automated: false)
        window.makeKeyAndOrderFront(nil)

        let welcomed = await soon { window.attachedSheet != nil }
        XCTAssertTrue(welcomed, "the welcome guide opens")
        try await Task.sleep(for: .milliseconds(900))
        XCTAssertTrue(model.welcome.shown)
        XCTAssertFalse(model.pluginGuide.shown || model.pro.signInShown, "nothing opens over it")
        model.welcome.close(settings: model.settings)

        let guided = await soon { model.pluginGuide.shown && window.attachedSheet != nil }
        XCTAssertTrue(guided, "the plugin guide follows it")
        try await Task.sleep(for: .milliseconds(900))
        XCTAssertFalse(model.pro.signInShown)
        let guide = try XCTUnwrap(window.attachedSheet)
        XCTAssertEqual(guide.contentLayoutRect.width, PluginGuideSheet.size.width, accuracy: 1)
        XCTAssertEqual(guide.contentLayoutRect.height, PluginGuideSheet.size.height, accuracy: 1)
        try await press(.right, in: guide)
        XCTAssertEqual(model.pluginGuide.page, 1)
        try await press(.return, in: guide)
        XCTAssertEqual(model.pluginGuide.page, 2)
        try await press(.left, in: guide)
        XCTAssertEqual(model.pluginGuide.page, 1)
        for _ in 0..<3 { try await press(.right, in: guide) }
        XCTAssertEqual(model.pluginGuide.page, 4)
        try await press(.escape, in: guide)
        XCTAssertFalse(model.pluginGuide.shown, "Esc closes the last page too")
        guard case .setSettings(let sent)? = client.sent.last else {
            return XCTFail("closing sends the settings: \(client.sent)")
        }
        XCTAssertTrue(sent.pluginGuideSeen)

        let offered = await soon { model.pro.signInShown && window.attachedSheet != nil }
        XCTAssertTrue(offered, "the offer to sign this Mac in comes last")
        XCTAssertFalse(client.sent.contains(.signInDevice))
    }

    func testAReturnMeantForSomethingElseAgreesToNothing() async throws {
        let stage = Stage()
        defer { stage.close() }
        let (client, model, window) = (stage.client, stage.model, stage.window)
        window.makeKeyAndOrderFront(nil)
        let offered = await soon { window.attachedSheet != nil }
        XCTAssertTrue(offered)
        let offer = try XCTUnwrap(window.attachedSheet)
        XCTAssertFalse(send(.return, to: offer))
        XCTAssertFalse(client.sent.contains(.signInDevice))
        try await Task.sleep(for: .milliseconds(1_600))
        XCTAssertTrue(send(.return, to: offer))
        XCTAssertEqual(client.sent.last, .signInDevice)

        // It says why it failed, and closes in any way once.
        model.handle([.pro(SignInSample.state(prompt: true, refusal: .limit, devices: 3))])
        try await press(.escape, in: offer)
        XCTAssertEqual(client.sent.last, .putOffSignIn)
        let closed = await soon { window.attachedSheet == nil }
        XCTAssertTrue(closed)
        try await Task.sleep(for: .milliseconds(1_000))
        XCTAssertNil(window.attachedSheet, "it does not open by itself again")
    }

    func testTheOfferComesOnceNowPlayingHasOpened() async throws {
        let stage = Stage()
        defer { stage.close() }
        let (model, window) = (stage.model, stage.window)
        model.router.showNowPlaying(true, reduceMotion: false)
        window.makeKeyAndOrderFront(nil)
        let offered = await soon { model.pro.signInShown }
        XCTAssertTrue(offered)
        XCTAssertTrue(model.router.pagesCovered, "not while it was on its way")
    }

    // MARK: Keys

    private enum Key {
        case left, right, `return`, escape

        var code: UInt16 {
            switch self {
            case .left: return 123
            case .right: return 124
            case .return: return 36
            case .escape: return 53
            }
        }

        var characters: String {
            switch self {
            case .left: return "\u{F702}"
            case .right: return "\u{F703}"
            case .return: return "\r"
            case .escape: return "\u{1B}"
            }
        }
    }

    /// Whether something in the sheet has the key.
    private func send(_ key: Key, to window: NSWindow) -> Bool {
        let arrow = key == .left || key == .right
        guard let event = NSEvent.keyEvent(with: .keyDown, location: .zero,
                                           modifierFlags: arrow ? [.numericPad, .function] : [],
                                           timestamp: ProcessInfo.processInfo.systemUptime,
                                           windowNumber: window.windowNumber, context: nil, characters: key.characters,
                                           charactersIgnoringModifiers: key.characters, isARepeat: false,
                                           keyCode: key.code)
        else { return false }
        return window.performKeyEquivalent(with: event)
    }

    /// The key, then the sheet's next page, whose buttons have their own keys.
    private func press(_ key: Key, in window: NSWindow) async throws {
        XCTAssertTrue(send(key, to: window), "\(key) does something")
        try await Task.sleep(for: .milliseconds(400))
    }

    private func soon(_ condition: () -> Bool) async -> Bool {
        for _ in 0..<100 {
            if condition() { return true }
            try? await Task.sleep(for: .milliseconds(50))
        }
        return condition()
    }
}
