// The plugin guide (ADR-0048; docs/ui.md, "Plugin Guide"), Managing Plugins: five short pages, each saying one
// thing in a sentence or two with the thing itself under it. The controls are the ones of Settings › Sources
// and Settings › Extensions and do the same; a sign-in or a warning opened here lies over the guide and comes
// back to it. ← and → turn the pages, Return goes on, and Esc closes it.

import SwiftUI

extension View {
    /// The plugin guide, for the main window.
    func pluginGuideSheet() -> some View {
        modifier(PluginGuidePresenter())
    }
}

private struct PluginGuidePresenter: ViewModifier {
    @Environment(PluginGuideStore.self) private var guide
    @Environment(WelcomeStore.self) private var welcome
    @Environment(SettingsStore.self) private var settings

    func body(content: Content) -> some View {
        content
            .sheet(isPresented: Binding(get: { guide.shown },
                                        set: { if !$0 { guide.close(settings: settings) } })) {
                PluginGuideSheet()
                    .sheetGround()
            }
            // The welcome guide comes first.
            .opensByItself(when: { guide.waits && !welcome.shown }) { guide.show() }
    }
}

struct PluginGuideSheet: View {
    @Environment(PluginGuideStore.self) private var guide
    @Environment(SourcesStore.self) private var sources
    @Environment(SettingsStore.self) private var settings
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    /// The service whose Connect sheet is open.
    @State private var connecting: SourcePreset?
    /// The plugins there were when it opened.
    @State private var before: Set<String>?

    static let size = CGSize(width: 560, height: 600)

    var body: some View {
        let pages = PluginGuidePage.pages(installs: sources.canInstallPlugins)
        let index = min(guide.page, pages.count - 1)
        VStack(spacing: 0) {
            Text("Managing Plugins")
                .lookFont(size: 13, weight: .semibold)
                .foregroundStyle(palette[Tokens.Ink.ink70])
                .padding(.top, Tokens.Space.s5)
                // The last page of a build that installs nothing has it for its title.
                .opacity(pages[index] == .install && !sources.canInstallPlugins ? 0 : 1)
            Sections(shown: pages[index], order: pages) { page in
                PluginGuidePageView(page: page, before: before, connecting: $connecting)
                    .frame(maxHeight: .infinity, alignment: .top)
            }
            foot(index: index, count: pages.count)
        }
        .frame(width: Self.size.width, height: Self.size.height)
        .background { unseenKeys(last: index == pages.count - 1, count: pages.count) }
        // The window's messages are under this sheet: what went wrong is said here too.
        .overlay(alignment: .top) { ToastOverlay(onSheet: true) }
        .connectSourceFlow($connecting, in: .pluginGuide)
        .onAppear { before = Set((sources.plugins + sources.extensions).map(\.id)) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Managing Plugins"))
    }

    /// Skip (the last page has none), a dot for each page, and Back and Continue, which is Done on the last.
    private func foot(index: Int, count: Int) -> some View {
        let last = index == count - 1
        return ZStack {
            HStack(spacing: Tokens.Space.s2) {
                ForEach(0..<count, id: \.self) { dot in
                    Circle()
                        .fill(dot == index ? .clear : palette[Tokens.Ink.ink30])
                        .frame(width: 7, height: 7)
                        .markPlace(dot)
                }
            }
            .glidingMark(at: index, on: effects.moves.mark) {
                Circle().fill(palette[Tokens.Accent.accent])
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text("Page \(index + 1) of \(count)"))
            HStack(spacing: Tokens.Space.s2) {
                if !last {
                    Button("Skip") { close() }
                        .buttonStyle(.pill)
                        .keyboardShortcut(.cancelAction)
                }
                Spacer(minLength: 0)
                if index > 0 {
                    Button("Back") { guide.turn(by: -1, of: count) }
                        .buttonStyle(.pill)
                        .keyboardShortcut(.leftArrow, modifiers: [])
                }
                Button(last ? LocalizedStringKey("Done") : LocalizedStringKey("Continue")) {
                    if last { close() } else { guide.turn(by: 1, of: count) }
                }
                .buttonStyle(.pillProminent)
                .keyboardShortcut(.defaultAction)
            }
        }
        .padding(.horizontal, Tokens.Space.s6)
        .padding(.top, Tokens.Space.s4)
        .padding(.bottom, Tokens.Space.s5)
    }

    /// A button has one key: → for Continue, whose own is Return, and Esc on the last page, which has no
    /// Skip, are on buttons that nobody sees.
    private func unseenKeys(last: Bool, count: Int) -> some View {
        Group {
            if last {
                Button("Done") { close() }
                    .keyboardShortcut(.cancelAction)
            } else {
                Button("Continue") { guide.turn(by: 1, of: count) }
                    .keyboardShortcut(.rightArrow, modifiers: [])
            }
        }
        .focusable(false)
        .opacity(0)
        .accessibilityHidden(true)
    }

    private func close() {
        guide.close(settings: settings)
    }
}

/// A page: its icon in a tinted circle, its title and its text, then what it is about.
private struct PluginGuidePageView: View {
    var page: PluginGuidePage
    var before: Set<String>?
    @Binding var connecting: SourcePreset?

