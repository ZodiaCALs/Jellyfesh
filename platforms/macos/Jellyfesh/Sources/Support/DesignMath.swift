// The v0.0.4 design pass's numbers (docs/design-controls.md, "v0.0.4: the controls as built"):
// the straight seek bar's geometry, the player bar's breakpoint, Now Playing's motion, the accent
// swatches and how the transparency setting picks a material; and Luminous (v0.0.6, docs/ui.md):
// the field's four glows and the floating player's geometry. Pure functions, so views only draw
// them and Tests/DesignTests.swift checks them (the same rules as the Windows and Android apps).

import Foundation

/// What the person is doing with the seek bar (or the volume line in its style).
enum SeekBarState: Equatable {
    /// Nothing: a thin line, no thumb.
    case rest
    /// Hovered or focused: the line thickens and the thumb shows.
    case hover
    /// Being dragged: the line thickens further and the times follow the thumb.
    case drag
}

/// The seek bar's keyboard steps.
enum SeekKey: Equatable {
    case back, forward, pageBack, pageForward, start, end
}

/// The straight seek bar: a line with round caps that thickens on hover and while dragging, a
/// 14 pt thumb on hover, focus and drag (Media Player), the track inset so the thumb stays inside;
/// the mini player's 2 pt progress line; the width from which the player bar replaces the capsule.
enum SeekGeometry {
    /// `player.scrubber-track`, `-hover`, `-drag` and `player.scrubber-thumb`.
    static let track: CGFloat = 4
    static let trackHover: CGFloat = 6
    static let trackDrag: CGFloat = 8
    static let thumb: CGFloat = 14
    /// `player.mini-progress`.
    static let miniProgress: CGFloat = 2
    /// The capsule's round ends (`r-full` on its `player.mini-height`), as on the web and in the
    /// other apps.
    static let capsuleRadius: CGFloat = Tokens.Player.miniHeight / 2
    /// `player.bar-height`.
    static let barHeight: CGFloat = 80
    /// Windows this wide and wider show the player bar instead of the capsule (as the web's viewport).
    static let playerBarMinWidth: CGFloat = 900
    /// Left and Right seek 5 s; Page Up and Page Down 30 s.
    static let smallStepUs: Int64 = 5_000_000
    static let largeStepUs: Int64 = 30_000_000

    static func thickness(_ state: SeekBarState) -> CGFloat {
        switch state {
        case .rest: return track
        case .hover: return trackHover
        case .drag: return trackDrag
        }
    }

    static func showsThumb(_ state: SeekBarState) -> Bool { state != .rest }

    /// Room at each end for the thumb.
    static var inset: CGFloat { thumb / 2 }

    static func trackLength(width: CGFloat) -> CGFloat { max(0, width - 2 * inset) }

    /// The fraction of the track at `x`, clamped to 0...1 and mirrored right to left.
    static func fraction(atX x: CGFloat, width: CGFloat, rightToLeft: Bool = false) -> Double {
        let length = trackLength(width: width)
        guard length > 0, !x.isNaN else { return 0 }
        let f = Double(min(max((x - inset) / length, 0), 1))
        return rightToLeft ? 1 - f : f
    }

    static func playedLength(fraction: Double, width: CGFloat) -> CGFloat {
        CGFloat(clamp01(fraction)) * trackLength(width: width)
    }

    /// The thumb's centre.
    static func thumbCentre(fraction: Double, width: CGFloat, rightToLeft: Bool = false) -> CGFloat {
        let played = playedLength(fraction: fraction, width: width)
        return rightToLeft ? width - inset - played : inset + played
    }

    /// Where a key moves the position (µs), within the track.
    static func keyTarget(_ key: SeekKey, positionUs: Int64, durationUs: Int64) -> Int64 {
        let target: Int64
        switch key {
        case .back: target = positionUs - smallStepUs
        case .forward: target = positionUs + smallStepUs
        case .pageBack: target = positionUs - largeStepUs
        case .pageForward: target = positionUs + largeStepUs
        case .start: target = 0
        case .end: target = durationUs
        }
        return min(max(target, 0), max(durationUs, 0))
    }

