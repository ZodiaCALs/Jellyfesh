// v0.1.2: Sign In This Device (ADR-0054; docs/sign-in-this-device.md): the offer opens by itself once, Not Now
// puts it off, the dialog closes once this Mac is signed in, Enter Code and it follow each other, and what
// Settings says meanwhile. Its sheet on a window, with its keys, is in FirstStartTests; the rules (the 14
// days, when it is needed) are the core's.

import XCTest
@testable import Jellyfesh

@MainActor
enum SignInSample {
    /// 5 January 2027.
    static let untilMs: Int64 = 1_799_150_400_000

    /// A code entered before there was a server: Pro is on until that day, or paused for the sign-in.
    static func state(version: UInt64 = 3, needed: Bool = false, prompt: Bool = false, signingIn: Bool = false,
                      refusal: CodeRefusal? = nil, devices: UInt32? = nil, codeNeeded: Bool = false) -> ProState {
        var state = ProState.inactive
        state.version = version
        state.active = !needed
        state.origin = needed ? .none : .code(suffix: "STVWX")
        state.code = ProCodeInfo(suffix: "STVWX", state: needed ? .paused : .on,
                                 checkedAtMs: untilMs - 14 * 86_400_000, untilMs: nil, problem: nil, checkAtLaunch: true)
        state.signsIn = true
        state.signIn = ProSignInInfo(untilMs: untilMs, needed: needed, prompt: prompt, signingIn: signingIn,
                                     refusal: refusal, devicesInUse: devices, codeNeeded: codeNeeded)
        return state
    }

    /// This Mac is signed in.
    static func signedIn(version: UInt64 = 9) -> ProState {
        var signedIn = Self.state(version: version)
        signedIn.code?.signedIn = true
        signedIn.signIn = nil
        return signedIn
    }
}

@MainActor
final class SignInDeviceTests: XCTestCase {
    private func store(_ state: ProState) -> (ProStore, FakeCoreClient, CommandTracker) {
        let client = FakeCoreClient()
        let tracker = CommandTracker()
        let store = ProStore(client: client, tracker: tracker)
        store.apply(state)
        return (store, client, tracker)
    }

    func testTheOfferOpensByItselfOnce() {
        let (store, client, _) = store(SignInSample.state(prompt: true))
        XCTAssertTrue(store.offersItself)
        store.showSignIn(in: .main)
        XCTAssertTrue(store.signInShown)
        XCTAssertFalse(store.offersItself)
        store.putOffSignIn()
        XCTAssertEqual(client.sent, [.putOffSignIn])
        XCTAssertFalse(store.signInShown)
        XCTAssertFalse(store.offersItself, "the core has not answered yet")
        // Something else about Pro changes meanwhile, then the core says that it was seen.
        store.apply(SignInSample.state(version: 4, prompt: true))
        XCTAssertFalse(store.offersItself)
        store.apply(SignInSample.state(version: 5))
        XCTAssertFalse(store.offersItself)
        // Settings opens it again.
        store.showSignIn(in: .main)
        XCTAssertTrue(store.signInShown)
    }

    func testItDoesNotOpenByItselfOverTheOtherProSheets() {
        let (store, _, _) = store(SignInSample.state(needed: true, prompt: true))
        store.require()
        XCTAssertTrue(store.sheetShown)
        XCTAssertFalse(store.offersItself)
        store.sheetShown = false
        store.startCodeEntry(in: .main)
        XCTAssertFalse(store.offersItself)
        store.codeEntryShown = false
        XCTAssertTrue(store.offersItself)
    }

    func testWithoutAnOfferThereIsNothingToOpen() {
        let (store, client, _) = store(.inactive)
        XCTAssertFalse(store.offersItself)
        store.showSignIn()
        store.signInDevice()
        XCTAssertFalse(store.signInShown)
        XCTAssertTrue(client.sent.isEmpty)
    }

