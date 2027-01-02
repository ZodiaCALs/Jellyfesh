// The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide"): where Jellyfesh is installed (the app's
// own path), what is free, what Jellyfesh Pro adds and how this build unlocks it, privacy in short,
// and the Licence Agreement, Privacy Policy and Terms of Sale as links to the website (links only:
// they are drafts until final). It opens once at launch while the core's `welcomeSeen` is off, and
// closing it (Continue or Esc) turns that on; Settings › About › Welcome Guide… opens it again.
// WelcomeInfo decides what it says.

import AppKit
import SwiftUI

extension View {
    /// The welcome guide, for the main window.
    func welcomeSheet() -> some View {
        modifier(WelcomeSheetPresenter())
    }
}

private struct WelcomeSheetPresenter: ViewModifier {
    @Environment(WelcomeStore.self) private var welcome
    @Environment(SettingsStore.self) private var settings
    @Environment(OpeningStore.self) private var opening

    func body(content: Content) -> some View {
        content
            // Once the opening animation has let the window through.
            .sheet(isPresented: Binding(get: { welcome.shown && opening.run == nil },
                                        set: { if !$0 { welcome.close(settings: settings) } })) {
                WelcomeSheet()
                    .sheetGround()
            }
    }
}

struct WelcomeSheet: View {
    @Environment(WelcomeStore.self) private var welcome
    @Environment(SettingsStore.self) private var settings
    @Environment(ProStore.self) private var pro
    @Environment(\.palette) private var palette

    private let links = AboutInfo.links(website: AboutInfo.buildWebsite())
    private let path = WelcomeInfo.installPath()

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            HStack(spacing: Tokens.Space.s3) {
                Image(nsImage: NSApplication.shared.applicationIconImage)
                    .resizable()
                    .frame(width: 48, height: 48)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text("Welcome to Jellyfesh")
                        .font(.title2.weight(.bold))
                        .accessibilityAddTraits(.isHeader)
                    Text("An elegant, lightweight music player.")
                        .foregroundStyle(palette[Tokens.Ink.ink70])
                }
            }
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    heading("Where Jellyfesh Is Installed")
                    Text("Jellyfesh is installed here:")
                    Text(verbatim: path)
                        .font(.system(.callout, design: .monospaced))
                        .foregroundStyle(palette[Tokens.Ink.ink70])
                        .textSelection(.enabled)
                        .fixedSize(horizontal: false, vertical: true)
                    Text("Your library and settings are kept apart from the app, so they stay when you remove or move it.")

                    heading("What’s Free")
                    Text("Everything but Jellyfesh Pro: your library and sources, lyrics, Radio, downloads, the equalizer and every setting.")

                    Text(verbatim: "Jellyfesh Pro")
                        .font(.headline)
                        .padding(.top, Tokens.Space.s2)
                        .accessibilityAddTraits(.isHeader)
                    Text("AI Lyrics makes synced lyrics for any song. AI Sorting groups a playlist by language, singer, style and mood. Customize makes Jellyfesh yours: corners, glass, type, lyrics and layout.")
                    ForEach(Array(WelcomeInfo.proLines(pro.state).enumerated()), id: \.offset) { _, line in
                        proLine(line)
                    }

                    heading("Privacy")
                    Text("No account needed, no analytics, no tracking: your library, settings and sign-ins stay on this device.")
                    codeCheck(WelcomeInfo.codeCheck(pro.state))
                }
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            HStack(spacing: Tokens.Space.s2) {
                if let links {
                    PillLink("Licence Agreement", destination: links.licenceAgreement)
                    PillLink("Privacy Policy", destination: links.privacyPolicy)
                    PillLink("Terms of Sale", destination: links.termsOfSale)
                }
                Spacer(minLength: 0)
                Button("Continue") {
                    welcome.close(settings: settings)
                }
                .buttonStyle(.pillProminent)
                .keyboardShortcut(.defaultAction)
            }
        }
        .padding(Tokens.Space.s6)
        .frame(width: 520, height: 600)
    }

    private func heading(_ key: LocalizedStringKey) -> some View {
        Text(key)
            .font(.headline)
            .padding(.top, Tokens.Space.s2)
            .accessibilityAddTraits(.isHeader)
    }

    @ViewBuilder
    private func codeCheck(_ check: WelcomeInfo.CodeCheck) -> some View {
        switch check {
        case .list: Text("A Pro code is checked against a public list on GitHub. The check sends no code and nothing that identifies you; without a code, nothing is downloaded. If the code signs devices in, Jellyfesh asks you first.")
        case .server: Text("If you sign in to Jellyfesh Pro or enter a code, the Jellyfesh Pro server keeps this device’s details and your IP address to enforce the device limit. Without either, nothing is sent to it.")
        }
    }

    @ViewBuilder
    private func proLine(_ line: WelcomeInfo.ProLine) -> some View {
        switch line {
        case .preview: Text("Pro features are free in this preview build.")
        case .account: Text("Unlock it with an account or a code: Settings › Extensions › Jellyfesh Pro.")
        case .code: Text("Unlock it with a code: Settings › Extensions › Jellyfesh Pro › Enter Code…")
        case .store: Text("Buy it in Settings › Extensions › Jellyfesh Pro.")
        case .storeCopies: Text("App Store and Google Play copies of Jellyfesh sell Pro in their store and take no code.")
        }
    }
}
