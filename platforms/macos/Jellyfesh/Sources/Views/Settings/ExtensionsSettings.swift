// Settings › Extensions (docs/ui.md "Settings"; ADR-0019, ADR-0020, ADR-0021, ADR-0032): Jellyfesh Pro
// (where it comes from or what the code's checks said, Sign In This Device… while it is offered
// (ADR-0054), Buy and Restore Purchases in the App Store build, Enter Code… where codes work, Check
// Again and Remove Code… for a code, and the legal pages),
// then every extension (AI Lyrics, Customize and others: plugins that only make lyrics or set the
// look), a row that opens to its switch, its account, its settings in the app's language under their
// headings, and its version, all in the cards of the other sections (SettingsCards). AI Lyrics adds its On-Device Models (Download, Cancel, Delete… asked first) and the
// origins it may send audio to (Stop Allowing). Customize and other appearance plugins add Reset to
// Defaults. A Pro extension says so while Pro is inactive. Install from File… is in the heading
// where the build may install plugins. An appearance plugin's settings are tried on the whole app
// before they are kept (ADR-0046); closing its row or leaving the section undoes them.

import SwiftUI

struct ExtensionsSettings: View {
    @Environment(AppModel.self) private var model
    @Environment(SourcesStore.self) private var sources
    @Environment(TrialStore.self) private var trial
    /// The extensions shown open.
    @State private var expanded: Set<String> = []

    var body: some View {
        SettingsCardsColumn {
            ProSection()

            SettingsCard(title: "Extensions", note: nil) {
                PluginButtons()
            } content: {
                SettingsRows(sources.extensions) { plugin in
                    ExtensionRow(plugin: plugin, expanded: Binding(
                        get: { expanded.contains(plugin.id) },
                        set: { open in
                            if open {
                                expanded.insert(plugin.id)
                            } else {
                                expanded.remove(plugin.id)
                                // Its tried settings go with the form that showed them.
                                if trial.state.plugin == plugin.id { trial.leave() }
                            }
                        }
                    ))
                }
            }
        }
        .connectSourceFlow(.constant(nil), in: .extensions)
        .onAppear(perform: reveal)
        .onDisappear { trial.leave() }
        .onChange(of: model.extensionsFocus) { _, _ in
            reveal()
        }
    }

    /// Opens the extension asked for (Settings › Appearance › Customize…).
    private func reveal() {
        guard let id = model.extensionsFocus else { return }
        expanded.insert(id)
        model.extensionsFocus = nil
    }
}

/// Jellyfesh Pro: where it comes from, and what can be done about it here.
private struct ProSection: View {
    @Environment(ProStore.self) private var pro
    @Environment(\.palette) private var palette
    @State private var confirmRemove = false
    @State private var confirmSignOut = false

    private let links = AboutInfo.links(website: AboutInfo.buildWebsite())

