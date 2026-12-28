// Sources, in the order of docs/ui.md: the services to add, each connected from a sheet with its
// server's address and a sign-in method; every installed plugin with its badge, enabling, account
// and sign-in flows, settings from its JSON Schema and uninstalling, with installing a `.jfpkg`
// file in the heading; and Allow Unofficial Plugins with its one warning (ADR-0033). Builds that
// may not install plugins (the App Store's) show neither Install from File… nor the switch.

import SwiftUI

struct SourcesSettings: View {
    @Environment(SourcesStore.self) private var sources
    @Environment(SettingsStore.self) private var settings
    /// Allow Unofficial Plugins' one warning is showing.
    @State private var warning = false
    /// The service whose Connect sheet is open.
    @State private var connecting: SourcePreset?

    var body: some View {
        Form {
            if sources.unavailable {
                Section {
                    SourcesUnavailableNotice()
                }
            }

            if !sources.presets.isEmpty {
                Section {
                    ForEach(sources.presets) { preset in
                        PresetRow(preset: preset, plugin: sources.plugin(preset.plugin)) {
                            connecting = preset
                        }
                    }
                } header: {
                    Text("Add a Source")
                }
            }

            Section {
                if sources.plugins.isEmpty {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("No Sources Installed")
                        Text("Install a source plugin from a .jfpkg file.")
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                }
                ForEach(sources.plugins) { plugin in
                    PluginSettingsRow(plugin: plugin, allowCommunity: settings.current.allowCommunityPlugins)
                }
            } header: {
                HStack {
                    Text("Installed")
                    Spacer()
                    if sources.canInstallPlugins {
                        Button("Install from File…") {
                            FilePanels.choosePlugin { url in sources.install(path: url.path) }
                        }
                        .buttonStyle(.pillSmall)
                    }
                }
            }

            if sources.canInstallPlugins {
                communityPlugins
            }
        }
        .formStyle(.grouped)
        .unofficialPluginsWarning(isPresented: $warning) {
            sources.allowUnofficialPlugins()
        }
        .connectSourceFlow($connecting, in: .settings)
    }

    /// Allow Unofficial Plugins: on shows its one warning first while the core says it is due;
    /// off turns every unofficial plugin off, keeping their accounts and settings (ADR-0033).
    private var communityPlugins: some View {
        Section {
            Toggle(isOn: Binding(
                get: { settings.current.allowCommunityPlugins },
                set: { allow in
                    if !allow {
                        settings.setAllowCommunityPlugins(false)
                    } else if sources.turnOnUnofficialPlugins() == .warn {
                        warning = true
                    }
                }
            )) {
                Text("Allow Unofficial Plugins")
                Text("Official sources are signed by Jellyfesh. Unofficial plugins use services without their permission and are off unless you allow them.")
            }
        } header: {
            Text("Unofficial Plugins")
        }
    }
}

extension View {
    /// Add a Source's steps, for a view that lists the services: the Connect sheet of the service
    /// in `connecting`, then the sheet of the sign-in flow it starts. Every flow started in
    /// `window` (an installed source's sign-in buttons too) shows its sheet here.
    func connectSourceFlow(_ connecting: Binding<SourcePreset?>, in window: SignInWindow) -> some View {
        modifier(ConnectSourceFlow(connecting: connecting, window: window))
    }
}

private struct ConnectSourceFlow: ViewModifier {
    @Binding var connecting: SourcePreset?
    var window: SignInWindow

    @Environment(SourcesStore.self) private var sources
    /// What was chosen in the Connect sheet, acted on once it has gone (`connectChosen`).
    @State private var chosen: ConnectChoice?

    func body(content: Content) -> some View {
        content
            .sheet(item: $connecting, onDismiss: { connectChosen() }) { preset in
                ConnectSourceSheet(preset: preset) { address, method in
                    chosen = ConnectChoice(preset: preset, address: address, method: method)
                }
                .sheetGround()
            }
            .sheet(item: Binding(get: { sources.signInFlow(in: window) }, set: { flow in
                if flow == nil { sources.endSignIn() }
            })) { _ in
                SignInSheet()
                    .sheetGround()
            }
    }

    /// Starts the sign-in chosen in the Connect sheet. Only once that sheet has gone: a window
    /// shows one sheet at a time, and the sign-in sheet opens as soon as the flow starts.
    private func connectChosen() {
        guard let choice = chosen else { return }
        chosen = nil
        sources.connect(choice.preset, address: choice.address, method: choice.method, in: window)
    }
}

/// A sign-in method chosen in the Connect sheet, with the address typed there.
private struct ConnectChoice {
    var preset: SourcePreset
    var address: String
    var method: SignInMethod
}

