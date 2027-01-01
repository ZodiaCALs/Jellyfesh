// Jellyfesh Pro (ADR-0021, ADR-0032; docs/ui.md "The Pro sheet"): the `Pro` slice, the Pro sheet that
// any Pro action opens while Pro is inactive, accounts (ADR-0057; docs/accounts.md), codes, the offer to
// sign this Mac in with the Pro server (ADR-0054; docs/sign-in-this-device.md), and in the Mac App Store
// build Buy and Restore Purchases.
// Where Pro comes from is the core's decision: the app reports what the App Store says
// (StoreKitPurchases, behind ProPurchasing) and sends the codes typed; the core checks them against
// the owner's list, and signs this Mac in only once the person said so.

import Foundation
import Observation

@MainActor
@Observable
final class ProStore {
    let client: CoreClient
    private let tracker: CommandTracker

    /// The window whose sheets show the Pro sheet and Enter Code.
    enum SheetWindow {
        case main, settings
    }

    private(set) var state: ProState = .inactive
    /// The Pro sheet is open.
    var sheetShown = false
    /// Where the Pro sheet and Enter Code show.
    private(set) var sheetWindow: SheetWindow = .main
    /// Enter Code… is open.
    var codeEntryShown = false
    /// Sign In to Jellyfesh Pro, or Your Account, while it is open (ADR-0057).
    var accountSheet: AccountSheet?
    /// Your Account opens at Change Password.
    private(set) var opensNewPassword = false
    /// What signing in came to, for the app to say once (`takeAccountNews`).
    @ObservationIgnored private var accountNews: String?
    /// Sign In This Device is open.
    private(set) var signInShown = false
    /// The offer it shows: the last there was, so that it keeps its words while it closes.
    private(set) var offer: ProSignInInfo?
    /// The offer was closed, and the core has not answered that yet: it opens by itself once.
    private var offerClosed = false
    /// A code was sent and the core has not answered yet: Activate reads "Checking…".
    private(set) var activating = false
    /// Why the last code command failed, when it failed as a command (the core words a refused
    /// code as `codeRefusal` instead).
    private(set) var failure: String?
    /// Buy's price from the App Store, once it is known (App Store builds).
    private(set) var price: String?
    /// A purchase or a restore is under way.
    private(set) var buying = false
    /// Why the last purchase or restore did not go through.
    private(set) var storeFailure: String?

    enum AccountSheet: Identifiable {
        case signIn, yourAccount
        var id: Self { self }
    }

    /// What opens once the sheet that closes has gone: a window shows one sheet at a time.
    private enum Following {
        case codeEntry, signIn, account
    }

    @ObservationIgnored private var following: Following?
    @ObservationIgnored private var sentCodeVersion: UInt64?
    @ObservationIgnored private var purchasing: ProPurchasing?

    init(client: CoreClient, tracker: CommandTracker) {
        self.client = client
        self.tracker = tracker
    }

    /// True when a code just entered, or this Mac just signed in, turned Pro on: the app says so once.
    @discardableResult
    func apply(_ state: ProState) -> Bool {
        var turnedOn = false
        if state.active {
            // Nothing is left to sell.
            sheetShown = false
        }
        if let offer = state.signIn { self.offer = offer }
        if state.signIn?.prompt != true { offerClosed = false }
        if signInShown {
            if state.signIn == nil {
                // Signed in, or there is nothing to sign in with any more.
                signInShown = false
                turnedOn = state.active && !self.state.active
            } else if state.signIn?.codeNeeded == true {
                // Entering the code again signs this Mac in.
                following = .codeEntry
                putOffSignIn()
            }
        }
        if let sent = sentCodeVersion, state.version > sent, !state.entering {
            // The core answered the code: kept, or with the reason it was refused.
            activating = false
            sentCodeVersion = nil
            if state.codeRefusal == nil, state.code != nil {
                turnedOn = state.active
                // A code that is kept turns Pro on only once this Mac may sign in with it.
                if codeEntryShown, !state.active, state.signIn != nil { following = .signIn }
                codeEntryShown = false
            }
        }
        accountMoved(to: state)
        self.state = state
        return turnedOn
    }

    var isActive: Bool { state.active }

    /// For a Pro action: true when Pro is active and the action can go ahead; otherwise opens the
    /// Pro sheet in `window` and returns false.
    @discardableResult
    func require(in window: SheetWindow = .main) -> Bool {
        guard !state.active else { return true }
        sheetWindow = window
        sheetShown = true
        return false
    }

    /// Activate: sends the code as typed (the core ignores case, spaces and dashes) and waits for
    /// the core to read the list.
    func activate(code: String) {
        let trimmed = code.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        failure = nil
        activating = true
        sentCodeVersion = state.version
        let id = client.send(.enterCode(code: trimmed))
        tracker.watch(id) { [weak self] message in
            self?.activating = false
            self?.sentCodeVersion = nil
            self?.failure = message
        }
    }

