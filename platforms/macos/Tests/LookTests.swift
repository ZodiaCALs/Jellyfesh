// The look's rules (Design/Look.swift): Luminous draws as v0.0.6, a customized look scales and
// colours within its ranges, and the sidebar's and Home's places keep their order, once each.

import SwiftUI
import XCTest
@testable import Jellyfesh

final class LookStyleTests: XCTestCase {
    private let palette = Palette(colors: ["ink.ink-90": 0x1020_30FF, "accent.accent-text": 0x4050_60FF],
                                  isDark: false)

    /// Colours compare as what they draw.
    private func resolved(_ color: Color) -> Color.Resolved {
        color.resolve(in: EnvironmentValues())
    }

    private func customized(_ change: (inout LookState) -> Void) -> LookStyle {
        var state = LookState.luminous
        state.customized = true
        change(&state)
        return LookStyle(state: state)
    }

    func testLuminousDrawsAsBefore() {
        let look = LookStyle.luminous
        XCTAssertFalse(look.customized)
        XCTAssertEqual(look.cornerScale, 1)
        XCTAssertEqual(look.radius(24), 24)
        XCTAssertEqual(look.glass, 1)
        XCTAssertEqual(look.transparency(setting: 0.5), 0.5, accuracy: 1e-9)
        XCTAssertEqual(look.aurora, Tokens.Field.auroraStrength, accuracy: 1e-9)
        XCTAssertEqual(look.fontDesign, .default)
        XCTAssertEqual(look.textScale, 1)
        XCTAssertEqual(look.size(13), 13)
        XCTAssertEqual(look.densityScale, 1)
        XCTAssertEqual(look.lyricsWeight, .bold)
        XCTAssertEqual(resolved(look.sungInk(palette)), resolved(Color(rgba: 0x1020_30FF)))
        XCTAssertFalse(look.vinyl)
        XCTAssertEqual(look.sidebar, LookPlace.allCases)
        XCTAssertEqual(look.home, [.summary, .recentlyAdded, .recentlyPlayed, .mostPlayed])
    }

    func testAnUncustomizedLookKeepsLuminousWhateverItsValues() {
        // The core resolves every value; while not customized the shell still draws Luminous.
        var state = LookState.luminous
        state.cornerScale = 2
        state.glass = 0
        state.aurora = 0.1
        state.typeface = .serif
        state.textScale = 1.3
        state.density = .roomy
        state.sidebar = [.songs]
        state.home = [.favourites]
        let look = LookStyle(state: state)
        XCTAssertEqual(look.cornerScale, 1)
        XCTAssertEqual(look.glass, 1)
        XCTAssertEqual(look.fontDesign, .default)
        XCTAssertEqual(look.textScale, 1)
        XCTAssertEqual(look.densityScale, 1)
        XCTAssertEqual(look.sidebar, LookPlace.allCases)
        XCTAssertEqual(look.home, [.summary, .recentlyAdded, .recentlyPlayed, .mostPlayed])
        XCTAssertEqual(look.aurora, Tokens.Field.auroraStrength, accuracy: 1e-9)
    }

    /// From v0.2.0 the lyrics' look is a setting of the app (ADR-0059), which the core resolves into the look:
    /// it holds without an appearance plugin.
    func testTheLyricsOwnLookNeedsNoAppearancePlugin() {
        var state = LookState.luminous
        state.lyricsWeight = .regular
        state.lyricsHighlight = .accent
        state.lyricsTypeface = .serif
        let look = LookStyle(state: state)
        XCTAssertEqual(look.lyricsWeight, .regular)
        XCTAssertEqual(resolved(look.sungInk(palette)), resolved(Color(rgba: 0x4050_60FF)))
        XCTAssertEqual(look.lyricsFace(size: 40, weight: .bold), .system(size: 40, weight: .bold, design: .serif))
        XCTAssertEqual(look.face(size: 40, weight: .bold), .system(size: 40, weight: .bold, design: .default), "the app's stays")

        // A family this Mac lacks: the typeface stands in for it. One it has is taken.
        state.lyricsFontFamily = "No Such Family 7"
        XCTAssertEqual(LookStyle(state: state).lyricsFace(size: 20, weight: .medium),
                       .system(size: 20, weight: .medium, design: .serif))
        state.lyricsFontFamily = " Menlo "
        XCTAssertNotEqual(LookStyle(state: state).lyricsFace(size: 20, weight: .medium),
                          .system(size: 20, weight: .medium, design: .serif))
    }

