// Glass per ADR-0007: Misty's grades on the nearest system material with the grade's tint on
// top; solid Cloud when transparency is reduced (MAT-08). One edge, one shadow, nothing animated
// on the glass itself (MAT-04, MAT-10). macOS 26's Liquid Glass is used where the ADR allows it.
// The Transparency setting (v0.0.4) moves each grade to a thicker or thinner material and sets
// its tint's alpha from the shared glass-alpha port (GlassLook, GlassTransparency); at 0 % the
// glass is solid Cloud. A glass style (v0.1.1, ADR-0039, Jellyfesh Pro) is a recipe the look
// carries: its thickness moves each material thicker or thinner (the system's materials have their
// own blur and saturation), its alpha scales each tint, and Smoked, Milky and Deep tint with a
// colour of their own; Liquid Glass takes the clear variant for Clear and the style's tint.

import SwiftUI

/// Misty's glass grades, clearest first.
enum GlassLevel {
    /// Frames (the Misty artwork frame): `.ultraThinMaterial` at the default transparency.
    case clear
    /// Cards: `.thinMaterial` at the default transparency.
    case mist
    /// Bars and the mini player: `.regularMaterial` at the default transparency.
    case veil

    var tint: ThemeColorKey {
        switch self {
        case .clear: return Tokens.Glass.tintClear
        case .mist: return Tokens.Glass.tintMist
        case .veil: return Tokens.Glass.tintVeil
        }
    }

    /// The grade's one edge (Misty 1.2, PRI-02): Clear, which only frames artwork, the soft glass
    /// edge; Mist and Veil the full one.
    var edgeColor: ThemeColorKey {
        self == .clear ? Tokens.Glass.glassEdgeSoft : Tokens.Glass.glassEdge
    }

    /// The grade's usual material, as a thickness the transparency setting can move.
    var baseThickness: GlassLook.Thickness {
        switch self {
        case .clear: return .ultraThin
        case .mist: return .thin
        case .veil: return .regular
        }
    }

    /// The material at `transparency` in a glass style, or nil for solid Cloud.
    func material(transparency: Double, recipe: GlassStyleRecipe = .standard) -> Material? {
        GlassLook.thickness(base: baseThickness, transparency: transparency, styleShift: recipe.thickness)
            .map(Self.systemMaterial)
    }

    /// The tint at `transparency` in a glass style: the grade's tint colour, or the style's own
    /// (Smoked, Milky, Deep), with the grade's alpha × the style's through the port.
    func tintColor(_ palette: Palette, transparency: Double, recipe: GlassStyleRecipe = .standard) -> Color {
        let key = self.tint
        let colour = recipe.tint.map(ThemeColorKey.init) ?? key
        let alpha = GlassLook.styledAlpha(palette.alpha(of: key), recipe: recipe)
        return palette.color(colour, alpha: GlassTransparency.alpha(alpha, transparency: transparency))
    }

    static func systemMaterial(_ thickness: GlassLook.Thickness) -> Material {
        switch thickness {
        case .ultraThin: return .ultraThinMaterial
        case .thin: return .thinMaterial
        case .regular: return .regularMaterial
        case .thick: return .thickMaterial
        case .ultraThick: return .ultraThickMaterial
        }
    }
}

private struct GlassBackground<S: InsettableShape>: ViewModifier {
    var grade: GlassLevel
    var shape: S
    var edge: Bool
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look

    func body(content: Content) -> some View {
        let recipe = look.glassRecipe
        return content
            .background {
                if !effects.solidGlass, let material = grade.material(transparency: effects.transparency, recipe: recipe) {
                    shape.fill(material)
                        .overlay(shape.fill(grade.tintColor(palette, transparency: effects.transparency, recipe: recipe)))
                } else {
                    shape.fill(palette[Tokens.Glass.cloud])
                }
            }
            .overlay {
                if edge {
                    shape.strokeBorder(palette[effects.solidGlass ? Tokens.Line.lineSoft : grade.edgeColor],
                                       lineWidth: 1)
                }
            }
    }
}