    var body: some View {
        // The product's name is the same in every language.
        SettingsCard(title: LocalizedStringKey(ProText.name), note: Text(ProText.status(pro.state))) {
            HStack(spacing: Tokens.Space.s2) {
                if ProText.canCheckAgain(pro.state) {
                    Button(ProText.isChecking(pro.state) ? String(localized: "Checking…")
                                                         : String(localized: "Check Again")) {
                        pro.checkAgain()
                    }
                    .disabled(ProText.isChecking(pro.state))
                }
                if ProText.hasCode(pro.state), pro.state.account == nil {
                    Button("Remove Code…") {
                        confirmRemove = true
                    }
                }
            }
            .buttonStyle(.pillSmall)
        } content: {
            // Between its state and the first line under it.
            Color.clear.frame(height: Tokens.Space.s2)
            if let account = pro.state.account {
                SettingsDivider()
                accountRows(account)
            }
            if pro.state.signIn != nil {
                SettingsDivider()
                HStack(spacing: Tokens.Space.s3) {
                    if let by = ProText.signInBy(pro.state) {
                        SettingsNote(text: Text(by))
                    }
                    Button("Sign In This Device…") {
                        pro.showSignIn(in: .main)
                    }
                    .buttonStyle(.pillSmallProminent)
                }
                .padding(.vertical, Tokens.Space.s2)
            }
            // The code's expiry, and what entering a code sends (ADR-0043).
            if let expiry = ProText.expiry(pro.state) {
                SettingsDivider()
                SettingsNote(text: Text(expiry))
            }
            if let sent = ProText.sent(pro.state) {
                SettingsDivider()
                SettingsNote(text: Text(sent))
            }
            if !pro.isActive && (pro.sellsInAppStore || ProText.canEnterCode(pro.state) || ProText.canSignIn(pro.state)) {
                SettingsDivider()
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    ways
                }
                .padding(.vertical, Tokens.Space.s3)
            }
            if let links {
                SettingsDivider()
                PillRow {
                    PillLink("Licence Agreement", destination: links.licenceAgreement)
                    PillLink("Privacy Policy", destination: links.privacyPolicy)
                    PillLink("Terms of Sale", destination: links.termsOfSale)
                }
                .padding(.vertical, Tokens.Space.s3)
            }
        }
        .confirmationDialog(Text("Sign Out of “\(pro.state.account?.name ?? "")”?"), isPresented: $confirmSignOut,
                            titleVisibility: .visible) {
            Button("Sign Out", role: .destructive) {
                pro.signOut()
            }
        } message: {
            Text("Pro features stop on this device until you sign in again. Your music stays.")
        }
        .confirmationDialog(Text("Remove the Code?"), isPresented: $confirmRemove, titleVisibility: .visible) {
            Button("Remove Code", role: .destructive) {
                pro.removeCode()
            }
        } message: {
            Text("Pro features stop until you enter a code or buy Jellyfesh Pro.")
        }
    }

    /// The account under its line: when its Pro ends, the password that was made for it, what can be done with it, and a code
    /// that is kept beside it.
    @ViewBuilder private func accountRows(_ account: ProAccountInfo) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            if let end = ProText.accountEnd(account) {
                SettingsNote(text: Text(end))
            }
            if let problem = ProText.accountProblem(account) {
                SettingsNote(text: Text(problem))
            }
            if account.temporaryPassword, account.state != .signedOut {
                HStack(spacing: Tokens.Space.s3) {
                    SettingsNote(text: Text("Your password was made for you. Choose your own."))
                    Button("Change Password…") {
                        pro.showAccount(in: .main, newPassword: true)
                    }
                }
            }
            PillRow {
                if account.state != .signedOut {
                    Button("Your Account…") {
                        pro.showAccount(in: .main)
                    }
                }
                Button("Sign Out…") {
                    confirmSignOut = true
                }
            }
            .padding(.vertical, Tokens.Space.s3)
        }
        .buttonStyle(.pillSmall)
        if let line = ProText.codeLine(pro.state) {
            SettingsDivider()
            HStack(spacing: Tokens.Space.s3) {
                SettingsNote(text: Text(line))
                Button("Remove Code…") {
                    confirmRemove = true
                }
                .buttonStyle(.pillSmall)
            }
            .padding(.vertical, Tokens.Space.s1)
        }
    }

    /// How this copy unlocks it.
    @ViewBuilder private var ways: some View {
        if pro.sellsInAppStore {
            HStack(spacing: Tokens.Space.s2) {
                Button {
                    pro.buy()
                } label: {
                    if let price = pro.price {
                        Text("Buy Jellyfesh Pro – \(price)")
                    } else {
                        ProgressView()
                            .controlSize(.small)
                    }
                }
                .buttonStyle(.pillSmallProminent)
                .disabled(pro.buying || pro.price == nil)
                Button("Restore Purchases") {
                    pro.restorePurchases()
                }
                .buttonStyle(.pillSmall)
                .disabled(pro.buying)
            }
        }
        HStack(spacing: Tokens.Space.s2) {
            if ProText.canSignIn(pro.state) {
                Button("Sign In…") {
                    pro.startSignIn(in: .main)
                }
                .buttonStyle(.pillSmallProminent)
            }
            if ProText.canEnterCode(pro.state) {
                Button("Enter Code…") {
                    pro.startCodeEntry(in: .main)
                }
                .buttonStyle(.pillSmall)
            }
        }
        if let failure = pro.storeFailure {
            Text(failure)
                .lookFont(size: 13)
                .foregroundStyle(palette[Tokens.Semantic.danger])
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// One extension: its name and summary, and when open its switch, account, settings and version.
private struct ExtensionRow: View {
    var plugin: SourcePlugin
    @Binding var expanded: Bool

    @Environment(SourcesStore.self) private var sources
    @Environment(ProStore.self) private var pro
    @Environment(AiLyricsStore.self) private var aiLyrics
    @Environment(AiSortingStore.self) private var aiSorting

    var body: some View {
        let needsPro = plugin.requiresPro && !pro.isActive
        let makesLyrics = aiLyrics.state.plugin == plugin.id
        let sorts = aiSorting.state.plugin == plugin.id
        DisclosureGroup(isExpanded: $expanded) {
            SettingsDivider()
            SettingsToggleRow("Enabled", isOn: Binding(get: { plugin.enabled },
                                                       set: { sources.setEnabled(plugin.id, $0) }))
            if needsPro {
                SettingsDivider()
                SettingsRow("Part of Jellyfesh Pro.") {
                    Button("Learn More…") {
                        pro.require()
                    }
                    .buttonStyle(.pillSmall)
                }
            }
            if !plugin.signInMethods.isEmpty {
                SettingsDivider()
                SettingsRow("Account") {
                    account
                }
            }
            PluginSettingsForm(plugin: plugin)
            if makesLyrics, !aiLyrics.state.models.isEmpty {
                SettingsHeading(title: Text("On-Device Models"))
                SettingsRows(aiLyrics.state.models) { model in
                    ModelRow(name: model.name, line: AiLyricsText.modelLine(model), progress: progress(of: model),
                             download: { aiLyrics.download(model: model.id) },
                             cancel: { aiLyrics.cancelDownload(model: model.id) },
                             delete: { aiLyrics.delete(model: model.id) })
                }
            }
            // AI Sorting (ADR-0030): its text model, as AI Lyrics shows its models, and Clear
            // Sorting Results.
            if sorts, !aiSorting.state.models.isEmpty {
                SettingsHeading(title: Text("On-Device Models"))
                SettingsRows(aiSorting.state.models) { model in
                    ModelRow(name: model.name, line: "\(model.name) · \(Self.size(of: model))", progress: progress(of: model),
                             download: { aiSorting.download(model: model.id) },
                             cancel: { aiSorting.cancelDownload(model: model.id) },
                             delete: { aiSorting.delete(model: model.id) })
                }
            }
            if makesLyrics {
                let consents = aiLyrics.state.consents.filter { $0.plugin == plugin.id }
                if !consents.isEmpty {
                    SettingsHeading(title: Text("Sending Audio"))
                    ForEach(consents, id: \.self) { consent in
                        if consent != consents.first {
                            SettingsDivider()
                        }
                        SettingsRow(title: Text(verbatim: consent.origin)) {
                            Button("Stop Allowing") {
                                aiLyrics.stopAllowing(consent)
                            }
                            .buttonStyle(.pillSmall)
                        }
                    }
                }
            }
            SettingsDivider()
            PluginVersionRow(plugin: plugin) {
                if sorts {
                    Button("Clear Sorting Results") {
                        aiSorting.clearResults()
                    }
                }
                if plugin.capabilities.contains("appearance") {
                    Button("Reset to Defaults") {
                        sources.resetSettings(plugin.id)
                    }
                }
            }
        } label: {
            HStack(spacing: Tokens.Space.s3) {
                SettingsItemLabel(plugin: plugin, name: plugin.name, detail: plugin.summary)
                Spacer(minLength: 0)
                if needsPro {
                    ProBadge()
                }
            }
        }
        .disclosureGroupStyle(.settings)
        .id(plugin.id)
    }

    private func progress(of model: SpeechModelInfo) -> ModelRow.Progress {
        switch model.progress {
        case .notDownloaded: return .notDownloaded
        case .downloading(let fraction): return .downloading(fraction)
        case .ready: return .ready
        case .failed(let message): return .failed(message)
        }
    }

    private func progress(of model: TextModelInfo) -> ModelRow.Progress {
        switch model.progress {
        case .notDownloaded: return .notDownloaded
        case .downloading(let fraction): return .downloading(fraction)
        case .ready: return .ready
        case .failed(let message): return .failed(message)
        }
    }

    private static func size(of model: TextModelInfo) -> String {
        ByteCountFormatter.string(fromByteCount: Int64(clamping: model.bytes), countStyle: .file)
    }

    /// Sign In, or what is signed in and Sign Out. A key-only sign-in (AI Lyrics' online mode)
    /// says "API Key Added".
    @ViewBuilder private var account: some View {
        if let name = plugin.account {
            HStack(spacing: Tokens.Space.s2) {
                PluginStateText(text: Text(plugin.signInMethods == [.apiKey] ? String(localized: "API Key Added")
                                                                             : String(localized: "Signed in as \(name)")))
                Button("Sign Out") {
                    sources.logout(plugin.id)
                }
                .buttonStyle(.pillSmall)
            }
        } else if let method = plugin.signInMethods.first {
            Button("Sign In") {
                sources.beginSignIn(plugin, method: method, in: .extensions)
            }
            .buttonStyle(.pillSmall)
            .disabled(!plugin.enabled)
        }
    }
}

/// An on-device model, AI Lyrics' speech models and AI Sorting's text model: "Name · Size" with Download, its
/// download with Cancel, or Ready with Delete… (asked first).
private struct ModelRow: View {
    enum Progress {
        case notDownloaded
        /// 0–1.
        case downloading(Float)
        case ready
        case failed(String)
    }

    var name: String
    /// "Name · Size".
    var line: String
    var progress: Progress
    var download: () -> Void
    var cancel: () -> Void
    var delete: () -> Void

    @State private var confirmDelete = false

    var body: some View {
        SettingsRow(title: Text(verbatim: line)) {
            HStack(spacing: Tokens.Space.s2) {
                switch progress {
                case .notDownloaded:
                    Button("Download", action: download)
                case .downloading(let fraction):
                    PluginStateText(text: Text("Downloading… \(AiLyricsText.percent(fraction))"))
                    Button("Cancel", action: cancel)
                case .ready:
                    PluginStateText(text: Text("Ready"))
                    Button("Delete…") {
                        confirmDelete = true
                    }
                case .failed(let message):
                    PluginStateText(text: Text(verbatim: message))
                        .lineLimit(2)
                    Button("Download", action: download)
                }
            }
            .buttonStyle(.pillSmall)
        }
        .confirmationDialog(Text("Delete the \(name) Model?"), isPresented: $confirmDelete, titleVisibility: .visible) {
            Button("Delete", role: .destructive, action: delete)
        } message: {
            Text("You can download it again.")
        }
    }
}

/// "Pro", on what Jellyfesh Pro opens while it is inactive.
struct ProBadge: View {
    @Environment(\.palette) private var palette

    var body: some View {
        Text(verbatim: "Pro")
            .font(.system(size: 10, weight: .bold))
            .foregroundStyle(palette[Tokens.Accent.accentText])
            .padding(.horizontal, 6)
            .padding(.vertical, 1)
            .background(Capsule().fill(palette[Tokens.Accent.accentSoft]))
            .accessibilityLabel(Text(verbatim: "Jellyfesh Pro"))
    }
}