    func testTheVinylRecordNeedsProButNoAppearancePlugin() {
        // ADR-0038 §4: the core sets `vinyl` only while Pro is active, with or without a plugin.
        var state = LookState.luminous
        state.vinyl = true
        XCTAssertTrue(LookStyle(state: state).vinyl)
        XCTAssertFalse(LookStyle(state: .luminous).vinyl)
    }

    func testACustomizedLookScalesWithinItsRanges() {
        let look = customized {
            $0.cornerScale = 1.5
            $0.glass = 0.4
            $0.aurora = 0.2
            $0.textScale = 1.2
            $0.density = .compact
        }
        XCTAssertEqual(look.radius(24), 36, accuracy: 1e-9)
        XCTAssertEqual(look.transparency(setting: 0.5), 0.2, accuracy: 1e-6)
        XCTAssertEqual(look.aurora, 0.2, accuracy: 1e-6)
        XCTAssertEqual(look.size(10), 12, accuracy: 1e-5)
        XCTAssertEqual(look.spacing(10), 8, accuracy: 1e-9)

        let wild = customized {
            $0.cornerScale = 9
            $0.glass = -1
            $0.textScale = .nan
            $0.aurora = .infinity
        }
        XCTAssertEqual(wild.cornerScale, 2)
        XCTAssertEqual(wild.glass, 0)
        XCTAssertEqual(wild.transparency(setting: 1), 0, "no glass is solid whatever the setting")
        XCTAssertEqual(wild.textScale, 1)
        XCTAssertEqual(wild.aurora, Tokens.Field.auroraStrength, accuracy: 1e-6)
        XCTAssertEqual(customized { $0.density = .roomy }.densityScale, 1.2, accuracy: 1e-9)
    }

    func testTheTypefaceIsThePlatformsOwnFace() {
        XCTAssertEqual(customized { $0.typeface = .system }.fontDesign, .default)
        XCTAssertEqual(customized { $0.typeface = .rounded }.fontDesign, .rounded)
        XCTAssertEqual(customized { $0.typeface = .serif }.fontDesign, .serif)
        XCTAssertEqual(customized { $0.typeface = .mono }.fontDesign, .monospaced)
    }

    func testTheLyricsStyle() {
        XCTAssertEqual(customized { $0.lyricsWeight = .medium }.lyricsWeight, .medium)
        XCTAssertEqual(customized { $0.lyricsWeight = .heavy }.lyricsWeight, .heavy)
        XCTAssertEqual(resolved(customized { $0.lyricsHighlight = .artwork }.sungInk(palette)),
                       resolved(Color(rgba: 0x1020_30FF)))
        XCTAssertEqual(resolved(customized { $0.lyricsHighlight = .accent }.sungInk(palette)),
                       resolved(Color(rgba: 0x4050_60FF)))
        XCTAssertEqual(resolved(customized { $0.lyricsHighlight = .custom(rgb: 0xFF8800) }.sungInk(palette)),
                       resolved(Color(rgba: 0xFF88_00FF)))
    }

    func testPlacesShowOnceInTheirOrder() {
        let look = customized {
            $0.sidebar = [.songs, .home, .songs, .sources]
            $0.home = [.mostPlayed, .summary, .mostPlayed]
        }
        XCTAssertEqual(look.sidebar, [.songs, .home, .sources])
        XCTAssertEqual(look.home, [.mostPlayed, .summary])
        // Without one of the library's places the sidebar would be empty of music: Luminous's.
        XCTAssertEqual(customized { $0.sidebar = [.search] }.sidebar, LookPlace.allCases)
    }