/// One layer of an elevation shadow.
private struct ElevationLayer: ViewModifier {
    var layer: ShadowLayer?
    @Environment(\.palette) private var palette

    func body(content: Content) -> some View {
        // CSS blur is twice the Gaussian radius SwiftUI takes; spread has no SwiftUI equivalent.
        content.shadow(color: layer.map { palette[$0.color] } ?? .clear, radius: (layer?.blur ?? 0) / 2,
                       x: layer?.x ?? 0, y: layer?.y ?? 0)
    }
}

private struct Elevation: ViewModifier {
    var shadow: Shadow
    /// Its wide layer alone.
    var wide: Bool
    @Environment(\.palette) private var palette

    func body(content: Content) -> some View {
        let layers = palette.layers(shadow)
        if wide {
            content.modifier(ElevationLayer(layer: layers.last))
        } else {
            content
                .modifier(ElevationLayer(layer: layers.first))
                .modifier(ElevationLayer(layer: layers.dropFirst().first))
        }
    }
}

/// An elevation shadow under something opaque (a cover), cast by its shape behind it: each layer by itself, not one
/// around the other and both around the picture, which the window server would draw aside twice for every cover.
struct ShapeShadow<S: InsettableShape>: View {
    var shape: S
    var shadow: Shadow
    @Environment(\.palette) private var palette

    var body: some View {
        ZStack {
            // The wide layer lies under the narrow one.
            ForEach(Array(palette.layers(shadow).enumerated().reversed()), id: \.offset) { _, layer in
                // A point smaller than what covers it: nothing of it shows at the edge.
                shape.inset(by: 1)
                    .fill(palette[Tokens.Glass.cloud])
                    .modifier(ElevationLayer(layer: layer))
            }
        }
        .accessibilityHidden(true)
    }
}

extension View {
    /// A glass surface of `grade` in `shape`, with Misty's one edge.
    func glass<S: InsettableShape>(_ grade: GlassLevel, in shape: S, edge: Bool = true) -> some View {
        modifier(GlassBackground(grade: grade, shape: shape, edge: edge))
    }

    /// One of the elevation shadows (`Tokens.Elevation.shadow1` to `shadow3`), for a glass surface with what is on
    /// it. Its two layers are one around the other, and that makes one shadow of the whole: a single one would fall
    /// from each word and row on the glass.
    func elevation(_ shadow: Shadow) -> some View {
        modifier(Elevation(shadow: shadow, wide: false))
    }

    /// The same for a shape in one colour, of which a page has many (cards, buttons, a segment's thumb): only its
    /// wide layer. The narrow one, a breath over 2 pt, does not show under them, and for a shadow around a shadow
    /// the window server draws the shape aside once more: on macOS 15 it did not always finish that. A cover has
    /// both, cast by its shape (`ShapeShadow`).
    func wideElevation(_ shadow: Shadow) -> some View {
        modifier(Elevation(shadow: shadow, wide: true))
    }
}

/// The floating mini player and player bar: Veil with rounded corners (`player.mini-radius`,
/// `r-xl`) on macOS 14 and 15; Liquid Glass inside a `GlassEffectContainer` on macOS 26
/// (ADR-0007); solid Cloud when transparency is reduced.
struct FloatingGlass<Content: View>: View {
    var cornerRadius: CGFloat
    @ViewBuilder var content: Content
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look
    @Environment(\.palette) private var palette

    private var shape: RoundedRectangle {
        RoundedRectangle(cornerRadius: look.radius(cornerRadius), style: .continuous)
    }

    var body: some View {
        if effects.solidGlass {
            content.glass(.veil, in: shape)
        } else {
            liquidOrVeil
        }
    }

