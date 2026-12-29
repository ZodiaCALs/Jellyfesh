// Sign In This Device (ADR-0054; docs/sign-in-this-device.md): the owner's list of codes names a Pro server, and
// this Mac isn't signed in with it. The dialog says why, what the server keeps, and until when Pro stays on
// without it; nothing is sent before the person agrees. It opens by itself once, after the first-launch
// guides, and with Sign In This Device… in Settings and the Pro sheet.

import SwiftUI

extension View {
    /// The offer to sign this Mac in, which opens by itself over the main window (`proSheet(in:)` has its sheet).
    func signInOffer() -> some View {
        modifier(SignInOffer())
    }
}

private struct SignInOffer: ViewModifier {
    @Environment(ProStore.self) private var pro
    @Environment(WelcomeStore.self) private var welcome
    @Environment(PluginGuideStore.self) private var guide

    func body(content: Content) -> some View {
        content.opensByItself(when: { pro.offersItself && !welcome.shown && !guide.shown && !guide.waits }) {
            pro.showSignIn(in: .main)
        }
    }
}

struct SignInDeviceSheet: View {
    @Environment(ProStore.self) private var pro
    @Environment(\.palette) private var palette
    /// Return agrees only once the dialog has been there for a moment: it opens by itself, and a Return that was
    /// meant for something else sends nothing.
    @State private var takesReturn = false

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            HStack(spacing: Tokens.Space.s3) {
                Image(systemName: "laptopcomputer")
                    .font(.system(size: 20))
                    .foregroundStyle(palette[Tokens.Accent.accentText])
                    .frame(width: 48, height: 48)
                    .background(Circle().fill(palette[Tokens.Accent.accentSoft]))
                    .accessibilityHidden(true)
                Text("Sign In This Device")
                    .font(.title2.weight(.bold))
                    .accessibilityAddTraits(.isHeader)
            }
            // What the core said last: nothing changes while the dialog slides away.
            if let offer = pro.state.signIn ?? pro.offer {
                Group {
                    Text("Your Jellyfesh Pro code now signs in the devices it is used on, so that the seller can see and limit where it is used.")
                    Text("If you sign in, the Jellyfesh Pro server keeps this device’s system and model, the Jellyfesh version, the IP address and the place it suggests, and the times of the first sign-in and the last check, and it counts how often the code is used each day. It never gets the code itself or anything about your music.")
                    if offer.needed {
                        Text("Jellyfesh Pro is paused until you sign in. Your music and everything else go on as before.")
                    } else {
                        Text("Jellyfesh Pro stays on until \(ProText.signInDay(offer)) without it, then pauses until you sign in. Your music and everything else go on as before.")
                    }
                }
                .fixedSize(horizontal: false, vertical: true)
                if let refusal = offer.refusal, !offer.signingIn {
                    Text(ProText.problem(refusal, devices: offer.devicesInUse))
                        .font(.footnote)
                        .foregroundStyle(palette[Tokens.Semantic.danger])
                        .fixedSize(horizontal: false, vertical: true)
                }
                HStack(spacing: Tokens.Space.s2) {
                    if offer.signingIn {
                        ProgressView()
                            .controlSize(.small)
                    }
                    Spacer(minLength: 0)
                    Button("Not Now") {
                        pro.putOffSignIn()
                    }
                    .buttonStyle(.pill)
                    .keyboardShortcut(.cancelAction)
                    Button(offer.signingIn ? LocalizedStringKey("Signing In…") : LocalizedStringKey("Sign In This Device")) {
                        pro.signInDevice()
                    }
                    .buttonStyle(.pillProminent)
                    .keyboardShortcut(takesReturn ? .defaultAction : nil)
                    .disabled(offer.signingIn)
                }
            }
        }
        .padding(Tokens.Space.s6)
        .frame(width: 480)
        .task {
            try? await Task.sleep(for: .seconds(1))
            takesReturn = true
        }
    }
}
