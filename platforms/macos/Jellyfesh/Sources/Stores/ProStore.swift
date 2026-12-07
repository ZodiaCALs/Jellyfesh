// Jellyfesh Pro (ADR-0021, ADR-0032; docs/ui.md "The Pro sheet"): the `Pro` slice, the Pro sheet that
// any Pro action opens while Pro is inactive, codes, and in the Mac App Store build Buy and Restore
// Purchases. Where Pro comes from is the core's decision: the app reports what the App Store says
// (StoreKitPurchases, behind ProPurchasing) and sends the codes typed; the core checks them against
// the owner's list.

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

    @ObservationIgnored private var sentCodeVersion: UInt64?
    @ObservationIgnored private var purchasing: ProPurchasing?

    init(client: CoreClient, tracker: CommandTracker) {
        self.client = client
        self.tracker = tracker
    }

    func apply(_ state: ProState) {
        self.state = state
        if state.active {
            // Nothing is left to sell.
            sheetShown = false
        }
        if let sent = sentCodeVersion, state.version > sent, !state.entering {
            // The core answered the code: kept, or with the reason it was refused.
            activating = false
            sentCodeVersion = nil
            if state.codeRefusal == nil, state.code != nil { codeEntryShown = false }
        }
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
    /// The line under Jellyfesh Pro in Settings: where Pro comes from, what the code's checks said,
    /// or what Pro holds. "Today" is `calendar`'s day of `now`.
    static func status(_ state: ProState, now: Date = Date(), calendar: Calendar = .current) -> String {
        switch state.origin {
        case .preview: return String(localized: "Pro features are free during the public beta.")
        case .store: return String(localized: "Jellyfesh Pro · Purchased")
        case .code, .none: break
        }
        guard let code = state.code else {
            return String(localized: "AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.")
        }
        switch code.state {
        case .on:
            let checked = date(code.checkedAtMs)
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
        }
    }

    /// Why Enter Code refused a code.
    static func problem(_ refusal: CodeRefusal) -> String {
        switch refusal {
        case .malformed: return String(localized: "That doesn't look like a Jellyfesh code.")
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

    /// Check Again: the status line is about a code whose last check failed.
    static func canCheckAgain(_ state: ProState) -> Bool {
        guard state.codes, !state.preview, let code = state.code else { return false }
        if case .store = state.origin { return false }
        return [.unchecked, .paused, .checking].contains(code.state)
    }

    /// A check is running: Check Again reads "Checking…" and is dimmed.
    static func isChecking(_ state: ProState) -> Bool {
        canCheckAgain(state) && state.code?.state == .checking
    }

    private static func date(_ ms: Int64) -> Date {
        Date(timeIntervalSince1970: TimeInterval(ms) / 1000)
    }

    /// The medium date in the person's locale.
    private static func medium(_ date: Date) -> String {
        date.formatted(date: .abbreviated, time: .omitted)
    }
}
