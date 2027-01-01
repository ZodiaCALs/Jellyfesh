// What the app says of a Jellyfesh Pro account (docs/accounts.md): the line under Jellyfesh Pro, why something failed, and
// a device's two lines. The tables there are this file.

import Foundation

extension ProText {
    /// Who is signed in, and how its Pro stands.
    static func accountLine(_ account: ProAccountInfo, now: Date = Date(), calendar: Calendar = .current) -> String {
        let name = account.name
        switch account.state {
        case .on:
            let checked = date(account.checkedAtMs)
            if calendar.isDate(checked, inSameDayAs: now) {
                return String(localized: "Signed in as \(name) · Pro is on · checked today")
            }
            return String(localized: "Signed in as \(name) · Pro is on · checked \(medium(checked))")
        case .noPro:
            return String(localized: "Signed in as \(name). This account has no Pro yet.")
        case .checking:
            return String(localized: "Checking your account…")
        case .unchecked:
            let until = medium(date(account.untilMs ?? account.checkedAtMs))
            return String(localized: "Couldn’t check your account; Pro stays on until \(until).")
        case .paused:
            switch account.problem ?? .offline {
            case .offline:
                return String(localized: "Pro is paused: connect to the internet so Jellyfesh can check your account.")
            case .unavailable:
                return String(localized: "Pro is paused: the Jellyfesh Pro server didn’t answer. Try again later.")
            case .invalid:
                return String(localized: "Pro is paused: the server’s answer couldn’t be verified. Update Jellyfesh, then try again.")
            }
        case .expired:
            let last = medium(date((account.expiresMs ?? account.checkedAtMs + 1) - 1))
            return String(localized: "Signed in as \(name). Pro of this account ended on \(last).")
        case .signedOut:
            return String(localized: "This device was signed out of \(name), so Pro is off. Sign in again to use it here.")
        }
    }

    /// Under it while the account's Pro works and has an end: the day of the last moment it works.
    static func accountEnd(_ account: ProAccountInfo) -> String? {
        guard let expires = account.expiresMs, account.state == .on || account.state == .unchecked else { return nil }
        return String(localized: "Pro of this account works until \(medium(date(expires - 1))).")
    }

    /// Why Check Again brought nothing for an account without Pro, or whose Pro ended.
    static func accountProblem(_ account: ProAccountInfo) -> String? {
        guard let problem = account.problem, account.state == .noPro || account.state == .expired else { return nil }
        switch problem {
        case .offline: return refusal(.offline)
        case .unavailable: return refusal(.unavailable)
        case .invalid: return refusal(.invalid)
        }
    }

    /// Sign In…: this build has accounts, and nobody is signed in, or was signed out from elsewhere.
    static func canSignIn(_ state: ProState) -> Bool {
        guard state.accounts, !state.preview else { return false }
        if case .store = state.origin { return false }
        return state.account.map { $0.state == .signedOut } ?? !state.active
    }

    /// Why it wasn't done. `count`: how many devices the account is signed in on. `waitMs`: how long the server wants to
    /// be left alone.
    static func refusal(_ refusal: AccountRefusal, count: Int = 0, waitMs: Int64? = nil) -> String {
        switch refusal {
        case .name:
            return String(localized: "This name can’t be used. Use 3 to 64 letters, numbers and . _ - @ +, without spaces.")
        case .password: return String(localized: "Use at least 8 characters for the password.")
        case .wrong: return String(localized: "That name or password isn’t right.")
        case .taken: return String(localized: "This name is taken. Choose another, or sign in if it is yours.")
        case .closed: return String(localized: "New accounts are made by the seller. Ask them for one.")
        case .codeNeeded: return String(localized: "To make an account, enter your Jellyfesh Pro code.")
        case .codeInvalid: return String(localized: "This code can’t be used for an account. Check it, or ask the seller.")
        case .codeTaken: return String(localized: "This code belongs to another account. Sign in to that one.")
        case .limit:
            return String(localized: "This account is signed in on as many devices as it allows (\(count)). Choose one to sign out:")
        case .blocked: return String(localized: "This account can’t sign in now. Ask the seller.")
        case .tooManyTries:
            let minutes = Int(max(1, ((waitMs ?? 0) + 59_999) / 60_000))
            return String(localized: "Too many tries. Try again in \(minutes) minutes.")
        case .full: return String(localized: "No new accounts can be made right now. Try again later, or enter a code.")
        case .noServer: return String(localized: "Accounts aren’t set up yet. Enter a code instead.")
        case .offline: return String(localized: "Couldn’t sign in: connect to the internet and try again.")
        case .unavailable: return String(localized: "Couldn’t sign in: the Jellyfesh Pro server didn’t answer. Try again later.")
        case .invalid:
            return String(localized: "Couldn’t sign in: the server’s answer couldn’t be verified. Update Jellyfesh, then try again.")
        }
    }

    /// "Devices (2 of 3)", or Devices while any number may be signed in.
    static func devices(_ account: ProAccountInfo, shown: Int?) -> String {
        guard let limit = account.limit else { return String(localized: "Devices") }
        return String(localized: "Devices (\(shown ?? Int(account.devices)) of \(Int(limit)))")
    }

    /// "Mac14,2 · macOS 15.2": what is known of the device.
    static func deviceName(_ device: AccountDeviceInfo) -> String {
        let known = [device.model, device.os].filter { !$0.isEmpty }.joined(separator: " · ")
        return known.isEmpty ? platformName(device.platform) : known
    }

    private static func platformName(_ platform: String) -> String {
        switch platform {
        case "macos": return "macOS"
        case "windows": return "Windows"
        case "linux": return "Linux"
        case "android": return "Android"
        case "web": return "Jellyfesh Web"
        default: return platform
        }
    }

    /// "Jellyfesh 0.2.0 · last used yesterday".
    static func deviceUse(_ device: AccountDeviceInfo, now: Date = Date()) -> String {
        let used = min(date(device.lastMs), now).formatted(.relative(presentation: .named))
        return String(localized: "Jellyfesh \(device.app) · last used \(used)")
    }

    static func deviceSymbol(_ device: AccountDeviceInfo) -> String {
        switch device.platform {
        case "macos": return "laptopcomputer"
        case "windows": return "pc"
        case "android": return "smartphone"
        case "web": return "globe"
        default: return "desktopcomputer"
        }
    }
}
