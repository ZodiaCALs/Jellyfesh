// v0.2.0: Jellyfesh Pro accounts in the app (ADR-0057; docs/accounts.md): what the sheets send and when they close, that a
// device goes for this one in both forms, and what the app says of each state and each refusal. The rules are the core's.

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

@MainActor
final class AccountTests: XCTestCase {
    private func store(_ state: ProState) -> (ProStore, FakeCoreClient) {
        let client = FakeCoreClient()
        let store = ProStore(client: client, tracker: CommandTracker())
        store.apply(state)
        return (store, client)
    }

    private let out = AccountSample.state(nil)

    // MARK: Signing in

    func testTheSheetLooksForTheServerAndClosesOnceSignedIn() {
        let (store, client) = store(out)
        store.startSignIn(in: .main)
        XCTAssertEqual(store.accountSheet, .signIn)
        XCTAssertEqual(client.sent, [.lookForAccounts], "nothing about the person is sent")
        store.signIn(name: "mika", password: "correct horse")
        XCTAssertEqual(client.sent.last, .signInAccount(name: "mika", password: "correct horse", insteadOf: nil))
        store.apply(AccountSample.state(version: 4, nil, doing: .signingIn))
        XCTAssertEqual(store.accountSheet, .signIn)
        XCTAssertNil(store.takeAccountNews())
        store.apply(AccountSample.state(version: 5))
        XCTAssertNil(store.accountSheet)
        XCTAssertEqual(store.takeAccountNews(), "Jellyfesh Pro is on.")
        XCTAssertNil(store.takeAccountNews(), "it is said once")
    }

    func testAnAccountWithoutProSaysSo() {
        let (store, _) = store(out)
        store.startSignIn(in: .main)
        store.apply(AccountSample.state(version: 4, nil, doing: .signingIn))
        store.apply(AccountSample.state(version: 5, AccountSample.account(.noPro)))
        XCTAssertNil(store.accountSheet)
        XCTAssertEqual(store.takeAccountNews(), "Signed in as mika.sato. This account has no Pro yet.")
    }

    func testARefusalKeepsTheSheetAndGoesWhenThePersonTypesAgain() {
        let (store, client) = store(out)
        store.startSignIn(in: .main)
        store.apply(AccountSample.state(version: 4, nil, doing: .signingIn))
        store.apply(AccountSample.state(version: 5, nil, refusal: .wrong))
        XCTAssertEqual(store.accountSheet, .signIn)
        store.forgetAccountRefusal()
        XCTAssertEqual(client.sent.last, .forgetAccountRefusal)
        let sent = client.sent.count
        store.apply(AccountSample.state(version: 6, nil))
        store.forgetAccountRefusal()
        XCTAssertEqual(client.sent.count, sent, "nothing to forget")
    }

    func testAnotherDeviceGoesForThisOne() {
        let (store, client) = store(out)
        store.startSignIn(in: .main)
        // Made with Make an Account the account is there already: what goes on is signing in.
        store.makeAccount(name: "mika", password: "correct horse", code: " abcde-fghjk \n")
        XCTAssertEqual(client.sent.last, .makeAccount(name: "mika", password: "correct horse", code: "abcde-fghjk"))
        store.apply(AccountSample.state(version: 4, nil, doing: .making))
        store.apply(AccountSample.state(version: 5, nil, refusal: .limit, devices: AccountSample.devices))
        XCTAssertEqual(store.accountSheet, .signIn)
        store.signIn(name: "mika", password: "correct horse", insteadOf: "c")
        XCTAssertEqual(client.sent.last, .signInAccount(name: "mika", password: "correct horse", insteadOf: "c"))
        store.makeAccount(name: "mika", password: "correct horse", code: "  ")
        XCTAssertEqual(client.sent.last, .makeAccount(name: "mika", password: "correct horse", code: nil))
    }

    func testTheCodeFollowsTheSheet() {
        let (store, _) = store(out)
        store.startSignIn(in: .main)
        store.enterCodeInstead()
        XCTAssertNil(store.accountSheet)
        XCTAssertFalse(store.codeEntryShown, "a window shows one sheet at a time")
        store.sheetGone()
        XCTAssertTrue(store.codeEntryShown)
    }

    // MARK: Your Account