    func testThePanelListsTheLooksPlacesInItsOrder() {
        XCTAssertEqual(SidebarItem.panelEntries(for: .luminous), [
            .place(.home), .place(.forYou), .place(.albums), .place(.artists), .place(.songs), .place(.playlists),
            .place(.favorites), .place(.downloads), .separator, .place(.search), .place(.sources),
        ])
        // A customized look lists its places without the line; Downloads follows its library places
        // and For You follows Home (or leads, without it).
        XCTAssertEqual(SidebarItem.panelEntries(for: customized { $0.sidebar = [.sources, .songs, .home] }),
                       [.place(.sources), .place(.songs), .place(.home), .place(.forYou), .place(.downloads)])
        XCTAssertEqual(SidebarItem.panelEntries(for: customized { $0.sidebar = [.albums, .search] }),
                       [.place(.forYou), .place(.albums), .place(.downloads), .place(.search)])
    }

    func testThePhoneTabsFollowTheLook() {
        XCTAssertEqual(PhoneTab.tabs(for: .luminous), [.home, .library, .search, .sources, .settings])
        XCTAssertEqual(PhoneTab.tabs(for: customized { $0.sidebar = [.search, .songs, .albums, .home] }),
                       [.search, .library, .home, .settings], "the library's places are one tab; Settings last")
    }

    func testTheLayoutStaysLuminousUntilCustomized() {
        var state = LookState.luminous
        state.nowPlaying = .lyrics
        state.miniPlayer = .floating
        XCTAssertEqual(LookStyle(state: state).nowPlaying, .stage)
        XCTAssertEqual(LookStyle(state: state).miniPlayer, .bar)
        XCTAssertEqual(customized { $0.nowPlaying = .lyrics }.nowPlaying, .lyrics)
        XCTAssertEqual(customized { $0.miniPlayer = .compact }.miniPlayer, .compact)
    }

    func testThePlayerAtTheBottom() {
        XCTAssertEqual(LuminousGeometry.bottomPlayer(style: .bar, wide: true), .bar)
        XCTAssertEqual(LuminousGeometry.bottomPlayer(style: .bar, wide: false), .mini)
        XCTAssertEqual(LuminousGeometry.bottomPlayer(style: .compact, wide: true), .mini)
        XCTAssertEqual(LuminousGeometry.bottomPlayer(style: .floating, wide: true), .floating)
        XCTAssertEqual(LuminousGeometry.bottomPlayer(style: .floating, wide: false), .floating)
    }

    func testNowPlayingsLayouts() {
        for panel in NowPlayingPanel.allCases {
            XCTAssertEqual(LuminousGeometry.nowPlayingArrangement(.stage, panel: panel), .stage)
            XCTAssertEqual(LuminousGeometry.nowPlayingArrangement(.lyrics, panel: panel), .widePane)
        }
        XCTAssertEqual(LuminousGeometry.nowPlayingArrangement(.artwork, panel: .lyrics), .cover)
        XCTAssertEqual(LuminousGeometry.nowPlayingArrangement(.artwork, panel: .queue), .stage)
        XCTAssertEqual(LuminousGeometry.nowPlayingArrangement(.artwork, panel: .info), .stage)
        // The phone layout: the pane goes across the window, except the Artwork layout's cover.
        XCTAssertEqual(LuminousGeometry.nowPlayingArrangement(.stage, panel: .lyrics, narrow: true), .widePane)
        XCTAssertEqual(LuminousGeometry.nowPlayingArrangement(.artwork, panel: .queue, narrow: true), .widePane)
        XCTAssertEqual(LuminousGeometry.nowPlayingArrangement(.artwork, panel: .lyrics, narrow: true), .cover)
        XCTAssertEqual(LuminousGeometry.coverArtworkSide(width: 1600, height: 1000), 520)
        XCTAssertEqual(LuminousGeometry.coverArtworkSide(width: 1180, height: 760), 340)
        XCTAssertEqual(LuminousGeometry.coverArtworkSide(width: 300, height: 300), 180, "never smaller than 180")
    }
}

