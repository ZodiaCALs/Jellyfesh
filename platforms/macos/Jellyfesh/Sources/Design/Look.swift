// The look (ADR-0020, docs/ui.md "The Look slice"): the core's resolved values as the numbers the
// views draw with: radii × the corner scale, glass that the Transparency setting and Reduce
// Transparency still overrule, the aurora's strength, the platform's own faces (SF, SF Rounded,
// New York, SF Mono) at the text scale, spacing for the density, the lyrics' weight and highlight
// (lyrics have no glow: ADR-0038), and the order of the sidebar and Home. With `customized` false
// every value is the Luminous default, whatever the slice holds, and the app draws exactly as in
// v0.0.6. From v0.1.1 (ADR-0039) also a font family Customize's Typeface names, drawn where it is
// installed, and settings the core resolves with Jellyfesh Pro, customized or not: the glass style's
// recipe, the Now Playing backdrop and the vinyl record (ADR-0038 §4); from v0.2.0 the lyrics' own font,
// weight and colour too (ADR-0059). The rules are pure, for tests.

import SwiftUI

extension LookHighlight {
    /// The colour it is: the lyrics' sung ink for Artwork (v0.0.6), the accent, or the person's own.
    func ink(in palette: Palette) -> Color { rgba(in: palette).map(Color.init(rgba:)) ?? .primary }

    /// The same as 0xRRGGBBAA; nil while the theme has no such colour.
    func rgba(in palette: Palette) -> UInt32? {
        switch self {
        case .artwork: return palette.colors["ink.\(Tokens.Lyrics.inkSung)"]
        case .accent: return palette.colors[Tokens.Accent.accentText.name]
        case .custom(let rgb): return ((rgb & 0xFF_FFFF) << 8) | 0xFF
        }
    }
}

struct LookStyle: Equatable {
    var state: LookState

    static let luminous = LookStyle(state: .luminous)

    var customized: Bool { state.customized }

    // MARK: Shapes, glass and the field

    /// Radii ×, 0–2 (1 is Luminous).
    var cornerScale: CGFloat {
        customized ? CGFloat(Self.clamp(state.cornerScale, 0, 2, otherwise: 1)) : 1
    }

    /// A radius in this look.
    func radius(_ base: CGFloat) -> CGFloat { base * cornerScale }

    /// How much glass shows what is behind it, 0 (solid panels) to 1 (Luminous).
    var glass: Double {
        customized ? Double(Self.clamp(state.glass, 0, 1, otherwise: 1)) : 1
    }

    /// The Transparency the glass is drawn with: the setting's, times the look's glass, so the
    /// setting and Reduce Transparency still win (ADR-0020).
    func transparency(setting: Double) -> Double {
        min(max(setting, 0), 1) * glass
    }

    /// The glass style's recipe (ADR-0039): a setting the core resolves (Standard while Pro is off),
    /// so it applies whether or not the look is customized.
    var glassRecipe: GlassStyleRecipe { state.glassRecipe }

    /// The Now Playing backdrop to draw for the setting: Fluid only while the core draws it (Jellyfesh
    /// Pro, with its motion), Artwork in its place otherwise (ADR-0039). The other backdrops show at
    /// once, before the core answers.
    func backdrop(setting: BackdropOption) -> BackdropOption {
        guard setting == .fluid else { return setting }
        return state.backdrop == .fluid && state.fluid != nil ? .fluid : .artwork
    }

    /// The field's aurora strength (`field.aurora-strength` while not customized).
    var aurora: Double {
        guard customized else { return Tokens.Field.auroraStrength }
        return Double(Self.clamp(state.aurora, 0, 1, otherwise: Float(Tokens.Field.auroraStrength)))
    }

    // MARK: Type and spacing

    /// The platform's own face for the typeface: SF, SF Rounded, New York or SF Mono.
    var fontDesign: Font.Design {
        customized ? Self.design(of: state.typeface) : .default
    }

    static func design(of typeface: LookTypeface) -> Font.Design {
        switch typeface {
        case .system: return .default
        case .rounded: return .rounded
        case .serif: return .serif
        case .mono: return .monospaced
        }
    }

    /// The family Customize's Typeface names (ADR-0039), while customized; nil for the typeface's
    /// face.
    var fontFamily: String? {
        customized ? Self.family(state.fontFamily) : nil
    }

    /// A family's name, or nil for a blank one.
    private static func family(_ name: String?) -> String? {
        name?.trimmingCharacters(in: .whitespacesAndNewlines).nilIfEmpty
    }

    /// Every type size ×, 0.85–1.30.
    var textScale: CGFloat {
        customized ? CGFloat(Self.clamp(state.textScale, 0.85, 1.3, otherwise: 1)) : 1
    }

    /// A type size in this look.
    func size(_ base: CGFloat) -> CGFloat { base * textScale }

    /// A font in this look's face at exactly `size` points: the family Typeface names where this
    /// Mac has it, else the system's font in the typeface's design.
    func face(size: CGFloat, weight: Font.Weight = .regular) -> Font {
        if let family = fontFamily, let font = InstalledFonts.font(family: family, size: size, weight: weight) {
            return font
        }
        return .system(size: size, weight: weight, design: fontDesign)
    }

    /// A font in this look's face, at this look's scale.
    func font(size: CGFloat, weight: Font.Weight = .regular) -> Font {
        face(size: self.size(size), weight: weight)
    }

    /// The font for text without one of its own (controls, menus): the family's at the system's
    /// size while Typeface names one, else nil (the system's, in the typeface's design).
    var defaultFont: Font? {
        guard fontFamily != nil else { return nil }
        return face(size: NSFont.systemFontSize)
    }

