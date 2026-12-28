// The floating sidebar panel (ADR-0023, Jellyfesh Web's), in windows wider than 760 pt unless the
// places are in the icon rail (IconRail.swift) or the top bar (TopBar.swift; ADR-0050): the
// wordmark, then Home, Albums, Artists, Songs, Playlists, Favourites and Downloads, a line, Search
// and Sources, and at its foot Open Files… and Settings; while the core scans, the scan's progress
// above them. A panel of Mist glass (it carries text; Misty 1.2 clause 11.4, docs/ui.md v0.0.10)
// with `r-2xl` corners and `shadow-1`, 12 pt from the window's edges; solid Cloud when transparency
// is reduced. The places are the web's rows: 42 pt high, the chosen one in accent text on
// `accent-soft`, the artwork's accent or the person's own colour and never the system's blue
// (PRI-05). A customized look lists the places it shows in its order (ADR-0020).

import AppKit
import SwiftUI

struct SidebarPanel: View {
    @Environment(AppModel.self) private var model
    @Environment(Router.self) private var router
    @Environment(\.look) private var look

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Wordmark()
                .padding(.horizontal, 10)
                .padding(.bottom, Tokens.Space.s6)
            FadingList {
                VStack(alignment: .leading, spacing: 3) {
                    ForEach(SidebarItem.panelEntries(for: look), id: \.self) { entry in
                        switch entry {
                        case .place(let item):
                            PanelItem(title: item.title, symbol: item.symbol, selected: router.selection == item) {
                                router.show(item)
                            }
                        case .separator:
                            PanelSeparator()
                        }
                    }
                }
            }
            ScanStatus()
            VStack(alignment: .leading, spacing: 2) {
                PanelItem(title: "Open Files…", symbol: OpenFilesButton.symbol, selected: false) {
                    FilePanels.chooseAudioFiles { urls in model.open(urls) }
                }
                .disabled(model.startupError != nil)
                PanelItem(title: SidebarItem.settings.title, symbol: SidebarItem.settings.symbol,
                          selected: router.selection == .settings) {
                    router.show(.settings)
                }
            }
            .padding(.top, Tokens.Space.s2)
        }
        .padding(.vertical, Tokens.Space.s5)
        .padding(.horizontal, Tokens.Space.s3)
        .frame(width: ShellLayout.sidebarWidth)
        .frame(maxHeight: .infinity, alignment: .top)
        .modifier(PanelGlass())
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Library sections"))
    }
}

/// The line between the library's places and Search and Sources.
struct PanelSeparator: View {
    @Environment(\.palette) private var palette

    var body: some View {
        Rectangle()
            .fill(palette[Tokens.Line.lineSoft])
            .frame(height: 1)
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.vertical, Tokens.Space.s2)
            .accessibilityHidden(true)
    }
}

/// A place as an icon (the rail, and the top bar once its names have folded away): accent on
/// `accent-soft` while it is shown, its name as the tooltip and for VoiceOver.
struct PlaceButton: View {
    var item: SidebarItem
    var size: CircleSize

    @Environment(Router.self) private var router

    var body: some View {
        let selected = router.selection == item
        Button {
            router.show(item)
        } label: {
            Image(systemName: item.symbol)
        }
        .buttonStyle(ToggleButtonStyle(isOn: selected, size: size))
        .accessibilityLabel(Text(item.title))
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
        .help(Text(item.title))
    }
}

/// Open Files… as an icon, at the rail's foot and the top bar's end.
struct OpenFilesButton: View {
    static let symbol = "doc.badge.plus"

    var size: CircleSize
    @Environment(AppModel.self) private var model

    var body: some View {
        Button {
            FilePanels.chooseAudioFiles { urls in model.open(urls) }
        } label: {
            Image(systemName: Self.symbol)
        }
        .buttonStyle(IconButtonStyle(size))
        .disabled(model.startupError != nil)
        .accessibilityLabel(Text("Open Files…"))
        .help(Text("Open Files…"))
    }
}

/// The app's icon, the one chosen in Settings › Appearance › App Icon (Automatic: Steel in a dark
/// window, Ice in a light one).
struct AppMark: View {
    var side: CGFloat
    @Environment(SettingsStore.self) private var settings
    @Environment(\.palette) private var palette