/// Customize looks (ADR-0039): glass styles on the system's materials, the Fluid backdrop's motion
/// as Core Animation draws it, and the interface font's choices.
final class CustomizeLooksTests: XCTestCase {
    private func recipe(_ thickness: Int, alpha: Double = 1, tint: String? = nil) -> GlassStyleRecipe {
        GlassStyleRecipe(alpha: alpha, blur: 1, saturation: 1.75, tint: tint, thickness: thickness)
    }

    func testAGlassStyleMovesTheMaterialAndScalesTheTint() {
        // Standard draws as before: Mist is Thin at the default transparency.
        XCTAssertEqual(GlassLook.thickness(base: .thin, transparency: 0.5, styleShift: 0), .thin)
        XCTAssertEqual(GlassLook.thickness(base: .thin, transparency: 0.5, styleShift: -1), .ultraThin, "Clear")
        XCTAssertEqual(GlassLook.thickness(base: .regular, transparency: 0.5, styleShift: 2), .ultraThick, "Milky")
        XCTAssertEqual(GlassLook.thickness(base: .regular, transparency: 0.1, styleShift: 2), .ultraThick,
                       "within the materials there are")
        XCTAssertNil(GlassLook.thickness(base: .thin, transparency: 0, styleShift: -1), "solid stays solid")
        XCTAssertEqual(GlassLook.styledAlpha(0.42, recipe: .standard), 0.42, accuracy: 1e-9)
        XCTAssertEqual(GlassLook.styledAlpha(0.42, recipe: recipe(-1, alpha: 0.55)), 0.231, accuracy: 1e-9)
        XCTAssertEqual(GlassLook.styledAlpha(0.8, recipe: recipe(2, alpha: 1.45)), 1, "at most opaque")
        XCTAssertEqual(GlassLook.styledAlpha(.nan, recipe: .standard), 0)
    }

    func testTheGlassTintsWithTheStylesColour() {
        let palette = Palette(colors: ["glass.tint-mist": 0x1122_336B, "glass-styles.smoke": 0x8F93_97FF], isDark: false)
        let resolve = { (color: Color) in color.resolve(in: EnvironmentValues()) }
        let smoked = GlassLevel.mist.tintColor(palette, transparency: 0.5, recipe: recipe(0, alpha: 1.1, tint: "glass-styles.smoke"))
        let expected = palette.color(ThemeColorKey("glass-styles.smoke"),
                                     alpha: GlassTransparency.alpha(GlassLook.styledAlpha(Double(0x6B) / 255,
                                                                                         recipe: recipe(0, alpha: 1.1)),
                                                                    transparency: 0.5))
        XCTAssertEqual(resolve(smoked), resolve(expected))
    }

    private let glow = FluidGlowSpec(color: 1, x: 0.2, y: 0.22, radius: 0.62, periodMs: 28_000, travelX: 0.11,
                                     travelY: 0.0825, pulse: 0.06, phaseX: 2.1, phaseY: 5.1)

    func testTheAnimationsFollowTheCoresPath() {
        let waves = FluidTiming.waves(glow)
        XCTAssertEqual(waves.across.duration, 14, accuracy: 1e-9)
        XCTAssertEqual(waves.upDown.duration, 7, accuracy: 1e-9)
        let period = 28.0
        for step in 0..<40 {
            let t = Double(step) * 1.37
            let dx = glow.travelX * cos(2 * .pi * t / period + glow.phaseX)
            let dy = glow.travelY * sin(4 * .pi * t / period + glow.phaseY)
            let scale = 1 + glow.pulse * sin(2 * .pi * t / period + glow.phaseY)
            XCTAssertEqual(FluidTiming.value(waves.across, at: t), dx, accuracy: 1e-9)
            XCTAssertEqual(FluidTiming.value(waves.upDown, at: t), dy, accuracy: 1e-9)
            XCTAssertEqual(1 + FluidTiming.value(waves.scale, at: t), scale, accuracy: 1e-9)
        }
    }

