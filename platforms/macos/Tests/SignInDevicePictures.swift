// Pictures of Sign In This Device (ADR-0054): the dialog at the first offer, once it is needed, while it runs and
// after a try that failed, and the two sheets that lead to it. The states are SignInSample's; no server is
// asked. Settings › Extensions with the offer is among the scenes (ScreenshotScenes.swift).

import SwiftUI
@testable import Jellyfesh

@MainActor
struct SignInDeviceShot {
    enum Sheet {
        case offer, pro, code
    }

    var name: String
    var sheet = Sheet.offer
    var state: ProState
    var dark = false
    var japanese = false

    static let all: [SignInDeviceShot] = [
        SignInDeviceShot(name: "sign-in-this-device-light", state: SignInSample.state()),
        SignInDeviceShot(name: "sign-in-this-device-dark", state: SignInSample.state(), dark: true),
        SignInDeviceShot(name: "sign-in-this-device-needed-light", state: SignInSample.state(needed: true)),
        SignInDeviceShot(name: "sign-in-this-device-needed-dark", state: SignInSample.state(needed: true), dark: true),
        SignInDeviceShot(name: "sign-in-this-device-error-light",
                         state: SignInSample.state(needed: true, refusal: .limit, devices: 3)),
        SignInDeviceShot(name: "sign-in-this-device-error-dark",
                         state: SignInSample.state(needed: true, refusal: .offline), dark: true),
        SignInDeviceShot(name: "sign-in-this-device-running-light", state: SignInSample.state(signingIn: true)),
        SignInDeviceShot(name: "sign-in-this-device-japanese-light", state: SignInSample.state(), japanese: true),
        SignInDeviceShot(name: "sign-in-this-device-pro-sheet-light", sheet: .pro, state: SignInSample.state(needed: true)),
        SignInDeviceShot(name: "sign-in-this-device-enter-code-dark", sheet: .code, state: .inactive, dark: true),
    ]
}

struct SignInDeviceShotView: View {
    var shot: SignInDeviceShot

    var body: some View {
        let palette = shot.dark ? Palette.fallbackDark : .fallbackLight
        Group {
            switch shot.sheet {
            case .offer: SignInDeviceSheet()
            case .pro: ProSheet()
            case .code: CodeEntrySheet()
            }
        }
        .sheetGround()
        .background(Color(nsColor: .windowBackgroundColor))
        .environment(\.palette, palette)
        .environment(\.effects, Effects(still: true))
        .environment(\.locale, Locale(identifier: shot.japanese ? "ja" : "en"))
        .tint(palette[Tokens.Accent.accent])
    }
}