    /// Remove Code (asked first by the view).
    func removeCode() {
        failure = nil
        let id = client.send(.removeCode)
        tracker.watch(id) { [weak self] message in
            self?.failure = message
        }
    }

    /// Check Again: the core checks the code now.
    func checkAgain() {
        let id = client.send(.checkCode)
        tracker.watch(id) { [weak self] message in
            self?.failure = message
        }
    }

    /// Opens Enter Code, clearing what the last code's answer said: in `window`, or where the Pro
    /// sheet is when it is asked from there.
    func startCodeEntry(in window: SheetWindow? = nil) {
        failure = nil
        if let window {
            sheetWindow = window
        }
        codeEntryShown = true
    }

    /// Enter Code or Sign In This Device has gone from the window.
    func sheetGone() {
        let next = following
        following = nil
        switch next {
        case .codeEntry?: startCodeEntry()
        case .signIn?: showSignIn()
        case .account?: accountSheet = .signIn
        case nil: break
        }
    }

    // MARK: Accounts (ADR-0057; docs/accounts.md)

    /// Sign In…: the core looks for the Pro server meanwhile, and asks it who makes accounts.
    func startSignIn(in window: SheetWindow? = nil) {
        if let window { sheetWindow = window }
        // From Your Account, once that has gone.
        if accountSheet == .yourAccount {
            following = .account
            accountSheet = nil
        } else {
            accountSheet = .signIn
        }
        ask(.lookForAccounts)
    }

    /// Your Account…, with its devices as the server has them now; `newPassword`: at Change Password.
    func showAccount(in window: SheetWindow? = nil, newPassword: Bool = false) {
        guard state.account != nil else { return }
        if let window { sheetWindow = window }
        opensNewPassword = newPassword
        accountSheet = .yourAccount
        ask(.loadAccountDevices)
    }

    /// The code instead of an account, or beside one: once the sheet has gone.
    func enterCodeInstead() {
        following = .codeEntry
        accountSheet = nil
    }

    /// `insteadOf`: the device that is signed out for this one, once the account has as many as it allows.
    func signIn(name: String, password: String, insteadOf device: String? = nil) {
        ask(.signInAccount(name: name, password: password, insteadOf: device))
    }

    func makeAccount(name: String, password: String, code: String) {
        let code = code.trimmingCharacters(in: .whitespacesAndNewlines)
        ask(.makeAccount(name: name, password: password, code: code.isEmpty ? nil : code))
    }

    /// Sign Out (asked first by the view): this Mac forgets the account, also without the internet.
    func signOut() {
        accountSheet = nil
        ask(.leaveAccount)
    }

    /// Signs one of the account's devices out, or with nil all but this one.
    func signOutDevice(_ id: String?) { ask(.signOutAccountDevices(device: id)) }
    func changePassword(current: String, new: String) { ask(.changeAccountPassword(current: current, new: new)) }
    func deleteAccount(password: String) { ask(.deleteAccount(password: password)) }

    /// The person types again, or the sheet has closed: what was wrong is over.
    func forgetAccountRefusal() {
        if state.accountRefusal != nil { ask(.forgetAccountRefusal) }
    }

    /// What signing in came to, once.
    func takeAccountNews() -> String? {
        defer { accountNews = nil }
        return accountNews
    }

    /// The slice says what came of it (`accountRefusal`); the command's failure says the same.
    private func ask(_ command: CoreCommand) {
        tracker.watch(client.send(command)) { _ in }
    }

    /// Closes the sheets whose work is done: Sign In once this Mac is signed in, both once it was signed out.
    private func accountMoved(to state: ProState) {
        switch accountSheet {
        case .signIn?:
            guard let account = state.account, state.accountActivity == nil, state.accountRefusal == nil,
                  self.state.accountActivity == .signingIn || self.state.accountActivity == .making else { return }
            accountSheet = nil
            if account.state != .signedOut {
                accountNews = state.active ? String(localized: "Jellyfesh Pro is on.") : ProText.accountLine(account)
            }
        case .yourAccount?:
            if state.account == nil || state.account?.state == .signedOut { accountSheet = nil }
        case nil:
            break
        }
    }

    // MARK: Sign In This Device (ADR-0054)

    /// The offer is to open by itself: the core says that the person has not seen it.
    var offersItself: Bool {
        guard let offer = state.signIn, offer.prompt, !offer.codeNeeded else { return false }
        return !offerClosed && !signInShown && !sheetShown && !codeEntryShown
    }

