// The mini player (ADR-0026 §4, ADR-0049; docs/ui.md "The player bar and the mini player"), in its own
// small window above other windows (Platform/MiniPlayerWindow.swift). Every length is the core's
// (`MiniWindowSpec`): the Card, the Cover or the Bar (MiniPlayerLayouts.swift) in the window's outline, on
// its glass. The cover opens Jellyfesh; the rest of the window moves it. Close shows while the pointer is
// on the window, the window has the keyboard, or VoiceOver is on. With nothing playing it says "Nothing
// Playing". While a remote session runs it shows the session's track (ADR-0018). Nothing time-driven is
// drawn while the window cannot be seen.

import SwiftUI

struct MiniPlayerView: View {
    @Environment(MiniPlayerStore.self) private var miniPlayer
    @Environment(\.accessibilityVoiceOverEnabled) private var voiceOver
    /// The window can be seen: nothing time-driven is drawn while it cannot.
    @State private var visible = true

    var body: some View {
        let window = miniPlayer.window
        MiniPlayerLayout(window: window, controls: miniPlayer.controlsShown || voiceOver)
            .frame(width: window.width, height: window.height)
            .background {
                ZStack {
                    WindowVisibilityReader(onChange: { visible = $0 })
                    PointerHoverReader(onChange: { miniPlayer.point($0) })
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(Text("Mini Player"))
            .accessibilityAction(.showMenu) { miniPlayer.showMenu() }
            .accessibilityAction(named: Text("Open Jellyfesh")) { miniPlayer.openApp?() }
            .modifier(MiniSurroundings(visible: visible))
    }
}

/// The window's layout on its glass, with Close where the core puts it.
private struct MiniPlayerLayout: View {
    var window: MiniWindowSpec
    /// Close, and in the Cover layout the lines and the buttons, show.
    var controls: Bool

    @Environment(MiniPlayerStore.self) private var miniPlayer
    @Environment(\.effects) private var effects

    var body: some View {
        ZStack {
            if window.layout == .cover {
                MiniPicture(window: window)
            }
            // Everything that is no button moves the window.
            MiniWindowGround(opensApp: window.layout == .cover)
                .accessibilityHidden(true)
            switch window.layout {
            case .card: MiniCard(window: window)
            case .cover: MiniCoverControls(window: window, shown: controls)
            case .bar: MiniBar(window: window)
            }
            close
        }
        .background { MiniGlass(outline: window.outline) }
        .clipShape(window.outline)
        .overlay {
            // The ring is the circle's own edge.
            if window.progress == .ring {
                MiniProgressRing(width: window.progressWidth)
            } else {
                MiniGlassEdge(outline: window.outline)
            }
        }
        .animation(Motion.fluid(effects.animates ? Tokens.MiniWindow.controlsMs : Tokens.Motion.dur1Ms), value: controls)
    }

    private var close: some View {
        let place: Alignment
        switch window.closeAt {
        case .corner: place = .topTrailing
        case .end: place = .trailing
        case .top: place = .top
        }
        return MiniCloseButton(window: window) { miniPlayer.close() }
            .padding(window.closeInsets)
            .opacity(controls ? 1 : 0)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: place)
    }
}

/// Close Mini Player: on the glass a glyph that a circle fills under the pointer; over a cover on the dark
/// that its lines have.
private struct MiniCloseButton: View {
    var window: MiniWindowSpec
    var action: () -> Void

    @Environment(ThemeStore.self) private var theme

    var body: some View {
        let onCover = window.layout == .cover
        let button = Button(action: action) {
            Image(systemName: "xmark")
        }
        .buttonStyle(IconButtonStyle(side: window.close, glyph: (window.close * 0.45).rounded(), prominent: onCover))
        .accessibilityLabel(Text("Close Mini Player"))
        .help(Text("Close Mini Player"))
        if onCover {
            button
                .background(Circle().fill(Color.black.opacity(Tokens.MiniWindow.scrim)))
                .environment(\.palette, theme.palette(for: .dark))
        } else {
            button
        }
    }
}

/// The tab that stays at the screen's edge while the mini player is hidden there: pointing at it, or a
/// click, brings the window back.
struct MiniPlayerTab: View {
    @Environment(MiniPlayerStore.self) private var miniPlayer