    #if compiler(>=6.2)
    @ViewBuilder private var liquidOrVeil: some View {
        if #available(macOS 26.0, *) {
            GlassEffectContainer {
                content.glassEffect(liquidGlass, in: shape)
            }
        } else {
            content.glass(.veil, in: shape)
        }
    }

    /// Liquid Glass in the glass style (ADR-0039): the clear variant for a thinner style (Clear),
    /// tinted with the style's colour at Veil's styled alpha (Smoked, Milky, Deep), else regular.
    @available(macOS 26.0, *)
    private var liquidGlass: Glass {
        let recipe = look.glassRecipe
        let glass: Glass = recipe.thickness < 0 ? .clear : .regular
        guard let tint = recipe.tint else { return glass }
        let alpha = GlassLook.styledAlpha(palette.alpha(of: GlassLevel.veil.tint), recipe: recipe)
        return glass.tint(palette.color(ThemeColorKey(tint), alpha: GlassTransparency.alpha(alpha, transparency: effects.transparency)))
    }
    #else
    private var liquidOrVeil: some View {
        content.glass(.veil, in: shape)
    }
    #endif
}

/// The one liquid accent (D2, Artwork style only): the scrubber thumb in Liquid Glass on macOS 26,
/// a plain Veil thumb elsewhere.
struct LiquidThumb: ViewModifier {
    var enabled: Bool
    @Environment(\.effects) private var effects

    @ViewBuilder func body(content: Content) -> some View {
        if enabled && !effects.solidGlass {
            liquid(content)
        } else {
            content
        }
    }

    #if compiler(>=6.2)
    @ViewBuilder private func liquid(_ content: Content) -> some View {
        if #available(macOS 26.0, *) {
            content.glassEffect(.regular.interactive(), in: Circle())
        } else {
            content
        }
    }
    #else
    private func liquid(_ content: Content) -> some View {
        content
    }
    #endif
}

/// Luminous: the content fades out just above the floating player, so the player's glass floats
/// over the field alone (docs/ui.md, "Luminous"). Use it as a mask over the whole content area
/// (it ignores the safe area); `playerZone` is the height the player and its margin take at the
/// bottom, 0 without a player; `top`, the shorter fade under the top bar, 0 without one.
struct PlayerFadeMask: View {
    var playerZone: CGFloat
    var top: CGFloat = 0
    var fade: CGFloat = LuminousGeometry.fadeHeight

    var body: some View {
        VStack(spacing: 0) {
            LinearGradient(colors: [.black.opacity(0), .black], startPoint: .top, endPoint: .bottom)
                .frame(height: top)
            Color.black
            LinearGradient(colors: [.black, .black.opacity(0)], startPoint: .top, endPoint: .bottom)
                .frame(height: playerZone > 0 ? fade : 0)
            Color.clear
                .frame(height: playerZone)
        }
        .ignoresSafeArea()
    }
}

/// Luminous's grouped surfaces (lists, cards, notices): the Mist tint without live blur, one edge
/// and `shadow-1`, so a screen stays within the glass budget; solid Cloud when transparency is
/// reduced.
private struct SurfaceBackground<S: InsettableShape>: ViewModifier {
    var shape: S
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look

    func body(content: Content) -> some View {
        content
            .background {
                shape
                    .fill(effects.solidGlass
                        ? palette[Tokens.Glass.cloud]
                        : GlassLevel.mist.tintColor(palette, transparency: effects.transparency, recipe: look.glassRecipe))
                    .wideElevation(Tokens.Elevation.shadow1)
            }
            .overlay {
                shape.strokeBorder(palette[effects.solidGlass ? Tokens.Line.lineSoft : Tokens.Glass.glassEdge],
                                   lineWidth: 1)
            }
    }
}

extension View {
    /// A grouped surface in `shape` (Luminous): the Mist tint, no live blur, `shadow-1`.
    func surface<S: InsettableShape>(in shape: S) -> some View {
        modifier(SurfaceBackground(shape: shape))
    }
}

/// The corner radius of Luminous's grouped surfaces (the owner's mock-up: 24).
let surfaceRadius: CGFloat = Tokens.Radius.r2xl