    /// Spacing × 0.8, 1 or 1.2 for the density.
    var densityScale: CGFloat {
        guard customized else { return 1 }
        switch state.density {
        case .compact: return 0.8
        case .standard: return 1
        case .roomy: return 1.2
        }
    }

    /// A spacing in this look.
    func spacing(_ base: CGFloat) -> CGFloat { base * densityScale }

    // MARK: Lyrics

    // The lyrics' own look (ADR-0059): what the person chose in the lyrics' menu, or what an appearance
    // plugin says, as the core resolves it. So these hold whether or not the look is customized.

    /// The lyrics' weight.
    var lyricsWeight: Font.Weight {
        switch state.lyricsWeight {
        case .regular: return .regular
        case .medium: return .medium
        case .semibold: return .semibold
        case .bold: return .bold
        case .heavy: return .heavy
        }
    }

    /// The colour of sung words.
    func sungInk(_ palette: Palette) -> Color { state.lyricsHighlight.ink(in: palette) }

    /// What lyrics are set in, at exactly `size` points: the family the core names, where this Mac has it, else
    /// the system's font in the lyrics' typeface.
    func lyricsFace(size: CGFloat, weight: Font.Weight) -> Font {
        if let family = Self.family(state.lyricsFontFamily),
           let font = InstalledFonts.font(family: family, size: size, weight: weight) {
            return font
        }
        return .system(size: size, weight: weight, design: Self.design(of: state.lyricsTypeface))
    }

    /// The same at this look's scale.
    func lyricsFont(size: CGFloat, weight: Font.Weight) -> Font {
        lyricsFace(size: self.size(size), weight: weight)
    }

    /// Now Playing's artwork as a turning record (ADR-0038 §4): the core sets it only while Pro is
    /// active, with or without an appearance plugin.
    var vinyl: Bool { state.vinyl }

    // MARK: Layout

    /// Now Playing's layout: Stage (v0.0.6), Artwork or Lyrics.
    var nowPlaying: LookNowPlayingLayout { customized ? state.nowPlaying : .stage }

    /// The player at the bottom of the window: Bar (v0.0.6), Compact or Floating.
    var miniPlayer: LookMiniPlayerStyle { customized ? state.miniPlayer : .bar }

    // MARK: Places

    /// The sidebar's places, in order: the look's, each once; Luminous's when none of the
    /// library's places would be left (the core keeps one, so this only guards a bad answer).
    var sidebar: [LookPlace] {
        guard customized else { return LookState.luminous.sidebar }
        var seen = Set<LookPlace>()
        let places = state.sidebar.filter { seen.insert($0).inserted }
        let library: Set<LookPlace> = [.home, .albums, .artists, .songs, .playlists, .favourites]
        return places.contains(where: library.contains) ? places : LookPlace.allCases
    }

    /// Home's sections, in order, each once.
    var home: [LookHomeSection] {
        guard customized else { return LookState.luminous.home }
        var seen = Set<LookHomeSection>()
        return state.home.filter { seen.insert($0).inserted }
    }

    private static func clamp(_ value: Float, _ low: Float, _ high: Float, otherwise: Float) -> Float {
        value.isFinite ? min(max(value, low), high) : otherwise
    }
}

private struct LookKey: EnvironmentKey {
    static let defaultValue = LookStyle.luminous
}

extension EnvironmentValues {
    var look: LookStyle {
        get { self[LookKey.self] }
        set { self[LookKey.self] = newValue }
    }
}

/// A system font in the look's face and scale.
private struct LookFont: ViewModifier {
    var size: CGFloat
    var weight: Font.Weight
    @Environment(\.look) private var look

    func body(content: Content) -> some View {
        content.font(look.font(size: size, weight: weight))
    }
}

/// A page's margins (Luminous: s7 at the sides, s6 above and below) at the look's density.
private struct PagePadding: ViewModifier {
    @Environment(\.look) private var look

    func body(content: Content) -> some View {
        content
            .padding(.horizontal, look.spacing(Tokens.Space.s7))
            .padding(.vertical, look.spacing(Tokens.Space.s6))
    }
}

/// A grouped surface (Luminous's lists and cards) with the look's corners. On a sheet, which is a surface
/// already, it has what the buttons have there, a quiet fill with a soft edge: the page's edge of light and its
/// shadow would only blur it, most of all on macOS 26's white sheets.
private struct SurfaceCard: ViewModifier {
    @Environment(\.look) private var look
    @Environment(\.palette) private var palette
    @Environment(\.buttonGround) private var place

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: look.radius(surfaceRadius), style: .continuous)
        // Rows fill to the card's edges when hovered or playing (`rMd` corners): clipped to the
        // card, the first and last rows round with its corners instead of drawing a second, tighter
        // curve past them (v0.1.1).
        let card = content
            .environment(\.buttonGround, .surface)
            .clipShape(shape)
        if place == .surface {
            card
                .background(shape.fill(palette[Tokens.Line.fill]))
                .overlay(shape.strokeBorder(palette[Tokens.Line.lineSoft], lineWidth: 1))
        } else {
            card.surface(in: shape)
        }
    }
}

extension View {
    /// `font(.system(size:weight:))` in the look's face and at its text scale.
    func lookFont(size: CGFloat, weight: Font.Weight = .regular) -> some View {
        modifier(LookFont(size: size, weight: weight))
    }

    /// A grouped surface with Luminous's corner radius, scaled by the look.
    func surfaceCard() -> some View {
        modifier(SurfaceCard())
    }

    /// A page's margins at the look's density.
    func pagePadding() -> some View {
        modifier(PagePadding())
    }
}
