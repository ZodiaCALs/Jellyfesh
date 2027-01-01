// The Pro sheet (docs/ui.md "AI Lyrics, Customize and Pro"): opened by any Pro action while Pro is
// inactive. What Pro holds, Buy Jellyfesh Pro – {price} and Restore Purchases where this build sells
// Pro in the App Store, Sign In… where this build has accounts (ADR-0057; AccountSheets.swift), Enter Code…
// where codes work, Not Now, and the Licence Agreement and Privacy
// Policy where the build knows the website. Enter Code asks for the code and shows why the core
// refused one (ADR-0032). Both windows that offer Pro actions attach them (`proSheet(in:)`), and they
// show in the window that asked. Sign In This Device (ADR-0054, SignInDeviceSheet) opens like them.

import SwiftUI

extension View {
    /// The Pro sheet and Enter Code, for a window with Pro actions.
    func proSheet(in window: ProStore.SheetWindow) -> some View {
        modifier(ProSheetPresenter(window: window))
    }
}

private struct ProSheetPresenter: ViewModifier {
    var window: ProStore.SheetWindow
    @Environment(ProStore.self) private var pro

    func body(content: Content) -> some View {
        content
            .sheet(isPresented: Binding(get: { pro.sheetShown && pro.sheetWindow == window },
                                        set: { if !$0 { pro.sheetShown = false } })) {
                ProSheet()
                    .sheetGround()
            }
            .proSteps(shown: !pro.sheetShown && pro.sheetWindow == window)
    }
}

private extension View {
    /// The accounts' sheets, Enter Code and Sign In This Device, over the window or over the Pro sheet, whichever is in
    /// front. One may follow the other, once that has gone.
    func proSteps(shown: Bool) -> some View {
        modifier(ProSteps(shown: shown))
    }
}

private struct ProSteps: ViewModifier {
    var shown: Bool
    @Environment(ProStore.self) private var pro

    func body(content: Content) -> some View {
        content
            .sheet(isPresented: Binding(get: { shown && pro.codeEntryShown },
                                        set: { if !$0 { pro.codeEntryShown = false } }),
                   onDismiss: { pro.sheetGone() }) {
                CodeEntrySheet()
                    .sheetGround()
            }
            .sheet(item: Binding(get: { shown ? pro.accountSheet : nil }, set: { if $0 == nil { pro.accountSheet = nil } }),
                   onDismiss: { pro.sheetGone() }) { sheet in
                Group {
                    switch sheet {
                    case .signIn: SignInAccountSheet()
                    case .yourAccount: YourAccountSheet()
                    }
                }
                .sheetGround()
            }
            // Closed in any way, it was put off; it closes by itself once this Mac is signed in.
            .sheet(isPresented: Binding(get: { shown && pro.signInShown },
                                        set: { if !$0, pro.signInShown { pro.putOffSignIn() } }),
                   onDismiss: { pro.sheetGone() }) {
                SignInDeviceSheet()
                    .sheetGround()
            }
    }
}

struct ProSheet: View {
    @Environment(ProStore.self) private var pro
    @Environment(\.palette) private var palette

    private let links = AboutInfo.links(website: AboutInfo.buildWebsite())