    @Environment(SourcesStore.self) private var sources
    @Environment(\.palette) private var palette
    /// VoiceOver goes to the title of a page that opens.
    @AccessibilityFocusState private var onTitle: Bool

    var body: some View {
        VStack(spacing: Tokens.Space.s2) {
            VStack(spacing: Tokens.Space.s2) {
                Image(systemName: symbol)
                    .font(.system(size: 24, weight: .regular))
                    .foregroundStyle(palette[Tokens.Accent.accentText])
                    .frame(width: 56, height: 56)
                    .background(Circle().fill(palette[Tokens.Accent.accentSoft]))
                    .accessibilityHidden(true)
                    .padding(.top, Tokens.Space.s3)
                Text(title)
                    .lookFont(size: 22, weight: .bold)
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                    .accessibilityAddTraits(.isHeader)
                    .accessibilityFocused($onTitle)
                Text(text)
                    .lookFont(size: 14)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                    .fixedSize(horizontal: false, vertical: true)
            }
            .multilineTextAlignment(.center)
            .padding(.horizontal, Tokens.Space.s6)
            if page != .install || sources.canInstallPlugins {
                ScrollView {
                    // In line with the buttons under them.
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        controls
                    }
                    .padding(.horizontal, Tokens.Space.s6)
                    .padding(.top, Tokens.Space.s3)
                    .padding(.bottom, Self.fade)
                }
                .clearScrollTrack()
                .mask(alignment: .bottom) {
                    // More rows go under the buttons softly instead of being cut.
                    VStack(spacing: 0) {
                        Rectangle()
                        LinearGradient(colors: [.black, .clear], startPoint: .top, endPoint: .bottom)
                            .frame(height: Self.fade)
                    }
                }
            }
        }
        .task { onTitle = true }
    }

    private static let fade: CGFloat = 20

    private var symbol: String {
        switch page {
        case .whatPluginsAre: return "puzzlepiece.extension"
        case .addSource: return "antenna.radiowaves.left.and.right"
        case .unofficial: return "exclamationmark.shield"
        case .manage: return "switch.2"
        case .install: return sources.canInstallPlugins ? "doc.badge.plus" : "gearshape"
        }
    }

    /// A build that installs nothing (the App Store's) says on the last page only where all of it is.
    private var title: LocalizedStringKey {
        switch page {
        case .whatPluginsAre: return "What Plugins Are"
        case .addSource: return "Add a Source"
        case .unofficial: return "Unofficial Plugins"
        case .manage: return "Turn On, Update and Uninstall"
        case .install: return sources.canInstallPlugins ? "Install from a File" : "Managing Plugins"
        }
    }

    private var text: LocalizedStringKey {
        switch page {
        case .whatPluginsAre:
            return "Jellyfesh plays the music in your folders. Plugins add the rest."
        case .addSource:
            return "Choose a service, then sign in. You can add more later in Sources."
        case .unofficial:
            return "Some services have no official way in. Unofficial plugins connect without their permission, so they are off until you allow them."
        case .manage:
            return "Turn a plugin off and its sign-in and settings stay. The plugins that come with Jellyfesh update with it."
        case .install:
            return sources.canInstallPlugins
                ? "A plugin is one .jfpkg file. Install only plugins whose maker you trust: Jellyfesh doesn’t check unofficial ones."
                : Self.whereItIs
        }
    }

    private static let whereItIs: LocalizedStringKey = "You find all of this in Settings › Sources and Settings › Extensions."