    /// The mini player's line runs along the capsule's bottom edge between its corners.
    static func miniTrackLength(width: CGFloat) -> CGFloat { max(0, width - 2 * capsuleRadius) }

    static func usesPlayerBar(width: CGFloat) -> Bool { width >= playerBarMinWidth }

    private static func clamp01(_ value: Double) -> Double { value.isNaN ? 0 : min(max(value, 0), 1) }
}

/// Where a lyric line is relative to the line being sung.
enum LyricLineRole: Equatable {
    /// Not yet sung: `lyrics.ink-inactive`.
    case upcoming
    /// Being sung: ink-90 at full size.
    case active
    /// Sung: ink-30.
    case sung
}

/// Now Playing's motion after Apple Music, as numbers SwiftUI animates.
enum NowPlayingMotion {
    /// `player.artwork-paused-scale`. Every lyric line keeps its size (ADR-0038: no inactive-line scale).
    static let artworkPausedScale: CGFloat = 0.88
    /// `lyrics.stagger` (Luminous: 40 ms): each following line starts this much after the one above.
    static let staggerMs = 40
    /// Lines further below the active one start together, so the cascade never drags.
    static let maxStaggeredLines = 8

    static func role(index: Int, active: Int?) -> LyricLineRole {
        guard let active else { return .upcoming }
        if index == active { return .active }
        return index < active ? .sung : .upcoming
    }

    /// The eased progress of a CSS cubic-bezier curve at time fraction `x`.
    static func ease(_ c: CubicBezier, _ x: Double) -> Double {
        if x <= 0 { return 0 }
        if x >= 1 { return 1 }
        func sample(_ p1: Double, _ p2: Double, _ t: Double) -> Double {
            let u = 1 - t
            return 3 * u * u * t * p1 + 3 * u * t * t * p2 + t * t * t
        }
        var lo = 0.0, hi = 1.0, t = x
        for _ in 0..<24 {
            t = (lo + hi) / 2
            if sample(Double(c.x1), Double(c.x2), t) < x { lo = t } else { hi = t }
        }
        return sample(Double(c.y1), Double(c.y2), t)
    }
}

/// Luminous's field (docs/ui.md, "Luminous"): four large aurora glows at the theme hue, as the
/// owner's mock-up draws them at `field.aurora-strength` 0.75 (Misty's field is about 0.45).
enum LuminousField {
    /// One glow: an ellipse at (`x`, `y`) in the field's unit square, `radius` across in the same
    /// units (so it stretches with the field), fading from its colour at `baseAlpha` to nothing
    /// at `fadeEnd` of the radius.
    struct Glow: Equatable {
        var color: ThemeColorKey
        var x: CGFloat
        var y: CGFloat
        var radius: CGFloat
        var baseAlpha: Double
        var fadeEnd: CGFloat

        /// The glow's alpha at an aurora strength: `baseAlpha` at the reference strength, within 0...1.
        func alpha(strength: Double) -> Double {
            guard strength.isFinite else { return baseAlpha }
            return min(max(baseAlpha * strength / LuminousField.referenceStrength, 0), 1)
        }
    }

    /// The strength the base alphas are drawn at (the token's value when the owner chose it).
    static let referenceStrength = 0.75

    /// Top start, bottom end, bottom start and a smaller one top end.
    static let glows: [Glow] = [
        Glow(color: Tokens.Field.aurora1, x: 0.04, y: 0, radius: 0.60, baseAlpha: 0.80, fadeEnd: 0.72),
        Glow(color: Tokens.Field.aurora2, x: 1, y: 0.96, radius: 0.61, baseAlpha: 0.72, fadeEnd: 0.72),
        Glow(color: Tokens.Field.aurora3, x: 0, y: 1, radius: 0.48, baseAlpha: 0.66, fadeEnd: 0.70),
        Glow(color: Tokens.Field.aurora1, x: 0.92, y: 0.04, radius: 0.39, baseAlpha: 0.46, fadeEnd: 0.70),
    ]
}