    var body: some View {
        Image(AppIconChoice.wordmarkThumbnail(for: settings.current.appIcon, dark: palette.isDark))
            .resizable()
            .interpolation(.high)
            .frame(width: side, height: side)
            .clipShape(RoundedRectangle(cornerRadius: side * 9 / 32, style: .continuous))
            .accessibilityHidden(true)
    }
}

/// The app's icon and name at the top of the panel.
private struct Wordmark: View {
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: 11) {
            AppMark(side: 32)
            Text(verbatim: "Jellyfesh")
                .lookFont(size: 16, weight: .bold)
                .tracking(-0.16)
                .foregroundStyle(palette[Tokens.Ink.ink90])
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

/// A row of the panel: the place's glyph and name; on hover a soft fill, when chosen accent text on
/// `accent-soft`, semibold.
private struct PanelItem: View {
    var title: LocalizedStringKey
    var symbol: String
    var selected: Bool
    var action: () -> Void

    @Environment(\.palette) private var palette
    @Environment(\.look) private var look
    @Environment(\.isEnabled) private var isEnabled
    @State private var hovering = false

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: look.radius(Tokens.Radius.rLg), style: .continuous)
        Button(action: action) {
            HStack(spacing: Tokens.Space.s3) {
                Image(systemName: symbol)
                    .font(.system(size: 16, weight: .regular))
                    .frame(width: 22)
                Text(title)
                    .lookFont(size: 14.5, weight: selected ? .semibold : .medium)
                    .lineLimit(1)
                Spacer(minLength: 0)
            }
            .foregroundStyle(foreground)
            .padding(.horizontal, Tokens.Space.s3)
            .frame(minHeight: 42)
            .background(shape.fill(background))
            .contentShape(shape)
        }
        .buttonStyle(PressScaleStyle(scale: 0.97))
        .onHover { hovering = $0 }
        .opacity(isEnabled ? 1 : 0.4)
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }

    private var foreground: Color {
        if selected { return palette[Tokens.Accent.accentText] }
        return palette[hovering ? Tokens.Ink.ink90 : Tokens.Ink.ink70]
    }

    private var background: Color {
        if selected { return palette[Tokens.Accent.accentSoft] }
        return hovering ? palette[Tokens.Line.fillHover] : .clear
    }
}

/// The panel's glass, the rail's and the top bar's: Mist with its live blur, the full glass edge and
/// `shadow-1` (docs/ui.md v0.0.10); solid Cloud when transparency is reduced. Not Liquid Glass on
/// macOS 26 either: the places carry text, and the chosen one must show the accent as it is
/// (PRI-05).
struct PanelGlass: ViewModifier {
    @Environment(\.look) private var look

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: look.radius(Tokens.Radius.r2xl), style: .continuous)
        content
            .glass(.mist, in: shape)
            .elevation(Tokens.Elevation.shadow1)
    }
}

/// Scan progress above the panel's foot while the core scans.
private struct ScanStatus: View {
    @Environment(LibraryStore.self) private var library
    @Environment(\.palette) private var palette

    var body: some View {
        if library.scanning {
            HStack(spacing: Tokens.Space.s2) {
                ProgressView()
                    .controlSize(.small)
                VStack(alignment: .leading, spacing: 0) {
                    Text("Scanning Library")
                        .lookFont(size: 11, weight: .semibold)
                        .foregroundStyle(palette[Tokens.Ink.ink90])
                    if case .progress(let seen, _, _)? = library.scan {
                        Text("Files checked: \(seen)")
                            .lookFont(size: 11)
                            .foregroundStyle(palette[Tokens.Ink.ink70])
                            .monospacedDigit()
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.vertical, Tokens.Space.s2)
            .accessibilityElement(children: .combine)
        }
    }
}

/// The same where there is room for a spinner only (the rail, the top bar): the words are its
/// tooltip and VoiceOver's.
struct ScanSpinner: View {
    @Environment(LibraryStore.self) private var library

    var body: some View {
        if library.scanning {
            ProgressView()
                .controlSize(.small)
                .accessibilityLabel(words)
                .help(words)
        }
    }

    private var words: String {
        let scanning = String(localized: "Scanning Library")
        guard case .progress(let seen, _, _)? = library.scan else { return scanning }
        return scanning + ". " + String(localized: "Files checked: \(seen)")
    }
}