/// A service in Add a Source (Settings and the Sources page): its plugin's icon, its name, and what
/// it is or its account.
struct PresetRow: View {
    var preset: SourcePreset
    var plugin: SourcePlugin?
    var iconSize: CGFloat = 28
    var action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: Tokens.Space.s3) {
                PluginIcon(plugin: plugin, size: iconSize)
                VStack(alignment: .leading, spacing: 1) {
                    Text(preset.name)
                    if let detail = SourceText.detail(preset) {
                        Text(detail)
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                }
                Spacer()
                Image(systemName: "chevron.right")
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(.tertiary)
                    .accessibilityHidden(true)
            }
            // The whole row answers a click, the space between included.
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

/// Connecting to a service: its server's address when it needs one, then a button per sign-in
/// method. `choose` gets the address and the method as the sheet closes; the sign-in sheet takes
/// over from there.
private struct ConnectSourceSheet: View {
    var preset: SourcePreset
    var choose: (String, SignInMethod) -> Void

    @Environment(SourcesStore.self) private var sources
    @Environment(\.dismiss) private var dismiss
    @State private var address: String

    init(preset: SourcePreset, choose: @escaping (String, SignInMethod) -> Void) {
        self.preset = preset
        self.choose = choose
        _address = State(initialValue: preset.address ?? "")
    }

    var body: some View {
        VStack(spacing: Tokens.Space.s5) {
            Text("Connect to \(preset.name)")
                .font(.system(size: 20, weight: .bold))
                .accessibilityAddTraits(.isHeader)
            if preset.needsAddress {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    // Outside a form a field shows only its prompt, so the label goes above it; the
                    // field keeps its own for VoiceOver.
                    Text("Server Address")
                        .accessibilityHidden(true)
                    TextField("Server Address", text: $address, prompt: preset.addressExample.map { Text($0) })
                        .textFieldStyle(.roundedBorder)
                        .labelsHidden()
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            HStack(spacing: Tokens.Space.s2) {
                Spacer()
                Button("Cancel") {
                    dismiss()
                }
                .buttonStyle(.pill)
                .keyboardShortcut(.cancelAction)
                ForEach(preset.signInMethods, id: \.self) { method in
                    methodButton(method)
                }
            }
        }
        .padding(Tokens.Space.s6)
        .frame(width: 480)
    }

    /// One sign-in method, once the address is there. Signing in with a password is the default.
    @ViewBuilder private func methodButton(_ method: SignInMethod) -> some View {
        let button = Button(PluginSettingsRow.title(of: method)) {
            choose(address, method)
            dismiss()
        }
        .disabled(!sources.canConnect(preset, address: address))
        if method == .passwordExchange {
            button
                .buttonStyle(.pillProminent)
                .keyboardShortcut(.defaultAction)
        } else {
            button.buttonStyle(.pill)
        }
    }
}

/// One installed plugin, expandable to its settings.
private struct PluginSettingsRow: View {
    var plugin: SourcePlugin
    var allowCommunity: Bool

    @Environment(SourcesStore.self) private var sources
    @State private var expanded = false
    @State private var confirmUninstall = false

    var body: some View {
        DisclosureGroup(isExpanded: $expanded) {
            // A community plugin with a newer version in this release (ADR-0029).
            PluginUpdateNotice(plugin: plugin)
            // An unofficial plugin's switch works while Allow Unofficial Plugins is on, and asks
            // nothing (ADR-0033).
            Toggle("Enabled", isOn: Binding(get: { plugin.enabled }, set: { on in
                sources.setEnabled(plugin.id, on)
            }))
            .disabled(plugin.badge == .community && !allowCommunity)

            LabeledContent("Account") {
                account
            }

            PluginSettingsForm(plugin: plugin)

            HStack {
                Text(CountText.joined([String(localized: "Version \(plugin.version)"), plugin.author]))
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                Spacer()
                Button("Uninstall…", role: .destructive) {
                    confirmUninstall = true
                }
                .buttonStyle(.pillSmall)
            }
        } label: {
            HStack(spacing: Tokens.Space.s3) {
                PluginIcon(plugin: plugin, size: 28)
                VStack(alignment: .leading, spacing: 1) {
                    Text(plugin.name)
                    Text(CountText.joined([SourceText.badge(plugin), SourceText.account(plugin)]))
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                BadgeLabel(badge: plugin.badge)
            }
        }
        .confirmationDialog(Text("Uninstall \(plugin.name)?"), isPresented: $confirmUninstall,
                            titleVisibility: .visible) {
            Button("Uninstall", role: .destructive) {
                sources.uninstall(plugin.id)
            }
        } message: {
            Text("Its settings and sign-in are removed.")
        }
    }

    @ViewBuilder private var account: some View {
        if let name = plugin.account {
            // Its accounts, with the same actions as on its page (ADR-0029 §1).
            HStack {
                Text("Signed in as \(name)")
                    .foregroundStyle(.secondary)
                SourceAccountsMenu(plugin: plugin, window: .settings)
            }
        } else if plugin.signInMethods.isEmpty {
            Text("No sign-in needed")
                .foregroundStyle(.secondary)
        } else {
            HStack {
                ForEach(plugin.signInMethods, id: \.self) { method in
                    Button(Self.title(of: method)) {
                        sources.beginSignIn(plugin, method: method)
                    }
                    .buttonStyle(.pillSmall)
                    .disabled(!plugin.enabled)
                }
            }
        }
    }

    /// A sign-in method's button, here and in the Connect sheet.
    static func title(of method: SignInMethod) -> LocalizedStringKey {
        method.buttonTitle
    }
}

/// Official or Community, as a small capsule.
private struct BadgeLabel: View {
    var badge: PluginBadgeKind
    @Environment(\.palette) private var palette

    var body: some View {
        Text(badge == .official ? LocalizedStringKey("Official") : LocalizedStringKey("Community"))
            .font(.system(size: 11, weight: .semibold))
            .foregroundStyle(badge == .official ? palette[Tokens.Accent.accentText] : palette[Tokens.Semantic.warning])
            .padding(.horizontal, 8)
            .padding(.vertical, 2)
            .background(Capsule().fill(badge == .official ? palette[Tokens.Accent.accentSoft] : palette[Tokens.Ink.ink06]))
    }
}