    var body: some View {
        VStack(spacing: Tokens.Space.s4) {
            Image(systemName: "sparkles")
                .font(.system(size: 36, weight: .semibold))
                .foregroundStyle(palette[Tokens.Accent.accent])
                .accessibilityHidden(true)
            Text(verbatim: "Jellyfesh Pro")
                .font(.title2.weight(.bold))
                .accessibilityAddTraits(.isHeader)
            Text("AI Lyrics makes synced lyrics for any song. AI Sorting groups a playlist by language, singer, style and mood. Customize makes Jellyfesh yours: corners, glass, type, lyrics and layout.")
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
            VStack(spacing: Tokens.Space.s2) {
                if pro.sellsInAppStore {
                    Button {
                        pro.buy()
                    } label: {
                        if let price = pro.price {
                            Text("Buy Jellyfesh Pro – \(price)")
                                .frame(maxWidth: .infinity)
                        } else {
                            ProgressView()
                                .controlSize(.small)
                                .frame(maxWidth: .infinity)
                        }
                    }
                    .buttonStyle(.pillProminent)
                    .keyboardShortcut(.defaultAction)
                    .disabled(pro.buying || pro.price == nil)
                    Button("Restore Purchases") {
                        pro.restorePurchases()
                    }
                    .buttonStyle(.pill)
                    .disabled(pro.buying)
                }
                if pro.state.signIn?.needed == true {
                    Text(ProText.status(pro.state))
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                    Button("Sign In This Device…") {
                        pro.showSignIn()
                    }
                    .buttonStyle(.pillProminent)
                    .keyboardShortcut(.defaultAction)
                }
                if ProText.canSignIn(pro.state) {
                    // The suggested one, unless this Mac's own code only waits for its sign-in.
                    let suggested = pro.state.signIn?.needed != true
                    Button("Sign In…") {
                        pro.startSignIn()
                    }
                    .buttonStyle(PillButtonStyle(prominent: suggested))
                    .keyboardShortcut(suggested ? .defaultAction : nil)
                }
                if pro.state.codes {
                    Button("Enter Code…") {
                        pro.startCodeEntry()
                    }
                    .buttonStyle(.pill)
                }
                if let failure = pro.storeFailure {
                    Text(failure)
                        .font(.footnote)
                        .foregroundStyle(palette[Tokens.Semantic.danger])
                        .multilineTextAlignment(.center)
                }
            }
            .frame(maxWidth: 300)
            if let links {
                HStack(spacing: Tokens.Space.s2) {
                    PillLink("Licence Agreement", destination: links.licenceAgreement)
                    PillLink("Privacy Policy", destination: links.privacyPolicy)
                }
            }
            Button("Not Now") {
                pro.sheetShown = false
            }
            .buttonStyle(.pill)
            .keyboardShortcut(.cancelAction)
        }
        .padding(Tokens.Space.s6)
        .frame(width: 420)
        // Over the Pro sheet; Pro turning on closes both.
        .proSteps(shown: pro.sheetShown)
    }
}

/// Enter Code: the code (XXXXX-XXXXX-XXXXX-XXXXX), what entering it sends, Cancel and Activate, which reads
/// "Checking…" while the core reads the code list, and why the core refused a code.
struct CodeEntrySheet: View {
    @Environment(ProStore.self) private var pro
    @Environment(\.palette) private var palette
    @State private var code = ""
    /// A code was sent from this sheet: the core's answer about it shows.
    @State private var sent = false

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            Text("Enter Code")
                .font(.headline)
                .accessibilityAddTraits(.isHeader)
            TextField("Code", text: $code, prompt: Text(verbatim: "XXXXX-XXXXX-XXXXX-XXXXX"))
                .textFieldStyle(.roundedBorder)
                .font(.system(.body, design: .monospaced))
                .autocorrectionDisabled()
                .onSubmit(activate)
            if let problem = problem {
                Text(problem)
                    .font(.footnote)
                    .foregroundStyle(palette[Tokens.Semantic.danger])
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let sent = ProText.sent(pro.state) {
                Text(sent)
                    .font(.footnote)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: Tokens.Space.s2) {
                if pro.activating {
                    ProgressView()
                        .controlSize(.small)
                }
                Spacer()
                Button("Cancel", role: .cancel) {
                    pro.codeEntryShown = false
                }
                .buttonStyle(.pill)
                .keyboardShortcut(.cancelAction)
                Button(action: activate) {
                    Text(pro.activating ? String(localized: "Checking…") : String(localized: "Activate"))
                }
                .buttonStyle(.pillProminent)
                .keyboardShortcut(.defaultAction)
                .disabled(code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || pro.activating)
            }
        }
        .padding(Tokens.Space.s5)
        .frame(width: 420)
    }

    /// Why the code sent did not work: the core's reason, or the command's failure.
    private var problem: String? {
        guard sent, !pro.activating else { return nil }
        if let refused = pro.state.codeRefusal { return ProText.problem(refused, devices: pro.state.devicesInUse) }
        return pro.failure
    }

    private func activate() {
        guard !code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, !pro.activating else { return }
        sent = true
        pro.activate(code: code)
    }
}
