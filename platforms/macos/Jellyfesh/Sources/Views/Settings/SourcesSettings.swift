// Sources, in the order of docs/ui.md, as cards like the other sections (SettingsCards): the services
// to add, each connected from a sheet with its server's address and a sign-in method; every installed
// plugin, a row that opens to its enabling, account and sign-in flows, settings from its JSON Schema
// and uninstalling, with installing a `.jfpkg` file in the heading; Allow Unofficial Plugins with
// its one warning (ADR-0033); and the proxy everything goes through (docs/proxy.md). Builds that may not
// install plugins (the App Store's) show neither Install from File… nor the switch. Plugin Guide… in the
// heading explains all of it with the same rows (PluginGuideSheet.swift).

import SwiftUI

struct SourcesSettings: View {
    @Environment(SourcesStore.self) private var sources
    @Environment(SettingsStore.self) private var settings
    /// The service whose Connect sheet is open.
    @State private var connecting: SourcePreset?

    var body: some View {
        SettingsCardsColumn {
            if sources.unavailable {
                SourcesUnavailableNotice()
            }

            if !sources.presets.isEmpty {
                SettingsCard(title: "Add a Source") {
                    SettingsRows(sources.presets) { preset in
                        PresetRow(preset: preset, plugin: sources.plugin(preset.plugin), inCard: true) {
                            connecting = preset
                        }
                    }
                }
            }

            SettingsCard(title: "Installed", note: nil) {
                PluginButtons()
            } content: {
                if sources.plugins.isEmpty {
                    NoSourcesRow()
                }
                SettingsRows(sources.plugins) { plugin in
                    PluginSettingsRow(plugin: plugin, allowCommunity: settings.current.allowCommunityPlugins)
                }
            }

            if sources.canInstallPlugins {
                SettingsCard(title: "Unofficial Plugins") {
                    UnofficialPluginsSwitch()
                }
            }

            ProxyCard()
        }
        .connectSourceFlow($connecting, in: .settings)
    }
}

/// How Jellyfesh reaches the internet (docs/proxy.md): through the Mac's proxies, none, or one of the person's
/// own, whose address, name and password are sent as the person leaves their field. The password goes to the
/// keychain on its own and never comes back.
private struct ProxyCard: View {
    @Environment(SettingsStore.self) private var settings
    @Environment(\.palette) private var palette
    @State private var form = ProxyForm(ProxyOptions())
    @FocusState private var typingIn: ProxyForm.Field?

    var body: some View {
        // What the core keeps, and not the change under way: it may read an address another way than typed.
        let kept = settings.settings.proxy
        let mode = settings.current.proxy.mode
        SettingsCard(title: "Proxy") {
            SettingsRow(title: nil, help: Text("How Jellyfesh reaches the internet. Servers on your local network are always reached directly.")) {
                SegmentedControl<ProxyModeOption>(
                    selection: Binding(get: { mode }, set: { choose($0) }),
                    options: [
                        .init(value: .system, title: "System"),
                        .init(value: .none, title: "None"),
                        .init(value: .custom, title: "Custom"),
                    ],
                    label: "Proxy"
                )
            }
            if mode == .custom {
                SettingsDivider()
                SettingsRow(title: Text("Address"), help: refusesAddress ? refusal : nil) {
                    TextField("Address", text: $form.address, prompt: Text(verbatim: "http://127.0.0.1:7890"))
                        .modifier(ProxyField(field: .address, typingIn: $typingIn, send: send))
                }
                SettingsDivider()
                SettingsRow("User Name") {
                    TextField("User Name", text: $form.name, prompt: Text("Optional"))
                        .modifier(ProxyField(field: .name, typingIn: $typingIn, send: send))
                }
                SettingsDivider()
                SettingsRow("Password") {
                    SecureField("Password", text: Binding(get: { form.password }, set: { form.type(password: $0) }),
                                prompt: Text("Optional"))
                        .modifier(ProxyField(field: .password, typingIn: $typingIn, send: send))
                }
            }
        }
        .onAppear { form = ProxyForm(kept) }
        .onChange(of: kept) { _, kept in form.take(kept, typingIn: typingIn) }
        .onChange(of: typingIn) { _, _ in send() }
        .onDisappear(perform: send)
    }

    /// As it is: SwiftUI would make links of the addresses in it.
    private var refusal: Text {
        Text(verbatim: String(localized: "Not a proxy address. Enter one like http://127.0.0.1:7890 or socks5://127.0.0.1:1080."))
            .foregroundStyle(palette[Tokens.Semantic.danger])
    }

    private func choose(_ mode: ProxyModeOption) {
        settings.update { $0.proxy.mode = mode }
        guard mode == .custom, form.address.isBlank else { return }
        // Once the field is there.
        Task { typingIn = .address }
    }