    func testSigningInClosesTheDialogAndTurnsProOn() {
        let (store, client, tracker) = store(SignInSample.state(needed: true))
        store.showSignIn()
        store.signInDevice()
        XCTAssertEqual(client.sent, [.signInDevice])
        XCTAssertFalse(store.apply(SignInSample.state(version: 4, needed: true, signingIn: true)))
        store.signInDevice()
        XCTAssertEqual(client.sent.count, 1, "once while it runs")
        // It failed: the dialog stays with the reason, and the command's failure is not said a second time.
        XCTAssertFalse(store.apply(SignInSample.state(version: 5, needed: true, refusal: .limit, devices: 3)))
        XCTAssertTrue(store.signInShown)
        XCTAssertEqual(store.offer?.refusal, .limit)
        XCTAssertTrue(tracker.fail(1, message: "This code has reached its device limit"), "somebody took it")
        // The next try works.
        store.signInDevice()
        XCTAssertTrue(store.apply(SignInSample.signedIn()), "Jellyfesh Pro is on.")
        XCTAssertFalse(store.signInShown)
        XCTAssertNotNil(store.offer, "the dialog keeps its words while it closes")
        XCTAssertFalse(client.sent.contains(.putOffSignIn))
    }

    func testProThatWasOnAllTheTimeIsNotAnnounced() {
        let (store, _, _) = store(SignInSample.state(prompt: true))
        store.showSignIn()
        store.signInDevice()
        XCTAssertFalse(store.apply(SignInSample.signedIn()))
        XCTAssertFalse(store.signInShown)
    }

    func testACodeThatLeftTheKeychainIsEnteredAgain() {
        let (store, client, _) = store(SignInSample.state(needed: true, prompt: true))
        store.showSignIn()
        store.signInDevice()
        store.apply(SignInSample.state(version: 4, needed: true, prompt: true, codeNeeded: true))
        XCTAssertFalse(store.signInShown)
        XCTAssertEqual(client.sent, [.signInDevice, .putOffSignIn], "it was seen")
        XCTAssertFalse(store.codeEntryShown, "not before the dialog has gone")
        store.sheetGone()
        XCTAssertTrue(store.codeEntryShown)
        // Cancelled: Sign In This Device… opens Enter Code from now on.
        store.codeEntryShown = false
        store.sheetGone()
        XCTAssertFalse(store.codeEntryShown || store.signInShown || store.offersItself)
        store.showSignIn(in: .main)
        XCTAssertTrue(store.codeEntryShown)
        XCTAssertFalse(store.signInShown)
    }

    func testACodeThatIsKeptAndSignsDevicesInOpensTheDialog() {
        let (store, _, _) = store(.inactive)
        store.startCodeEntry(in: .main)
        store.activate(code: "ABCDE-FGHJK-MNPQR-STVWX")
        XCTAssertFalse(store.apply(SignInSample.state(version: 4, needed: true, prompt: true)),
                       "a code that is kept no longer means that Pro is on")
        XCTAssertFalse(store.codeEntryShown)
        XCTAssertFalse(store.signInShown, "not before Enter Code has gone")
        store.sheetGone()
        XCTAssertTrue(store.signInShown)
        store.sheetGone()
        XCTAssertTrue(store.signInShown, "nothing else follows")
    }

    func testACodeThatTurnsProOnSaysSoOnce() {
        let (store, _, _) = store(.inactive)
        store.startCodeEntry(in: .main)
        store.activate(code: "ABCDE-FGHJK-MNPQR-STVWX")
        XCTAssertTrue(store.apply(SignInSample.signedIn(version: 4)))
        XCTAssertFalse(store.apply(SignInSample.signedIn(version: 5)))
        XCTAssertFalse(store.codeEntryShown)
    }

    func testItsWordsInSettings() {
        let day = ProText.signInDay(ProSignInInfo(untilMs: SignInSample.untilMs, needed: false, prompt: false))
        let on = SignInSample.state()
        XCTAssertEqual(ProText.signInBy(on), String(localized: "Sign in this device by \(day) to keep Pro on."))
        XCTAssertTrue(ProText.status(on).hasPrefix("Pro is on"), ProText.status(on))
        // Paused for it, whatever the last check said.
        var paused = SignInSample.state(needed: true)
        paused.code?.problem = .offline
        XCTAssertEqual(ProText.status(paused), String(localized: "Pro is paused: sign in this device to use your code."))
        XCTAssertNil(ProText.signInBy(paused))
        XCTAssertNil(ProText.signInBy(SignInSample.signedIn()))
    }
}