/// Luminous's floating player and Now Playing stage (docs/ui.md, "Luminous").
enum LuminousGeometry {
    /// The player bar: a floating Veil capsule (`r-2xl` corners) `player.bar-height` high.
    static let barRadius: CGFloat = 24
    /// The gap between the floating player and the window's edges.
    static let playerMargin: CGFloat = 16
    /// Content fades out over this height just above the floating player.
    static let fadeHeight: CGFloat = 48
    /// Now Playing's dock: one floating Veil capsule with every control.
    static let dockHeight: CGFloat = 80
    static let dockRadius: CGFloat = 40
    /// Now Playing's bar: its buttons in the middle of it, and how far down they end.
    static let stageBarHeight: CGFloat = 78
    static let stageBarClearance: CGFloat = (stageBarHeight + SegmentSize.bar.track) / 2
    /// Now Playing's artwork, the stage's hero.
    static let stageArtwork: CGFloat = 380

    /// The player at the bottom of the window for the look's style (ADR-0020).
    enum BottomPlayer: Equatable {
        /// The player bar (art, transport, seek bar, utilities).
        case bar
        /// The mini player: art, two lines and Play.
        case mini
        /// The mini player as a smaller capsule at the trailing corner.
        case floating
    }

    /// Bar is v0.0.6: the player bar in wide columns, the mini player in narrow ones. Compact is
    /// the mini player at every width; Floating, the smaller capsule.
    static func bottomPlayer(style: LookMiniPlayerStyle, wide: Bool) -> BottomPlayer {
        switch style {
        case .bar: return wide ? .bar : .mini
        case .compact: return .mini
        case .floating: return .floating
        }
    }

    /// How Now Playing arranges itself for the look's layout and the chosen pane (ADR-0020).
    enum NowPlayingArrangement: Equatable {
        /// The v0.0.6 stage: the artwork beside the pane.
        case stage
        /// A large cover with the line being sung below it.
        case cover
        /// The pane across the window, a small cover in the corner.
        case widePane
    }

    /// Stage is v0.0.6. Artwork shows the cover and the sung line in place of the Lyrics pane, and
    /// Queue and Info beside the cover as on the stage. Lyrics puts any pane across the window. In a
    /// narrow window (the phone layout, ADR-0023) the stage would leave the pane too little room:
    /// the pane goes across it with the small cover, except the Artwork layout's cover.
    static func nowPlayingArrangement(_ layout: LookNowPlayingLayout, panel: NowPlayingPanel,
                                      narrow: Bool = false) -> NowPlayingArrangement {
        let arrangement: NowPlayingArrangement
        switch layout {
        case .stage: arrangement = .stage
        case .artwork: arrangement = panel == .lyrics ? .cover : .stage
        case .lyrics: arrangement = .widePane
        }
        return narrow && arrangement == .stage ? .widePane : arrangement
    }

    /// Now Playing's margins, and the room between the artwork and the pane.
    struct StageSpaces: Equatable {
        var margin: CGFloat
        var between: CGFloat
    }

    static func stageSpaces(_ arrangement: NowPlayingArrangement, width: CGFloat) -> StageSpaces {
        let wide = width >= 1100
        switch arrangement {
        case .stage: return StageSpaces(margin: wide ? 96 : 40, between: wide ? 64 : 40)
        case .cover: return StageSpaces(margin: 40, between: 0)
        case .widePane: return StageSpaces(margin: wide ? 64 : 32, between: wide ? 48 : 32)
        }
    }

    /// The small cover in the corner, and the names under it.
    static let cornerCover: CGFloat = 140
    /// Under the dock.
    static let dockMargin: CGFloat = 28
    /// The top bar's ends from the window's.
    static let stageBarMargin: CGFloat = 28

    /// Where the lyrics' menu stands over Now Playing, and how high it may be (ADR-0059).
    struct LookMenuPlace: Equatable {
        var x: CGFloat
        /// Its upper edge, or its lower one where it stands `low`.
        var y: CGFloat
        var width: CGFloat
        var most: CGFloat
        /// On the dock instead of under the top bar.
        var low = false
    }

    static let lookMenuWidth: CGFloat = 320
    /// The least of the lyrics that stays in sight beside the menu.
    static let lookMenuBeside: CGFloat = 260