    @ViewBuilder private var controls: some View {
        switch page {
        case .whatPluginsAre:
            SettingsCard {
                line("antenna.radiowaves.left.and.right", "**Sources** play music from your own server or a service.")
                SettingsDivider()
                line("puzzlepiece.extension", "**Extensions** add features, such as AI Lyrics and Customize.")
            }
            SettingsNote(text: Text("A plugin can reach only the addresses it lists, and never your files."))
        case .addSource:
            if sources.unavailable {
                SourcesUnavailableNotice()
            }
            SettingsCard {
                SettingsRows(sources.presets) { preset in
                    PresetRow(preset: preset, plugin: sources.plugin(preset.plugin), inCard: true) {
                        connecting = preset
                    }
                }
                if sources.presets.isEmpty {
                    NoSourcesRow()
                }
            }
        case .unofficial:
            SettingsCard {
                UnofficialPluginsSwitch()
            }
        case .manage:
            let plugins = sources.plugins + sources.extensions
            SettingsCard {
                SettingsRows(plugins) { plugin in
                    PluginGuideRow(plugin: plugin)
                }
                if plugins.isEmpty {
                    NoSourcesRow()
                }
            }
            SettingsNote(text: Text("To remove one, choose Uninstall… under it in Settings."))
        case .install:
            SettingsCard {
                SettingsRow(title: Text(verbatim: ".jfpkg")) {
                    Button("Install from File…") {
                        FilePanels.choosePlugin { url in sources.install(path: url.path) }
                    }
                    .buttonStyle(.pillSmall)
                }
                // What came while the guide was open is there at once.
                ForEach(PluginGuideStore.installed(since: before, in: sources.plugins + sources.extensions)) { plugin in
                    SettingsDivider()
                    PluginGuideRow(plugin: plugin)
                }
            }
            SettingsNote(text: Text(Self.whereItIs))
        }
    }

    private func line(_ symbol: String, _ text: LocalizedStringKey) -> some View {
        HStack(spacing: Tokens.Space.s3) {
            Image(systemName: symbol)
                .font(.system(size: 16))
                .foregroundStyle(palette[Tokens.Accent.accentText])
                .frame(width: SettingsItemLabel.iconSide, height: SettingsItemLabel.iconSide)
                .accessibilityHidden(true)
            Text(text)
                .lookFont(size: 14)
                .foregroundStyle(palette[Tokens.Ink.ink90])
                .fixedSize(horizontal: false, vertical: true)
        }
        .frame(minHeight: 56)
    }
}

/// An installed plugin with its badge and its switch.
private struct PluginGuideRow: View {
    var plugin: SourcePlugin

    @Environment(SourcesStore.self) private var sources
    @Environment(SettingsStore.self) private var settings

    var body: some View {
        HStack(spacing: Tokens.Space.s3) {
            SettingsItemLabel(plugin: plugin, name: plugin.name, detail: SourceText.badge(plugin))
            Spacer(minLength: 0)
            Toggle(isOn: Binding(get: { plugin.enabled }, set: { sources.setEnabled(plugin.id, $0) })) {
                Text("Enabled")
            }
            .toggleStyle(.switch)
            .labelsHidden()
            // As in Settings › Sources, an unofficial one follows Allow Unofficial Plugins.
            .disabled(plugin.badge == .community && !settings.current.allowCommunityPlugins)
        }
        .padding(.vertical, Tokens.Space.s2)
        .accessibilityElement(children: .combine)
    }
}

/// "No Sources Installed", in Settings › Sources and the plugin guide.
struct NoSourcesRow: View {
    var body: some View {
        SettingsRow("No Sources Installed", help: "Install a source plugin from a .jfpkg file.") {
            EmptyView()
        }
    }
}

/// Allow Unofficial Plugins, in Settings › Sources and the plugin guide: on shows its one warning first while
/// the core says it is due; off turns every unofficial plugin off, keeping their accounts and settings
/// (ADR-0033).
struct UnofficialPluginsSwitch: View {
    @Environment(SourcesStore.self) private var sources
    @Environment(SettingsStore.self) private var settings
    @State private var warning = false

    var body: some View {
        SettingsToggleRow(
            "Allow Unofficial Plugins",
            help: "Official sources are signed by Jellyfesh. Unofficial plugins use services without their permission and are off unless you allow them.",
            isOn: Binding(get: { settings.current.allowCommunityPlugins }, set: { allow in
                if !allow {
                    settings.setAllowCommunityPlugins(false)
                } else if sources.turnOnUnofficialPlugins() == .warn {
                    warning = true
                }
            }))
        .unofficialPluginsWarning(isPresented: $warning) {
            sources.allowUnofficialPlugins()
        }
    }
}
