// The plugin guide (ADR-0048; docs/ui.md, "Plugin Guide"), Managing Plugins: five short pages, each saying one
// thing in a sentence or two with the thing itself under it. The controls are the ones of Settings › Sources
// and Settings › Extensions and do the same; a sign-in or a warning opened here lies over the guide and comes
// back to it. ← and → turn the pages, Return goes on, and Esc closes it.

import AppKit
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
    @Environment(SystemState.self) private var system

    func body(content: Content) -> some View {
        content
            .sheet(isPresented: Binding(get: { guide.shown },
                                        set: { if !$0 { guide.close(settings: settings) } })) {
                PluginGuideSheet()
                    .sheetGround()
            }
            .onChange(of: due, initial: true) { _, _ in openSoon() }
            .onReceive(NotificationCenter.default.publisher(for: NSWindow.didEndSheetNotification)) { _ in openSoon() }
    }

    /// It is to open by itself, and what comes before it has gone.
    private var due: Bool { guide.waits && !welcome.shown }

    /// Opens it a moment later, once the window has shown itself or a sheet has slid away; not over another
    /// sheet, whose end asks again.
    private func openSoon() {
        guard due else { return }
        Task {
            try? await Task.sleep(for: .milliseconds(400))
            guide.open(whenFree: due && system.mainWindow?.attachedSheet == nil)
        }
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
            PluginGuidePageView(page: pages[index], before: before, connecting: $connecting)
                .id(pages[index])
                .transition(.opacity)
                .frame(maxHeight: .infinity, alignment: .top)
            foot(index: index, count: pages.count)
        }
        .animation(Motion.fluid(effects.animates ? Tokens.Switching.paneMs : Tokens.Motion.dur0Ms), value: index)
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
                        .fill(palette[dot == index ? Tokens.Accent.accent : Tokens.Ink.ink30])
                        .frame(width: 7, height: 7)
                }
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
                Form {
                    controls
                }
                .formStyle(.grouped)
                .scrollContentBackground(.hidden)
                // The groups line up with the buttons under them.
                .padding(.horizontal, Tokens.Space.s6 - SettingsPage.formInset)
            }
        }
        .task { onTitle = true }
    }

    private var symbol: String {
        switch page {
        case .whatPluginsAre: return "puzzlepiece.extension"
        case .addSource: return "antenna.radiowaves.left.and.right"
        case .unofficial: return "exclamationmark.shield"
        case .manage: return "switch.2"
        case .install: return "doc.badge.plus"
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
            Section {
                line("antenna.radiowaves.left.and.right", "**Sources** play music from your own server or a service.")
                line("puzzlepiece.extension", "**Extensions** add features, such as AI Lyrics and Customize.")
            } footer: {
                note("A plugin can reach only the addresses it lists, and never your files.")
            }
        case .addSource:
            Section {
                if sources.unavailable {
                    SourcesUnavailableNotice()
                }
                ForEach(sources.presets) { preset in
                    PresetRow(preset: preset, plugin: sources.plugin(preset.plugin)) {
                        connecting = preset
                    }
                }
                if sources.presets.isEmpty {
                    NoSourcesRow()
                }
            }
        case .unofficial:
            Section {
                UnofficialPluginsSwitch()
            }
        case .manage:
            Section {
                let plugins = sources.plugins + sources.extensions
                ForEach(plugins) { plugin in
                    PluginGuideRow(plugin: plugin)
                }
                if plugins.isEmpty {
                    NoSourcesRow()
                }
            } footer: {
                note("To remove one, choose Uninstall… under it in Settings.")
            }
        case .install:
            Section {
                LabeledContent {
                    Button("Install from File…") {
                        FilePanels.choosePlugin { url in sources.install(path: url.path) }
                    }
                    .buttonStyle(.pillSmall)
                } label: {
                    Text(verbatim: ".jfpkg")
                }
                // What came while the guide was open is there at once.
                ForEach(PluginGuideStore.installed(since: before, in: sources.plugins + sources.extensions)) { plugin in
                    PluginGuideRow(plugin: plugin)
                }
            } footer: {
                note(Self.whereItIs)
            }
        }
    }

    private func line(_ symbol: String, _ text: LocalizedStringKey) -> some View {
        HStack(spacing: Tokens.Space.s3) {
            Image(systemName: symbol)
                .font(.system(size: 16))
                .foregroundStyle(palette[Tokens.Accent.accentText])
                .frame(width: 28, height: 28)
                .accessibilityHidden(true)
            Text(text)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private func note(_ text: LocalizedStringKey) -> some View {
        Text(text)
            .foregroundStyle(palette[Tokens.Ink.ink70])
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// An installed plugin with its badge and its switch.
private struct PluginGuideRow: View {
    var plugin: SourcePlugin

    @Environment(SourcesStore.self) private var sources
    @Environment(SettingsStore.self) private var settings

    var body: some View {
        Toggle(isOn: Binding(get: { plugin.enabled }, set: { sources.setEnabled(plugin.id, $0) })) {
            HStack(spacing: Tokens.Space.s3) {
                PluginIcon(plugin: plugin, size: 28)
                VStack(alignment: .leading, spacing: 1) {
                    Text(plugin.name)
                    Text(SourceText.badge(plugin))
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
        }
        // As in Settings › Sources, an unofficial one follows Allow Unofficial Plugins.
        .disabled(plugin.badge == .community && !settings.current.allowCommunityPlugins)
        .help("Enabled")
    }
}

/// "No Sources Installed", in Settings › Sources and the plugin guide.
struct NoSourcesRow: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("No Sources Installed")
            Text("Install a source plugin from a .jfpkg file.")
                .font(.footnote)
                .foregroundStyle(.secondary)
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
        .unofficialPluginsWarning(isPresented: $warning) {
            sources.allowUnofficialPlugins()
        }
    }
}

/// Plugin Guide…, in the headings of Settings › Sources and Settings › Extensions.
struct PluginGuideButton: View {
    @Environment(PluginGuideStore.self) private var guide

    var body: some View {
        Button("Plugin Guide…") {
            guide.show()
        }
        .buttonStyle(.pillSmall)
    }
}