    func testYourAccountReadsItsDevicesAndClosesWhenItIsOver() {
        let (store, client) = store(AccountSample.state())
        store.showAccount(in: .main, newPassword: true)
        XCTAssertEqual(store.accountSheet, .yourAccount)
        XCTAssertTrue(store.opensNewPassword)
        XCTAssertEqual(client.sent, [.loadAccountDevices])
        store.signOutDevice("b")
        XCTAssertEqual(client.sent.last, .signOutAccountDevices(device: "b"))
        store.signOutDevice(nil)
        XCTAssertEqual(client.sent.last, .signOutAccountDevices(device: nil), "all but this one")
        store.changePassword(current: "one", new: "two two two")
        XCTAssertEqual(client.sent.last, .changeAccountPassword(current: "one", new: "two two two"))
        // Signed out from elsewhere: Settings says it.
        store.apply(AccountSample.state(version: 4, AccountSample.account(.signedOut)))
        XCTAssertNil(store.accountSheet)

        store.apply(AccountSample.state(version: 5))
        store.showAccount(in: .main)
        XCTAssertFalse(store.opensNewPassword)
        store.deleteAccount(password: "two two two")
        XCTAssertEqual(client.sent.last, .deleteAccount(password: "two two two"))
        store.apply(AccountSample.state(version: 6, nil))
        XCTAssertNil(store.accountSheet, "it is gone")
    }

    func testSigningOutForgetsTheAccountHere() {
        let (store, client) = store(AccountSample.state())
        store.signOut()
        XCTAssertEqual(client.sent, [.leaveAccount])
        let (nobody, sent) = self.store(out)
        nobody.showAccount()
        XCTAssertNil(nobody.accountSheet)
        XCTAssertTrue(sent.sent.isEmpty)
    }

    // MARK: What the app says

    func testTheLineSaysHowTheAccountStands() {
        let now = ProText.date(AccountSample.now)
        func line(_ state: AccountStanding, _ change: (inout ProAccountInfo) -> Void = { _ in }) -> String {
            var account = AccountSample.account(state)
            change(&account)
            return ProText.status(AccountSample.state(account), now: now)
        }
        XCTAssertEqual(line(.on) { $0.checkedAtMs = AccountSample.now }, "Signed in as mika.sato · Pro is on · checked today")
        XCTAssertTrue(line(.on).hasPrefix("Signed in as mika.sato · Pro is on · checked "))
        XCTAssertEqual(line(.noPro), "Signed in as mika.sato. This account has no Pro yet.")
        XCTAssertEqual(line(.checking), "Checking your account…")
        XCTAssertTrue(line(.unchecked).hasPrefix("Couldn’t check your account; Pro stays on until "))
        XCTAssertEqual(line(.paused), "Pro is paused: connect to the internet so Jellyfesh can check your account.")
        XCTAssertEqual(line(.paused) { $0.problem = .unavailable },
                       "Pro is paused: the Jellyfesh Pro server didn’t answer. Try again later.")
        XCTAssertTrue(line(.expired).hasPrefix("Signed in as mika.sato. Pro of this account ended on "))
        XCTAssertEqual(line(.signedOut),
                       "This device was signed out of mika.sato, so Pro is off. Sign in again to use it here.")

        // The day of the last moment it works, while it works.
        var account = AccountSample.account()
        account.expiresMs = AccountSample.now
        XCTAssertEqual(ProText.accountEnd(account), "Pro of this account works until \(ProText.medium(ProText.date(AccountSample.now - 1))).")
        account.state = .expired
        XCTAssertNil(ProText.accountEnd(account))
        // Check Again brought nothing.
        account.problem = .offline
        XCTAssertEqual(ProText.accountProblem(account), "Couldn’t sign in: connect to the internet and try again.")
    }

    func testEveryRefusalHasItsWords() {
        let all: [AccountRefusal] = [.name, .password, .wrong, .taken, .closed, .codeNeeded, .codeInvalid, .codeTaken, .limit, .blocked,
                                     .tooManyTries, .full, .noServer, .offline, .unavailable, .invalid]
        XCTAssertEqual(Set(all.map { ProText.refusal($0) }).count, all.count)
        XCTAssertTrue(ProText.refusal(.limit, count: 3).contains("(3)"))
        XCTAssertEqual(ProText.refusal(.tooManyTries, waitMs: 540_000), "Too many tries. Try again in 9 minutes.")
        XCTAssertEqual(ProText.refusal(.tooManyTries, waitMs: 1), "Too many tries. Try again in a minute.", "rounded up")
        XCTAssertEqual(ProText.problem(.taken), ProText.refusal(.codeTaken))
    }