    /// Opens Sign In This Device: by itself, and with Sign In This Device… in Settings and the Pro sheet
    /// (Enter Code instead once the code has gone from the keychain).
    func showSignIn(in window: SheetWindow? = nil) {
        guard let offer = state.signIn else { return }
        if let window {
            sheetWindow = window
        }
        if offer.codeNeeded {
            startCodeEntry()
        } else {
            signInShown = true
        }
    }

    /// The person agreed: the core signs this Mac in, and the dialog closes once it has.
    func signInDevice() {
        guard let offer = state.signIn, !offer.signingIn else { return }
        // The dialog says why it failed (`ProSignInInfo.refusal`); the command says the same.
        tracker.watch(client.send(.signInDevice)) { _ in }
    }

    /// Not Now, and closing the dialog in any other way: it doesn't open by itself again.
    func putOffSignIn() {
        signInShown = false
        offerClosed = true
        tracker.watch(client.send(.putOffSignIn)) { _ in }
    }

    // MARK: The App Store

    /// Buy and Restore Purchases show: this build sells Pro in the App Store and can reach it.
    var sellsInAppStore: Bool { purchasing != nil && state.stores.contains(.appStore) }

    /// Starts the App Store side (App Store builds): reports what the person owns, then every
    /// change, and loads Buy's price.
    func attach(_ purchasing: ProPurchasing) async {
        self.purchasing = purchasing
        purchasing.listen { [weak self] entitlement in
            self?.report(entitlement)
        }
        report(await purchasing.currentEntitlement())
        price = await purchasing.price()
    }

    /// Buy Jellyfesh Pro. The sheet closes once the purchase completes; the core then turns Pro on.
    func buy() {
        guard let purchasing, !buying else { return }
        buying = true
        storeFailure = nil
        Task {
            do {
                if let entitlement = try await purchasing.purchase() {
                    report(entitlement)
                    sheetShown = false
                }
            } catch {
                storeFailure = error.localizedDescription
            }
            buying = false
        }
    }

    /// Restore Purchases: the App Store brings the person's purchases, and what they own is reported.
    func restorePurchases() {
        guard let purchasing, !buying else { return }
        buying = true
        storeFailure = nil
        Task {
            do {
                try await purchasing.sync()
                report(await purchasing.currentEntitlement())
            } catch {
                storeFailure = error.localizedDescription
            }
            buying = false
        }
    }

    private func report(_ entitlement: ProEntitlement) {
        Task { [client] in
            try? await client.setStoreEntitlement(entitlement)
        }
    }
}

/// Pro's words (docs/ui.md "AI Lyrics, Customize and Pro", "Settings › Extensions"; ADR-0032 §5).
enum ProText {
    static let name = "Jellyfesh Pro"

    /// The line under Jellyfesh Pro in Settings: where Pro comes from, what the account's or the code's
    /// checks said, or what Pro holds. "Today" is `calendar`'s day of `now`.
    static func status(_ state: ProState, now: Date = Date(), calendar: Calendar = .current) -> String {
        switch state.origin {
        case .preview: return String(localized: "Pro features are free in this preview build.")
        case .store: return String(localized: "Jellyfesh Pro · Purchased")
        case .code, .account, .none: break
        }
        if let account = state.account { return accountLine(account, now: now, calendar: calendar) }
        return codeLine(state, now: now, calendar: calendar)
            ?? String(localized: "AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.")
    }

    /// What the checks said of the code that is kept; nil without one. Beside an account it may be what gives Pro.
    static func codeLine(_ state: ProState, now: Date = Date(), calendar: Calendar = .current) -> String? {
        guard let code = state.code else { return nil }
        // Whatever the last check said: signing in is what turns it on.
        if state.signIn?.needed == true {
            return String(localized: "Pro is paused: sign in this device to use your code.")
        }
        switch code.state {
        case .on:
            let checked = date(code.checkedAtMs)
            if code.signedIn {
                if calendar.isDate(checked, inSameDayAs: now) {
                    return String(localized: "Pro is on · code …-\(code.suffix) · signed in on this device · checked today")
                }
                return String(localized: "Pro is on · code …-\(code.suffix) · signed in on this device · checked \(medium(checked))")
            }
            if calendar.isDate(checked, inSameDayAs: now) {
                return String(localized: "Pro is on · code …-\(code.suffix) · checked today")
            }
            return String(localized: "Pro is on · code …-\(code.suffix) · checked \(medium(checked))")
        case .checking:
            return String(localized: "Checking your code…")
        case .unchecked:
            let until = medium(date(code.untilMs ?? code.checkedAtMs))
            return String(localized: "Couldn't check your code; Pro stays on until \(until).")
        case .paused:
            switch code.problem ?? .offline {
            case .offline:
                return String(localized: "Pro is paused: connect to the internet so Jellyfesh can check your code.")
            case .unavailable:
                return String(localized: "Pro is paused: Jellyfesh couldn't get the code list. Try again later.")
            case .invalid:
                return String(localized: "Pro is paused: the code list couldn't be verified. Update Jellyfesh, then try again.")
            }
        case .removed:
            return String(localized: "This code was removed, so Pro is off.")
        case .expired:
            let last = medium(date((code.expiresMs ?? code.checkedAtMs + 1) - 1))
            return String(localized: "This code expired on \(last), so Pro is off.")
        case .signedOut:
            return String(localized: "This device was signed out of this code, so Pro is off. Enter the code again to sign it back in.")
        }
    }