    func testFluidShowsOnlyWhileTheCoreDrawsIt() {
        var state = LookState.luminous
        XCTAssertEqual(LookStyle(state: state).backdrop(setting: .misty), .misty, "other backdrops show at once")
        XCTAssertEqual(LookStyle(state: state).backdrop(setting: .fluid), .artwork, "Pro off: Artwork in its place")
        state.backdrop = .fluid
        state.fluid = FluidBackdropSpec(motion: .calm, glows: [glow])
        XCTAssertEqual(LookStyle(state: state).backdrop(setting: .fluid), .fluid)
        XCTAssertEqual(LookStyle(state: state).glassRecipe, .standard)
    }

    func testTheFontFamilyFollowsTheCustomizedLook() {
        var state = LookState.luminous
        state.fontFamily = "Avenir Next"
        XCTAssertNil(LookStyle(state: state).fontFamily, "an uncustomized look keeps the system's font")
        state.customized = true
        XCTAssertEqual(LookStyle(state: state).fontFamily, "Avenir Next")
        state.fontFamily = "  "
        XCTAssertNil(LookStyle(state: state).fontFamily)
    }

    func testInstalledFontsComeFromCoreText() {
        // Every Mac has Helvetica; a family it lacks gives no font, and the look draws the system's.
        XCTAssertTrue(InstalledFonts.families().contains("Helvetica"))
        XCTAssertNotNil(InstalledFonts.font(family: "Helvetica", size: 13, weight: .bold))
        XCTAssertNil(InstalledFonts.font(family: "No Such Family Jellyfesh", size: 13, weight: .regular))
        XCTAssertEqual(InstalledFonts.coreTextWeight(.regular), 0)
        XCTAssertEqual(InstalledFonts.coreTextWeight(.bold), 0.4)
    }

    func testTheFontPickersChoices() {
        let installed = ["Zapfino", ".SF NS", "avenir next", "Avenir Next", "Helvetica", "", "Serif"]
        XCTAssertEqual(FontChoices.families(installed: installed, presets: ["system", "serif"]),
                       ["avenir next", "Helvetica", "Zapfino"],
                       "each once, without hidden ones or the presets, sorted")
        XCTAssertEqual(FontChoices.families(installed: installed, query: "AVÉN"), ["avenir next"])
        let presets = [SchemaField.Choice(value: .string("system"), label: "System"),
                       SchemaField.Choice(value: .string("mono"), label: "Monospaced")]
        XCTAssertEqual(FontChoices.presets(presets, query: "mono").map(\.label), ["Monospaced"])
        XCTAssertEqual(FontChoices.title(of: "mono", presets: presets), "Monospaced")
        XCTAssertEqual(FontChoices.title(of: "Helvetica", presets: presets), "Helvetica")
        XCTAssertFalse(FontChoices.isMissing("mono", presets: presets, installed: []))
        XCTAssertFalse(FontChoices.isMissing("helvetica", presets: presets, installed: installed))
        XCTAssertTrue(FontChoices.isMissing("Comic Neue", presets: presets, installed: installed))
    }

    func testAFontSettingIsAPicker() throws {
        let fields = try SchemaForm.fields(schemaJSON: """
        { "type": "object", "properties": { "typeface": { "type": "string", "format": "font",
          "oneOf": [ { "const": "system", "title": "System" }, { "const": "mono", "title": "Monospaced" } ] } } }
        """)
        XCTAssertEqual(fields.first?.kind, .font(presets: [SchemaField.Choice(value: .string("system"), label: "System"),
                                                           SchemaField.Choice(value: .string("mono"), label: "Monospaced")]))
    }
}