    func testWhatIsOffered() {
        XCTAssertTrue(ProText.canSignIn(out))
        XCTAssertFalse(ProText.canSignIn(AccountSample.state()))
        XCTAssertTrue(ProText.canSignIn(AccountSample.state(AccountSample.account(.signedOut))), "again")
        XCTAssertFalse(ProText.canSignIn(AccountSample.state(AccountSample.account(.noPro))))
        XCTAssertFalse(ProText.canSignIn(.inactive), "a build without accounts")

        for (state, offered) in [(AccountStanding.on, false), (.noPro, true), (.checking, true), (.unchecked, true), (.paused, true),
                                 (.expired, true), (.signedOut, false)] {
            XCTAssertEqual(ProText.canCheckAgain(AccountSample.state(AccountSample.account(state))), offered, "\(state)")
        }
        XCTAssertTrue(ProText.isChecking(AccountSample.state(AccountSample.account(.checking))))
        XCTAssertTrue(ProText.canEnterCode(AccountSample.state(AccountSample.account(.noPro))), "it joins the account")

        // A code that can't be joined stays beside the account, and has its own line.
        var both = AccountSample.state(AccountSample.account(.noPro))
        XCTAssertNil(ProText.codeLine(both))
        both.code = ProCodeInfo(suffix: "STVWX", state: .on, checkedAtMs: AccountSample.now, untilMs: nil, problem: nil, checkAtLaunch: true)
        XCTAssertEqual(ProText.status(both), "Signed in as mika.sato. This account has no Pro yet.")
        XCTAssertTrue(ProText.codeLine(both)?.contains("STVWX") == true)
    }

    func testADeviceIsNamedByWhatIsKnownOfIt() {
        let devices = AccountSample.devices
        XCTAssertEqual(ProText.deviceName(devices[0]), "Surface Laptop 5 · Windows 11")
        var bare = devices[0]
        bare.model = ""
        bare.os = ""
        XCTAssertEqual(ProText.deviceName(bare), "Windows")
        XCTAssertTrue(ProText.deviceUse(devices[0], now: ProText.date(AccountSample.now)).hasPrefix("Jellyfesh 0.2.0 · last used "))
        XCTAssertEqual(ProText.devices(AccountSample.account(), shown: 2), "Devices (2 of 3)")
        XCTAssertEqual(ProText.devices(AccountSample.account(limit: nil), shown: 2), "Devices")
    }
}

/// The sheets in a window, as people meet them.
@MainActor
final class AccountSheetTests: XCTestCase {
    private func show(_ view: some View, _ state: ProState) -> (NSWindow, AppModel, FakeCoreClient) {
        let client = FakeCoreClient()
        client.state.pro = state
        let model = AppModel(client: client)
        model.start()
        let host = NSHostingView(rootView: view.frame(width: 700, height: 660).stores(model))
        host.sizingOptions = []
        let window = NSWindow(contentRect: CGRect(x: 60, y: 60, width: 700, height: 660), styleMask: [.titled],
                              backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = host
        window.makeKeyAndOrderFront(nil)
        return (window, model, client)
    }

    private func close(_ window: NSWindow, _ model: AppModel) {
        if let sheet = window.attachedSheet { window.endSheet(sheet) }
        window.close()
        model.shutdown()
    }

    func testTheCodeComesOnceSignInHasGone() async throws {
        let (window, model, client) = show(Color.clear.proSheet(in: .main), AccountSample.state(nil))
        defer { close(window, model) }
        model.pro.startSignIn(in: .main)
        let opened = await soon { window.attachedSheet != nil }
        XCTAssertTrue(opened)
        let signIn = window.attachedSheet
        model.pro.enterCodeInstead()
        let followed = await soon {
            model.pro.codeEntryShown && window.attachedSheet != nil && window.attachedSheet !== signIn
        }
        XCTAssertTrue(followed)
        XCTAssertFalse(client.sent.contains { if case .signInAccount = $0 { return true } else { return false } })
    }

    func testDeletingAsksForThePassword() async throws {
        let (window, model, client) = show(YourAccountSheet(deleting: true), AccountSample.state(devices: AccountSample.devices))
        defer { close(window, model) }
        let asks = await soon { window.attachedSheet != nil }
        XCTAssertTrue(asks)
        let question = try XCTUnwrap(window.attachedSheet?.contentView)
        let field = try XCTUnwrap(question.all(NSSecureTextField.self).first, "with the password")
        XCTAssertTrue(question.window?.makeFirstResponder(field) == true)
        (field.currentEditor() as? NSTextView)?.insertText("two two two", replacementRange: NSRange(location: 0, length: 0))
        let button = try XCTUnwrap(question.all(NSButton.self).first { $0.title == "Delete Account" })
        button.performClick(nil)
        let sent = await soon { client.sent.contains(.deleteAccount(password: "two two two")) }
        XCTAssertTrue(sent, "\(client.sent)")
    }
}