    /// An address that is none, once the person has left the field; while it is put right, until it is one.
    private var refusesAddress: Bool {
        let sent = settings.current.proxy.address
        return settings.refusesProxy(form.address) && (typingIn != .address || settings.refusesProxy(sent))
    }

    private func send() {
        settings.setProxy(address: form.address, name: form.name, password: form.passwordToSend())
    }
}

/// One of the Proxy card's fields: what is in it is sent on Return, as on leaving it.
private struct ProxyField: ViewModifier {
    var field: ProxyForm.Field
    var typingIn: FocusState<ProxyForm.Field?>.Binding
    var send: () -> Void

    func body(content: Content) -> some View {
        content
            .textFieldStyle(.roundedBorder)
            .labelsHidden()
            .autocorrectionDisabled()
            .frame(width: 260)
            .focused(typingIn, equals: field)
            .onSubmit(send)
    }
}

/// What the headings of the installed plugins have, in Settings › Sources and Settings › Extensions: Plugin
/// Guide…, and Install from File… where the build may install plugins.
struct PluginButtons: View {
    @Environment(SourcesStore.self) private var sources
    @Environment(PluginGuideStore.self) private var guide

    var body: some View {
        HStack(spacing: Tokens.Space.s2) {
            Button("Plugin Guide…") {
                guide.show()
            }
            if sources.canInstallPlugins {
                Button("Install from File…") {
                    FilePanels.choosePlugin { url in sources.install(path: url.path) }
                }
            }
        }
        .buttonStyle(.pillSmall)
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

/// A service in Add a Source (Settings, the plugin guide and the Sources page): its plugin's icon, its
/// name, and what it is or its account.
struct PresetRow: View {
    var preset: SourcePreset
    var plugin: SourcePlugin?
    var iconSize: CGFloat = 28
    /// A row of a card (SettingsCards), not of the Sources page's list.
    var inCard = false
    var action: () -> Void

    var body: some View {
        Button(action: action) {
            if inCard {
                HStack(spacing: Tokens.Space.s3) {
                    SettingsItemLabel(plugin: plugin, name: preset.name, detail: SourceText.detail(preset))
                    Spacer(minLength: 0)
                    SettingsChevron()
                }
                .padding(.vertical, Tokens.Space.s2)
                .frame(minHeight: 60)
                .contentShape(Rectangle())
            } else {
                listed
            }
        }
        .buttonStyle(.plain)
    }

    private var listed: some View {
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
                .padding(.bottom, Tokens.Space.s2)
            // An unofficial plugin's switch works while Allow Unofficial Plugins is on, and asks
            // nothing (ADR-0033).
            SettingsDivider()
            SettingsToggleRow("Enabled", isOn: Binding(get: { plugin.enabled }, set: { on in
                sources.setEnabled(plugin.id, on)
            }))
            .disabled(plugin.badge == .community && !allowCommunity)

            SettingsDivider()
            SettingsRow("Account") {
                account
            }

            PluginSettingsForm(plugin: plugin)

            SettingsDivider()
            PluginVersionRow(plugin: plugin) {
                Button("Uninstall…", role: .destructive) {
                    confirmUninstall = true
                }
            }
        } label: {
            HStack(spacing: Tokens.Space.s3) {
                SettingsItemLabel(plugin: plugin, name: plugin.name,
                                  detail: CountText.joined([SourceText.badge(plugin), SourceText.account(plugin)]))
                Spacer(minLength: 0)
                BadgeLabel(badge: plugin.badge)
            }
        }
        .disclosureGroupStyle(.settings)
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
            HStack(spacing: Tokens.Space.s2) {
                PluginStateText(text: Text("Signed in as \(name)"))
                SourceAccountsMenu(plugin: plugin, window: .settings)
            }
        } else if plugin.signInMethods.isEmpty {
            PluginStateText(text: Text("No sign-in needed"))
        } else {
            HStack(spacing: Tokens.Space.s2) {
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

/// Words at the end of a plugin's row: what is signed in, or that a model is there.
struct PluginStateText: View {
    var text: Text
    @Environment(\.palette) private var palette

    var body: some View {
        text
            .lookFont(size: 13)
            .monospacedDigit()
            .foregroundStyle(palette[Tokens.Ink.ink70])
    }
}

/// The last row of an opened plugin: its version and who made it, with what can be done to all of it.
struct PluginVersionRow<Action: View>: View {
    var plugin: SourcePlugin
    @ViewBuilder var action: Action

    var body: some View {
        HStack(spacing: Tokens.Space.s3) {
            SettingsNote(text: Text(CountText.joined([String(localized: "Version \(plugin.version)"), plugin.author])))
            action
                .buttonStyle(.pillSmall)
        }
        .padding(.vertical, Tokens.Space.s1)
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