/// The Panel Material (docs/ui.md v0.0.10; Misty 1.2 MAT-05, MAT-06): what the app's own menus and
/// popovers (the quality menu, Devices) open on. Solid Cloud by default; Frosted is a 90 % Cloud
/// fill over the blur behind it. Either way it is more opaque than the Veil bar it opens over, so
/// a list behind it never shows through. Menus the system draws (the menu bar, context menus,
/// More's menu) stay native.
enum PanelMaterial: String, CaseIterable, Sendable {
    case solid
    case frosted

    /// Where Settings › Appearance › Transparency › Panel Material was kept on this Mac before the
    /// core's settings had it (v0.0.10); a Frosted choice found there moves to the core once.
    static let defaultsKey = "panelMaterial"

    /// What to send the core for a choice kept on this Mac: Frosted, unless the core has it already.
    static func moved(stored: String?, inCore: PanelMaterial) -> PanelMaterial? {
        guard let stored, PanelMaterial(rawValue: stored) == .frosted, inCore != .frosted else { return nil }
        return .frosted
    }

    /// The material drawn: Frosted only while glass may be translucent; Reduce Transparency,
    /// Increase Contrast, Low Power Mode and Reduce Motion and Transparency keep it solid.
    static func shown(chosen: PanelMaterial, solidGlass: Bool) -> PanelMaterial {
        solidGlass ? .solid : chosen
    }

    /// The Cloud fill's opacity: Frosted's is `panel.frosted-alpha`.
    var cloudOpacity: Double {
        switch self {
        case .solid: return 1
        case .frosted: return Tokens.Panel.frostedAlpha
        }
    }

    var title: String {
        switch self {
        case .solid: return String(localized: "Solid")
        case .frosted: return String(localized: "Frosted")
        }
    }
}

/// A popover's content on the Panel Material: the Cloud fill, under the arrow too. The popover
/// draws the one edge and the one shadow, and the blur Frosted lets through.
private struct PanelSurface: ViewModifier {
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects

    func body(content: Content) -> some View {
        content
            .foregroundStyle(palette[Tokens.Ink.ink90])
            .background(palette[Tokens.Glass.cloud].opacity(effects.panelMaterial.cloudOpacity))
    }
}

extension View {
    /// A popover's content (the quality menu, Devices) on the Panel Material.
    func panelSurface() -> some View {
        modifier(PanelSurface())
    }
}

/// A row of a menu the app draws on the Panel Material (the quality menu): a checkmark column, the
/// title; a soft fill under the pointer, as a menu highlights its row.
struct PanelMenuRow: View {
    var title: String
    var checked: Bool
    var action: () -> Void

    @Environment(\.palette) private var palette
    @Environment(\.look) private var look
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: Tokens.Space.s2) {
                Image(systemName: "checkmark")
                    .font(.system(size: 11, weight: .semibold))
                    .frame(width: 14)
                    .opacity(checked ? 1 : 0)
                    .accessibilityHidden(true)
                Text(title)
                    .lookFont(size: 13)
                    .lineLimit(1)
                Spacer(minLength: Tokens.Space.s4)
            }
            .foregroundStyle(palette[Tokens.Ink.ink90])
            .padding(.horizontal, Tokens.Space.s2)
            .frame(minHeight: 28)
            .background(RoundedRectangle(cornerRadius: look.radius(Tokens.Radius.rMd), style: .continuous)
                .fill(hovering ? palette[Tokens.Line.fillHover] : .clear))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
        .accessibilityAddTraits(checked ? [.isButton, .isSelected] : .isButton)
    }
}

extension View {
    /// The soft scroll edge under chrome on macOS 26 (ADR-0007); elsewhere the content fades out
    /// above the floating player instead (PlayerFadeMask).
    @ViewBuilder func softScrollEdges() -> some View {
        #if compiler(>=6.2)
        if #available(macOS 26.0, *) {
            self.scrollEdgeEffectStyle(.soft, for: .all)
        } else {
            self
        }
        #else
        self
        #endif
    }
}
