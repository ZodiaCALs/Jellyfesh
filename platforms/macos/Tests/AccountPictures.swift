// Pictures of Jellyfesh Pro accounts (ADR-0057; docs/accounts.md): Sign In to Jellyfesh Pro in both its forms, what it says
// when something is wrong, the devices of an account that has as many as it allows, and Your Account. The states are
// AccountSample's, with invented people and devices; no server is asked. Settings › Extensions with an account is among
// the scenes (ScreenshotScenes.swift).

import SwiftUI
@testable import Jellyfesh

@MainActor
enum AccountSample {
    /// 5 January 2027.
    static let now: Int64 = 1_799_150_400_000
    private static let day: Int64 = 86_400_000

    static func account(_ state: AccountStanding = .on, devices: UInt32 = 2, limit: UInt32? = 3) -> ProAccountInfo {
        ProAccountInfo(name: "mika.sato", state: state, checkedAtMs: now - 2 * day, untilMs: state == .unchecked ? now + 9 * day : nil,
                       problem: state == .paused ? .offline : nil, expiresMs: state == .expired ? now - 3 * day : nil,
                       devices: devices, limit: limit)
    }

    static let devices: [AccountDeviceInfo] = [
        AccountDeviceInfo(id: "b", platform: "windows", os: "Windows 11", model: "Surface Laptop 5", app: "0.2.0",
                          firstMs: now - 90 * day, lastMs: now - day, thisDevice: false),
        AccountDeviceInfo(id: "a", platform: "macos", os: "macOS 15.2", model: "Mac14,2", app: "0.2.0",
                          firstMs: now - 40 * day, lastMs: now, thisDevice: true),
        AccountDeviceInfo(id: "c", platform: "android", os: "Android 15", model: "Pixel 9", app: "0.1.2",
                          firstMs: now - 200 * day, lastMs: now - 21 * day, thisDevice: false),
    ]

    /// Signed in to an account without Pro, whose password the seller made, with a code that could not be joined.
    static var withoutPro: ProState {
        var account = account(.noPro)
        account.temporaryPassword = true
        var state = state(account)
        state.code = ProCodeInfo(suffix: "STVWX", state: .expired, checkedAtMs: now, untilMs: nil, problem: nil,
                                 checkAtLaunch: true, expiresMs: now - 30 * day)
        return state
    }

    /// Somebody is signed in; Pro is on where the account's is.
    static func state(version: UInt64 = 3, _ account: ProAccountInfo? = account(), doing: AccountActivity? = nil,
                      refusal: AccountRefusal? = nil, devices: [AccountDeviceInfo]? = nil,
                      signUp: SignUpPolicy? = .open) -> ProState {
        var state = ProState.inactive
        state.version = version
        state.accounts = true
        state.account = account
        state.active = account?.state == .on || account?.state == .unchecked
        state.origin = state.active ? .account(name: account?.name ?? "") : .none
        state.accountActivity = doing
        state.accountRefusal = refusal
        state.accountDevices = devices
        state.signUp = signUp
        return state
    }
}

@MainActor
struct AccountShot {
    enum Sheet {
        case signIn, make, account, pro
    }

    var name: String
    var sheet = Sheet.signIn
    var state: ProState
    var dark = false
    var language = "en"

    private static var out: ProState { AccountSample.state(nil) }

    static var all: [AccountShot] {
        let others = AccountSample.devices.filter { !$0.thisDevice }
        var withCode = AccountSample.state(nil, signUp: .withCode)
        withCode.code = ProCodeInfo(suffix: "STVWX", state: .on, checkedAtMs: AccountSample.now, untilMs: nil, problem: nil,
                                    checkAtLaunch: true)
        var made = AccountSample.account()
        made.temporaryPassword = true
        made.expiresMs = AccountSample.now + 120 * 86_400_000
        return [
            AccountShot(name: "account-sign-in-light", state: out),
            AccountShot(name: "account-sign-in-dark", state: AccountSample.state(nil, refusal: .wrong), dark: true),
            AccountShot(name: "account-too-many-devices-light",
                        state: AccountSample.state(nil, refusal: .limit, devices: others)),
            AccountShot(name: "account-signing-in-light", state: AccountSample.state(nil, doing: .signingIn)),
            AccountShot(name: "account-make-light", sheet: .make, state: out),
            AccountShot(name: "account-make-code-dark", sheet: .make, state: AccountSample.state(nil, signUp: .withCode),
                        dark: true),
            AccountShot(name: "account-make-own-code-light", sheet: .make, state: withCode),
            AccountShot(name: "account-make-japanese-light", sheet: .make, state: out, language: "ja"),
            AccountShot(name: "account-your-account-light", sheet: .account,
                        state: AccountSample.state(devices: AccountSample.devices)),
            AccountShot(name: "account-your-account-dark", sheet: .account,
                        state: AccountSample.state(made, devices: AccountSample.devices), dark: true),
            AccountShot(name: "account-your-account-no-pro-light", sheet: .account,
                        state: AccountSample.state(AccountSample.account(.noPro, devices: 1, limit: nil),
                                                   devices: [AccountSample.devices[1]])),
            AccountShot(name: "account-your-account-chinese-light", sheet: .account,
                        state: AccountSample.state(devices: AccountSample.devices), language: "zh-Hans"),
            AccountShot(name: "account-pro-sheet-light", sheet: .pro, state: out),
        ]
    }
}

struct AccountShotView: View {
    var shot: AccountShot

    var body: some View {
        let palette = shot.dark ? Palette.fallbackDark : .fallbackLight
        Group {
            switch shot.sheet {
            case .signIn: SignInAccountSheet(name: "mika.sato")
            case .make: SignInAccountSheet(form: .make, name: "mika.sato")
            case .account: YourAccountSheet()
            case .pro: ProSheet()
            }
        }
        .sheetGround()
        .background(Color(nsColor: .windowBackgroundColor))
        .environment(\.palette, palette)
        .environment(\.effects, Effects(still: true))
        .environment(\.locale, Locale(identifier: shot.language))
        .tint(palette[Tokens.Accent.accent])
    }
}