    var body: some View {
        Button {
            miniPlayer.comeBack()
        } label: {
            MiniTabFace(pointed: miniPlayer.tabPointed)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .background {
            PointerHoverReader(onChange: { miniPlayer.pointTab($0) })
        }
        .accessibilityLabel(Text("Show Mini Player"))
        .help(Text("Show Mini Player"))
        .modifier(MiniSurroundings(visible: true))
    }
}

/// A pill of the window's glass with a grip along it: upright at a side of the screen, lying at its top.
struct MiniTabFace: View {
    var pointed: Bool

    @Environment(\.palette) private var palette

    var body: some View {
        GeometryReader { tab in
            let size = tab.size
            let upright = size.height > size.width
            let outline = RoundedRectangle(cornerRadius: min(size.width, size.height) / 2, style: .circular)
            Capsule()
                .fill(palette[pointed ? Tokens.Ink.ink70 : Tokens.Ink.ink30])
                .frame(width: upright ? 3 : 28, height: upright ? 28 : 3)
                .frame(width: size.width, height: size.height)
                .background { MiniGlass(outline: outline) }
                .overlay { MiniGlassEdge(outline: outline) }
        }
    }
}

/// What the mini player's windows draw with, as the main window does for its own (RootView): the theme for
/// the window's appearance, the look and the effects the system and the person allow.
private struct MiniSurroundings: ViewModifier {
    var visible: Bool

    @Environment(SettingsStore.self) private var settings
    @Environment(ThemeStore.self) private var theme
    @Environment(LookStore.self) private var lookStore
    @Environment(SystemState.self) private var system
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency

    func body(content: Content) -> some View {
        let look = LookStyle(state: lookStore.state)
        let palette = theme.palette(for: colorScheme)
        content
            .stillForPictures(system.picture)
            .environment(\.palette, palette)
            .environment(\.effects, effects(look: look))
            .environment(\.look, look)
            .tint(palette[Tokens.Accent.accent])
    }

    private func effects(look: LookStyle) -> Effects {
        let current = settings.current
        let transparency = look.transparency(setting: Double(current.transparency))
        return Effects(
            reduceMotion: system.picture?.reduceMotion ?? reduceMotion,
            solidGlass: reduceTransparency || system.lowPower || current.reduceEffects || transparency <= 0.001,
            reduceEffects: current.reduceEffects,
            windowVisible: visible,
            transparency: transparency,
            still: system.picture?.still ?? false
        )
    }
}

/// The system's material with the Veil tint (in the glass style, ADR-0039), or solid Cloud when
/// transparency is reduced.
private struct MiniGlass: View {
    var outline: RoundedRectangle

    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look

    var body: some View {
        if effects.solidGlass {
            outline.fill(palette[Tokens.Glass.cloud])
        } else {
            ZStack {
                BehindWindowMaterial(cornerRadius: outline.cornerSize.width)
                outline.fill(GlassLevel.veil.tintColor(palette, transparency: effects.transparency,
                                                       recipe: look.glassRecipe))
            }
        }
    }
}

/// The glass's one edge.
private struct MiniGlassEdge: View {
    var outline: RoundedRectangle

    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects

    var body: some View {
        outline
            .strokeBorder(palette[effects.solidGlass ? Tokens.Line.lineSoft : Tokens.Glass.glassEdge], lineWidth: 1)
            .allowsHitTesting(false)
    }
}

extension MiniWindowSpec {
    /// The window's outline: round ends are half circles, other corners the app's.
    var outline: RoundedRectangle {
        RoundedRectangle(cornerRadius: corner, style: shape == .capsule ? .circular : .continuous)
    }

    /// Where Close stands: as far from a corner as what lies over the cover, and at the end of a row in
    /// the room the core left for it there.
    var closeInsets: EdgeInsets {
        switch closeAt {
        case .corner:
            let inset = layout == .cover ? inset : Tokens.Space.s2
            return EdgeInsets(top: inset, leading: 0, bottom: 0, trailing: inset)
        case .end:
            // `end_padding` is Close, the gap before it (4 in a bar, 6 in a card) and the rest.
            return EdgeInsets(top: 0, leading: 0, bottom: 0, trailing: endPadding - close - (layout == .bar ? 4 : 6))
        case .top:
            return EdgeInsets(top: progressWidth + 6, leading: 0, bottom: 0, trailing: 0)
        }
    }
}