    /// Beside the lyrics, which follow what is chosen there: before them, over the artwork and from its edge on, so that
    /// no strip of it is left beside the menu; where that has no room, under its button, over the ends of their lines. Where that would leave too little of them, in a narrow window, it
    /// stands on the dock, under the line being sung.
    static func lookMenu(_ arrangement: NowPlayingArrangement, width: CGFloat, height: CGFloat) -> LookMenuPlace {
        let floor = height - dockMargin - dockHeight - Tokens.Space.s3
        let room = max(0, floor - stageBarHeight)
        let atButton = width - stageBarMargin - lookMenuWidth
        guard arrangement != .cover else {
            // The line being sung is at the foot of the page.
            return LookMenuPlace(x: atButton, y: stageBarHeight, width: lookMenuWidth, most: max(0, room - 120))
        }
        let spaces = stageSpaces(arrangement, width: width)
        let cover = arrangement == .stage ? stageArtworkSide(width: width, height: height) : cornerCover
        let lyrics = spaces.margin + cover + spaces.between
        let before = lyrics - Tokens.Space.s5 - lookMenuWidth
        if before >= Tokens.Space.s4 {
            let x = min(before, spaces.margin)
            return LookMenuPlace(x: x, y: stageBarHeight, width: lyrics - Tokens.Space.s5 - x, most: room)
        }
        if atButton - lyrics >= lookMenuBeside {
            return LookMenuPlace(x: atButton, y: stageBarHeight, width: lookMenuWidth, most: room)
        }
        let wide = min(420, width - 2 * Tokens.Space.s4)
        return LookMenuPlace(x: ((width - wide) / 2).rounded(), y: floor, width: wide, most: (room * 0.46).rounded(), low: true)
    }

    /// The cover in the Artwork layout: up to 520 pt, as the window allows (the top bar, the dock,
    /// the title and the sung line take about 420 pt of the height), never under 180.
    static func coverArtworkSide(width: CGFloat, height: CGFloat) -> CGFloat {
        let side = min(520, width * 0.5, height - 420)
        guard side.isFinite else { return 380 }
        return max(side, 180).rounded()
    }

    /// The height the floating player takes at the bottom of the content, its margin included;
    /// 0 without a player.
    static func playerZone(hasPlayer: Bool, wide: Bool) -> CGFloat {
        guard hasPlayer else { return 0 }
        return (wide ? SeekGeometry.barHeight : Tokens.Player.miniHeight) + playerMargin
    }

    /// Where the middle part of a bar begins, between a part at each end: in the bar's middle while
    /// it fits there, else as near to it as leaves `spacing` to both ends. Where it does not fit at
    /// all, it runs as far over the one end as over the other.
    static func barMiddle(width: CGFloat, leading: CGFloat, middle: CGFloat, trailing: CGFloat,
                          spacing: CGFloat) -> CGFloat {
        let first = leading + spacing
        let last = width - trailing - spacing - middle
        guard first <= last else { return (first + last) / 2 }
        return min(max((width - middle) / 2, first), last)
    }

    /// The artwork on the stage: 380 pt, smaller when the window leaves less room (the top bar, the
    /// dock and the title under the artwork take about 370 pt of the height).
    static func stageArtworkSide(width: CGFloat, height: CGFloat) -> CGFloat {
        let byWidth = width * 0.34
        let byHeight = height - 370
        let side = min(stageArtwork, byWidth, byHeight)
        guard side.isFinite else { return stageArtwork }
        return max(side, 180).rounded()
    }
}

/// OKLCH to 8-bit sRGB as jf_palette converts (CSS Color 4 matrices, channels clipped, rounded
/// as floor(v·255 + 0.5)), so a swatch shows the accent the core resolves for its hue.
enum Oklch {
    private static let oklabToLms: [[Double]] = [
        [1.0, 0.3963377773761749, 0.2158037573099136],
        [1.0, -0.1055613458156586, -0.0638541728258133],
        [1.0, -0.0894841775298119, -1.2914855480194092],
    ]
    private static let lmsToXyz: [[Double]] = [
        [1.2268798758459243, -0.5578149944602171, 0.2813910456659647],
        [-0.0405757452148008, 1.112286803280317, -0.0717110580655164],
        [-0.0763729366746601, -0.4214933324022432, 1.5869240198367816],
    ]
    private static let xyzToLinearSrgb: [[Double]] = [
        [12831.0 / 3959.0, -329.0 / 214.0, -1974.0 / 3959.0],
        [-851781.0 / 878810.0, 1648619.0 / 878810.0, 36519.0 / 878810.0],
        [705.0 / 12673.0, -2585.0 / 12673.0, 705.0 / 667.0],
    ]