    /// The line under the status while a code with an expiry works (ADR-0043 §4): "This code works
    /// until {date}.", the day of the last moment it works.
    static func expiry(_ state: ProState) -> String? {
        if state.preview { return nil }
        if case .store = state.origin { return nil }
        guard let code = state.code, let expires = code.expiresMs,
              [.on, .checking, .unchecked, .paused].contains(code.state) else { return nil }
        let last = medium(date(expires - 1))
        return String(localized: "This code works until \(last).")
    }

    /// The line under the status while Pro stays on without this Mac signed in (ADR-0054): until when.
    static func signInBy(_ state: ProState) -> String? {
        guard let offer = state.signIn, !offer.needed else { return nil }
        return String(localized: "Sign in this device by \(signInDay(offer)) to keep Pro on.")
    }

    /// The day Pro pauses unless this Mac signs in.
    static func signInDay(_ offer: ProSignInInfo) -> String {
        medium(date(offer.untilMs))
    }

    /// What entering a code sends (ADR-0043 §7), in Settings and Enter Code; nil in Preview builds and builds
    /// that take no codes. The list can name a server while the app runs, so it is asked each time.
    static func sent(_ state: ProState) -> String? {
        guard !state.preview, state.codes else { return nil }
        if state.signsIn {
            return String(localized: "Entering a code signs this device in with the Jellyfesh Pro server: Jellyfesh sends it a fingerprint of the code (never the code), a random ID for this installation, the device’s system and model, and the Jellyfesh version, and the server sees your IP address and approximate location. Checks at launch ask it again. Remove Code signs this device out.")
        }
        return String(localized: "Jellyfesh checks a code by downloading the public list of valid codes; it sends nothing about you or the code. If the code signs devices in, Jellyfesh asks you first.")
    }

    /// Why Enter Code refused a code; `devices` is how many devices a code at its limit is signed in on.
    static func problem(_ refusal: CodeRefusal, devices: UInt32? = nil) -> String {
        switch refusal {
        case .limit:
            let count = devices.map(String.init) ?? "?"
            return String(localized: "This code has reached its device limit (\(count)). Remove it from one of its devices, or ask the seller to sign one out.")
        case .expired:
            return String(localized: "This code has expired.")
        case .malformed: return String(localized: "That doesn't look like a Jellyfesh code.")
        case .taken: return String(localized: "This code belongs to another account. Sign in to that one.")
        case .notListed: return String(localized: "This code isn't valid. If you just got it, try again in a few minutes.")
        case .offline: return String(localized: "Couldn't check the code: connect to the internet and try again.")
        case .unavailable:
            return String(localized: "Couldn't check the code: Jellyfesh couldn't get the code list. Try again later.")
        case .invalid:
            return String(localized: "Couldn't check the code: the code list couldn't be verified. Update Jellyfesh, then try again.")
        }
    }

    /// Enter Code…: Pro is inactive in a build that takes codes.
    static func canEnterCode(_ state: ProState) -> Bool {
        state.codes && !state.active
    }

    /// Remove Code…: a code is kept.
    static func hasCode(_ state: ProState) -> Bool {
        state.codes && state.code != nil
    }

    /// Check Again: the status line is about an account or a code whose last check failed, or that expired (an
    /// extension brings it back); or an account that has no Pro yet, which it may have got meanwhile.
    static func canCheckAgain(_ state: ProState) -> Bool {
        guard state.codes || state.accounts, !state.preview else { return false }
        if case .store = state.origin { return false }
        if let account = state.account, account.state != .on, account.state != .signedOut { return true }
        guard let code = state.code else { return false }
        return [.unchecked, .paused, .checking, .expired].contains(code.state)
    }

    /// A check is running: Check Again reads "Checking…" and is dimmed.
    static func isChecking(_ state: ProState) -> Bool {
        canCheckAgain(state) && (state.code?.state == .checking || state.account?.state == .checking)
    }

    static func date(_ ms: Int64) -> Date {
        Date(timeIntervalSince1970: TimeInterval(ms) / 1000)
    }

    /// The medium date in the person's locale.
    static func medium(_ date: Date) -> String {
        date.formatted(date: .abbreviated, time: .omitted)
    }
}
