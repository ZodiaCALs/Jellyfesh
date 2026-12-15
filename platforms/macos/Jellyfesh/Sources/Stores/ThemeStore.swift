// The theme the core resolves from the artwork hue (Misty PLT-03): every colour for light and dark
// appearance, the baked Now Playing backdrops and the Fluid backdrop's colours (ADR-0039). Until
// the first snapshot the hue-250 theme is used. Theme colours crossfade on dur-4 with the Fluid
// curve; under reduced motion, a short fade.

import SwiftUI
import Observation

@MainActor
@Observable
final class ThemeStore {
    private(set) var theme: ThemeState?
    /// Set by the window from the system's Reduce Motion and the app's Reduce effects.
    @ObservationIgnored var reduceMotion = false

    func apply(_ value: ThemeState?) {
        guard value != theme else { return }
        withAnimation(reduceMotion ? Motion.shortFade : Motion.themeChange) {
            theme = value
        }
    }

    /// The colours of one appearance.
    func palette(dark: Bool) -> Palette {
        guard let theme else { return dark ? .fallbackDark : .fallbackLight }
        let colors = dark ? theme.dark.colors : theme.light.colors
        // A theme without colours (an older core) still draws with the fallback.
        guard !colors.isEmpty else { return dark ? .fallbackDark : .fallbackLight }
        return Palette(colors: colors, isDark: dark)
    }

    func palette(for scheme: ColorScheme) -> Palette {
        palette(dark: scheme == .dark)
    }

    /// The baked backdrop for an appearance: blurred artwork tone-mapped so the ink holds 4.5:1.
    func backdrop(dark: Bool) -> String? {
        dark ? theme?.backdropDark : theme?.backdropLight
    }

    /// The Blurred Cover for an appearance (ADR-0029): the cover itself, blurred and toned by the
    /// core, to scale up smoothly behind Now Playing.
    func blurredCover(dark: Bool) -> String? {
        dark ? theme?.blurredCoverDark : theme?.blurredCoverLight
    }

    /// The Fluid backdrop's four colours for an appearance (ADR-0039), 0xRRGGBBAA, the base first:
    /// the core's, or the field's sky and aurora from a core that has none.
    func fluid(dark: Bool) -> [UInt32] {
        let colors = (dark ? theme?.fluidDark : theme?.fluidLight) ?? []
        if colors.count >= 4 { return colors }
        let palette = self.palette(dark: dark)
        let keys = [Tokens.Field.sky, Tokens.Field.aurora1, Tokens.Field.aurora2, Tokens.Field.aurora3]
        return keys.map { palette.colors[$0.name] ?? 0x8080_80FF }
    }

    /// The hue the theme was resolved at.
    var hue: Float { theme?.hue ?? Float(Tokens.defaultHue) }
}