    /// oklch(l c hue), opaque, as 0xRRGGBBAA (the core's colour format).
    static func rgba(l: Double, c: Double, hue: Double) -> UInt32 {
        let h = hue * .pi / 180
        let lms = multiply(oklabToLms, [l, c * cos(h), c * sin(h)]).map { $0 * $0 * $0 }
        let rgb = multiply(xyzToLinearSrgb, multiply(lmsToXyz, lms)).map { quantize(encode($0)) }
        return (rgb[0] << 24) | (rgb[1] << 16) | (rgb[2] << 8) | 0xFF
    }

    private static func multiply(_ m: [[Double]], _ v: [Double]) -> [Double] {
        m.map { row in row[0] * v[0] + row[1] * v[1] + row[2] * v[2] }
    }

    private static func encode(_ v: Double) -> Double {
        let a = abs(v)
        let encoded = a > 0.0031308 ? 1.055 * pow(a, 1 / 2.4) - 0.055 : 12.92 * a
        return min(max(v < 0 ? -encoded : encoded, 0), 1)
    }

    private static func quantize(_ v: Double) -> UInt32 { UInt32((min(max(v, 0), 1) * 255 + 0.5).rounded(.down)) }
}

/// Preferences → Appearance → Accent colour: follow the artwork, ten swatches or a custom hue.
enum AccentChoices {
    /// The swatches' hues in the order shown: Misty blue first, then round the wheel.
    static let swatchHues: [Float] = [250, 210, 180, 150, 120, 60, 30, 0, 330, 290]

    /// The swatches' names in `swatchHues` order, as every app names them (docs/ui.md: the last
    /// one is Violet).
    static var swatchNames: [String] {
        [
            String(localized: "Blue"), String(localized: "Cyan"), String(localized: "Teal"),
            String(localized: "Green"), String(localized: "Olive"), String(localized: "Orange"),
            String(localized: "Red"), String(localized: "Rose"), String(localized: "Magenta"),
            String(localized: "Violet"),
        ]
    }

    /// A hue in degrees, normalised to 0..<360 (NaN counts as Misty's 250).
    static func normalize(_ hue: Float) -> Float {
        guard hue.isFinite else { return 250 }
        let h = hue.truncatingRemainder(dividingBy: 360)
        let positive = h < 0 ? h + 360 : h
        return positive >= 360 ? 0 : positive
    }

    /// The chosen swatch, or nil for the artwork's hue or a custom one.
    static func swatchIndex(_ source: HueSourceOption) -> Int? {
        guard case .fixed(let fixed) = source else { return nil }
        let hue = normalize(fixed)
        return swatchHues.firstIndex { swatch in
            let d = abs(hue - swatch)
            return min(d, 360 - d) < 0.5
        }
    }

    /// The accent at `hue`: oklch(0.46 0.15 h) light, oklch(0.78 0.12 h) dark.
    static func accent(hue: Float, dark: Bool) -> UInt32 {
        let h = Double(normalize(hue))
        return dark ? Oklch.rgba(l: 0.78, c: 0.12, hue: h) : Oklch.rgba(l: 0.46, c: 0.15, hue: h)
    }

    /// The custom hue slider's track: the accent every 30° (13 stops, red at both ends).
    static func hueTrack(dark: Bool) -> [UInt32] {
        (0...12).map { accent(hue: Float($0 * 30 % 360), dark: dark) }
    }
}

/// How the transparency setting (0 solid … 1 clearest) dresses a glass grade on macOS, whose
/// materials have no alpha: the nearest material thickness, plus the tint's alpha from the shared
/// glass-alpha port (`GlassTransparency`). At 0 % the glass is solid Cloud.
enum GlassLook {
    /// The system materials from thinnest to thickest.
    enum Thickness: Int, CaseIterable, Equatable {
        case ultraThin, thin, regular, thick, ultraThick
    }

    /// The material for a grade whose usual one is `base`, or nil for solid Cloud. A glass style
    /// (ADR-0039) moves it `styleShift` steps thicker (+) or thinner (−) as well: system materials
    /// have their own blur, so the style's thickness stands for its blur.
    static func thickness(base: Thickness, transparency: Double, styleShift: Int = 0) -> Thickness? {
        let t = transparency.isFinite ? min(max(transparency, 0), 1) : 0.5
        if t <= 0.001 { return nil }
        let shift = (t < 0.25 ? 1 : (t >= 0.75 ? -1 : 0)) + styleShift
        let index = min(max(base.rawValue + shift, 0), Thickness.allCases.count - 1)
        return Thickness(rawValue: index)
    }

    /// A grade's tint alpha in a glass style, before the Transparency setting: the token's × the
    /// style's, at most opaque; NaN reads as clear (`jf_palette::styled_alpha`).
    static func styledAlpha(_ tokenAlpha: Double, recipe: GlassStyleRecipe) -> Double {
        let alpha = tokenAlpha.isFinite ? min(max(tokenAlpha, 0), 1) : 0
        let styled = alpha * (recipe.alpha.isFinite ? max(recipe.alpha, 0) : 1)
        return min(max(styled, 0), 1)
    }
}

/// The Fluid backdrop's motion as Core Animation animations (ADR-0039). The core gives each glow
/// its path (`FluidGlowSpec`): `dx = travelX · cos(2π·t/P + phaseX)`, `dy = travelY · sin(4π·t/P +
/// phaseY)` and a scale of `1 + pulse · sin(2π·t/P + phaseY)`. An animation from +A to −A over half
/// a cycle that reverses, with sine easing, draws `A · cos(2π·u / cycle)`; a time offset starts it
/// at the glow's phase. So each glow takes three (across, up and down, and its scale), which the
/// render server runs: nothing is computed per frame in the app (as Jellyfesh Web's src/lib/fluid.ts).
enum FluidTiming {
    /// The sine easing the animations take (`cubic-bezier(0.37, 0, 0.63, 1)`, ease-in-out sine).
    static let sineEasing: (Float, Float, Float, Float) = (0.37, 0, 0.63, 1)

    /// The core's stops (`jf_palette::FLUID_STOPS`): each glow's colour alpha × the share, out to
    /// its edge, soft enough that no blur is needed.
    static let stops: [(offset: Double, alpha: Double)] = [(0, 1), (0.35, 0.78), (0.7, 0.26), (1, 0)]

    /// One animation of a glow: from +amplitude to −amplitude and back, `duration` seconds each
    /// way, started `offset` seconds in.
    struct Wave: Equatable {
        var amplitude: Double
        var duration: Double
        var offset: Double
    }

    /// Across (shares of the longer side), up and down (the same), and the scale's change.
    static func waves(_ glow: FluidGlowSpec) -> (across: Wave, upDown: Wave, scale: Wave) {
        let period = Double(max(glow.periodMs, 1)) / 1000
        let turn = 2 * Double.pi
        func frac(_ x: Double) -> Double { x.isFinite ? x - x.rounded(.down) : 0 }
        // A sine is a cosine a quarter turn later.
        let sine = frac((glow.phaseY - Double.pi / 2) / turn)
        return (
            Wave(amplitude: glow.travelX, duration: period / 2, offset: frac(glow.phaseX / turn) * period),
            Wave(amplitude: glow.travelY, duration: period / 4, offset: sine * period / 2),
            Wave(amplitude: glow.pulse, duration: period / 2, offset: sine * period)
        )
    }

    /// Where the animations put a wave `t` seconds in: `A · cos(2π·(t + offset) / cycle)`, the
    /// cycle twice the duration (the tests check it against the core's formula).
    static func value(_ wave: Wave, at t: Double) -> Double {
        let cycle = max(wave.duration * 2, .ulpOfOne)
        return wave.amplitude * cos(2 * Double.pi * (t + wave.offset) / cycle)
    }
}
