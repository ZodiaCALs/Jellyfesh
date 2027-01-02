// The states the screenshots show beside the first list of ScreenshotTests.swift: the lyrics as they
// are sung (v0.1.2: a line in the middle of a word, a pause, the line under the pointer), the
// buttons of every settings section and page header, where the places are (ADR-0050), and the sheets
// of v0.1.2 as the system shows them. Each says how the app gets there from the library's Home; the
// test puts everything back after it.

import AppKit
import SwiftUI
@testable import Jellyfesh

/// What a picture is asked for that the app itself has no state for.
@MainActor
@Observable
final class SceneProps {
    /// The lyric line the pointer is over (a test has no pointer), and the page of the card it is over.
    var pointedLyric: Int?
    var pointedCover: Route?
    /// The language of the words.
    var locale = Locale(identifier: "en")
}

/// One state to picture.
@MainActor
struct ScreenshotScene {
    var name: String
    var size = CGSize(width: 1180, height: 760)
    var dark = false
    /// How far down the page is scrolled, in points.
    var scrolled: CGFloat = 0
    /// Also on macOS 26, in the app's own window, whose library is empty.
    var inOwnWindow = false
    /// A place, from the window's top left, at which diagnostics.txt lists the app's layers (WindowLayers.swift).
    var looksAt: CGPoint?
    var setUp: @MainActor (_ model: AppModel, _ sample: SampleLibrary, _ props: SceneProps) -> Void
    /// What happens once that has settled, as a pointer comes to a line that is there.
    var then: (@MainActor (_ props: SceneProps) -> Void)?

    static let all: [ScreenshotScene] = lyrics + lyricsLook + buttons + layouts + busySources + sheets

    // MARK: Lyrics

    private static func sing(_ name: String, _ lyrics: TimedLyrics, atMs: Int64, dark: Bool = false,
                             size: CGSize = CGSize(width: 1180, height: 760), pointed: Int? = nil, own: Bool = false,
                             settings: @escaping (inout AppSettings) -> Void = { _ in }) -> ScreenshotScene {
        ScreenshotScene(name: name, size: size, dark: dark, inOwnWindow: own) { model, sample, _ in
            model.handle([sample.settings {
                $0.showTranslation = true
                $0.showRomanization = true
                settings(&$0)
            }])
            model.handle(sample.playing(lyrics, atMs: atMs))
            model.router.showNowPlaying(true, panel: .lyrics)
        } then: { props in
            props.pointedLyric = pointed
        }
    }

    static let lyrics: [ScreenshotScene] = [
        // Half way through "remembers", in the second row of a wrapped line.
        sing("lyrics-word-light", SampleLibrary.sungLyrics, atMs: 6_930, own: true),
        sing("lyrics-word-dark", SampleLibrary.sungLyrics, atMs: 6_930, dark: true, own: true),
        // Between two lines: the line just sung stays, those before it stay dim.
        sing("lyrics-gap-light", SampleLibrary.sungLyrics, atMs: 9_500),
        // In a marked pause: the dots.
        sing("lyrics-dots-dark", SampleLibrary.sungLyrics, atMs: 15_000, dark: true),
        sing("lyrics-pointed-light", SampleLibrary.sungLyrics, atMs: 6_930, pointed: 2),
        sing("lyrics-pointed-dark", SampleLibrary.sungLyrics, atMs: 6_930, dark: true, pointed: 2),
        sing("lyrics-japanese-dark", SampleLibrary.sungInJapanese, atMs: 7_100, dark: true, own: true),
        sing("lyrics-centred-light", SampleLibrary.sungLyrics, atMs: 6_930) { $0.lyricsAlign = .center },
        sing("lyrics-large-light", SampleLibrary.sungLyrics, atMs: 6_930) { $0.lyricsScale = 1.2 },
        // Without Gradual Change: a sharp edge, and a shorter fade at the pane's ends.
        sing("lyrics-sharp-light", SampleLibrary.sungLyrics, atMs: 6_930) { $0.lyricsGradual = false },
        sing("lyrics-sharp-dark", SampleLibrary.sungLyrics, atMs: 6_930, dark: true) { $0.lyricsGradual = false },
    ]

    // MARK: Buttons

    private static func place(_ name: String, _ item: SidebarItem, size: CGSize = CGSize(width: 1180, height: 760),
                              dark: Bool = false, scrolled: CGFloat = 0, own: Bool = false, route: Route? = nil,
                              settings: ((inout AppSettings) -> Void)? = nil,
                              look: ((inout LookState) -> Void)? = nil) -> ScreenshotScene {
        ScreenshotScene(name: name, size: size, dark: dark, scrolled: scrolled, inOwnWindow: own) { model, sample, _ in
            if let settings { model.handle([sample.settings(settings)]) }
            if let look { model.handle([sample.look(look)]) }
            model.router.select(item)
            if let route { model.router.open(route) }
        }
    }

    private static func section(_ name: String, _ tab: SettingsTab, scrolled: CGFloat = 0, dark: Bool = false,
                                size: CGSize = CGSize(width: 1180, height: 760), own: Bool = false,
                                pro: ProState? = nil, looksAt: CGPoint? = nil) -> ScreenshotScene {
        ScreenshotScene(name: name, size: size, dark: dark, scrolled: scrolled, inOwnWindow: own,
                        looksAt: looksAt) { model, _, _ in
            if let pro { model.handle([.pro(pro)]) }
            if tab == .sources || tab == .extensions { model.handle([.sources(PluginGuideSample.sources)]) }
            model.settingsTab = tab
            model.router.select(.settings)
        }
    }

    static let buttons: [ScreenshotScene] = [
        // The thumbs of Home's layout and of Lyrics Alignment, whose round ends are not always in the picture.
        section("settings-appearance-2-light", .appearance, scrolled: 620, own: true,
                looksAt: CGPoint(x: 790, y: 547)),
        section("settings-lyrics-light", .appearance, scrolled: 1_240, own: true),
        section("settings-lyrics-dark", .appearance, scrolled: 1_400, dark: true),
        section("settings-appearance-3-light", .appearance, scrolled: 1_670, own: true,
                looksAt: CGPoint(x: 828, y: 398)),
        section("settings-mini-player-light", .appearance, scrolled: 2_170),
        section("settings-mini-player-2-dark", .appearance, scrolled: 2_540, dark: true, own: true),
        section("settings-appearance-narrow-light", .appearance, scrolled: 620, size: CGSize(width: 600, height: 760)),
        section("settings-lyrics-narrow-light", .appearance, scrolled: 1_500, size: CGSize(width: 600, height: 760)),
        section("settings-playback-light", .playback, own: true),
        section("settings-library-light", .library),
        section("settings-downloads-light", .downloads),
        section("settings-sources-dark", .sources, dark: true, own: true),
        // Between the card's edge and its words: its fill is not always in the picture either.
        section("settings-sources-2-light", .sources, scrolled: 400, looksAt: CGPoint(x: 290, y: 420)),
        section("settings-extensions-light", .extensions),
        customize("settings-customize-light", scrolled: 330),
        customize("settings-customize-2-dark", scrolled: 1_250, dark: true, own: true),
        section("settings-about-light", .about),
        // The last of the tabs, in a window too narrow for all of them.
        section("settings-about-narrow-light", .about, size: CGSize(width: 600, height: 760)),
        section("sign-in-this-device-settings-light", .extensions, pro: SignInSample.state()),
        section("sign-in-this-device-settings-dark", .extensions, dark: true, own: true,
                pro: SignInSample.state(needed: true)),
        models("settings-models-light", scrolled: 420),
        // Its lower rows: one whose download failed, and the one that is used as soon as it has come down.
        models("settings-models-dark", scrolled: 660, dark: true),
        models("settings-models-narrow-light", scrolled: 560, size: CGSize(width: 600, height: 760)),
        // Signed in to an account with Pro, and to one without that has a code beside it.
        section("settings-account-light", .extensions, pro: AccountSample.state()),
        section("settings-account-no-pro-dark", .extensions, dark: true, own: true, pro: AccountSample.withoutPro),
        section("settings-account-sign-in-light", .extensions, pro: AccountSample.state(nil)),
        // Another language chosen, and the section opened where Restart Now goes back to.
        ScreenshotScene(name: "settings-language-light") { model, _, _ in
            model.language.choose(.japanese)
            model.language.reveals = true
            model.settingsTab = .appearance
            model.router.select(.settings)
        },
        ScreenshotScene(name: "settings-proxy-dark", size: CGSize(width: 1180, height: 900), dark: true,
                        scrolled: 2_000) { model, sample, _ in
            model.handle([.sources(PluginGuideSample.sources), sample.settings {
                $0.proxy = ProxyOptions(mode: .custom, address: "my proxy", name: "ada", hasPassword: true)
            }])
            model.settingsTab = .sources
            model.router.select(.settings)
        },
        place("playlist-light", .playlists, route: .playlist(1)),
        place("sidebar-low-light", .home, size: CGSize(width: 1180, height: 628)),
        ScreenshotScene(name: "search-light") { model, sample, _ in
            model.router.select(.search)
            search("harbour", model, sample)
        },
    ]

    /// Settings › Extensions with Customize open, its settings from the plugin's own schema.
    private static func customize(_ name: String, scrolled: CGFloat, dark: Bool = false,
                                  own: Bool = false) -> ScreenshotScene {
        ScreenshotScene(name: name, dark: dark, scrolled: scrolled, inOwnWindow: own) { model, _, _ in
            var sources = PluginGuideSample.sources
            sources.plugins = sources.plugins.map { plugin in
                guard plugin.id == LookStore.customizeID else { return plugin }
                var customize = CustomizeSample.plugin
                customize.iconPath = plugin.iconPath
                return customize
            }
            model.handle([.sources(sources)])
            model.settingsTab = .extensions
            model.extensionsFocus = LookStore.customizeID
            model.router.select(.settings)
        }
    }

    /// Settings › Extensions with AI Lyrics open, at its On-Device Models.
    private static func models(_ name: String, scrolled: CGFloat, size: CGSize = CGSize(width: 1180, height: 760),
                               dark: Bool = false) -> ScreenshotScene {
        ScreenshotScene(name: name, size: size, dark: dark, scrolled: scrolled) { model, _, _ in
            model.handle([.sources(PluginGuideSample.sources), .aiLyrics(ModelSample.lyrics)])
            model.settingsTab = .extensions
            model.extensionsFocus = ModelSample.lyrics.plugin
            model.router.select(.settings)
        }
    }

    private static func search(_ words: String, _ model: AppModel, _ sample: SampleLibrary) {
        model.search.text = words
        model.search.search(words)
        if let request = model.search.request {
            model.handle(sample.results(of: words, request: request))
        }
    }

    // MARK: Layouts (ADR-0050)

    private static let bar: (inout AppSettings) -> Void = { $0.navigation = .topBar }
    private static let rail: (inout AppSettings) -> Void = { $0.navigation = .rail }
    private static let compact: (inout AppSettings) -> Void = { $0.homeLayout = .compact }
    private static let largeType: (inout LookState) -> Void = {
        $0.customized = true
        $0.textScale = 1.3
    }

    static let layouts: [ScreenshotScene] = [
        place("top-bar-light", .home, own: true, settings: bar),
        place("top-bar-dark", .albums, dark: true, own: true, settings: bar),
        place("top-bar-wide-light", .albums, size: CGSize(width: 1440, height: 760), settings: bar),
        place("top-bar-narrow-light", .songs, size: CGSize(width: 761, height: 700), settings: bar),
        place("top-bar-large-type-dark", .playlists, size: CGSize(width: 1440, height: 760), dark: true, settings: bar,
              look: largeType),
        ScreenshotScene(name: "top-bar-japanese-light", size: CGSize(width: 1440, height: 760)) { model, sample, props in
            props.locale = Locale(identifier: "ja")
            model.handle([sample.settings(bar)])
        },
        ScreenshotScene(name: "top-bar-search-light") { model, sample, _ in
            model.handle([sample.settings(bar)])
            model.router.openSearch()
            search("harbour", model, sample)
        },
        ScreenshotScene(name: "top-bar-settings-dark", dark: true, inOwnWindow: true) { model, sample, _ in
            model.handle([sample.settings(bar)])
            model.settingsTab = .appearance
            model.router.select(.settings)
        },
        ScreenshotScene(name: "top-bar-now-playing-light", inOwnWindow: true) { model, sample, _ in
            model.handle([sample.settings(bar)])
            model.router.showNowPlaying(true, panel: .lyrics)
        },
        place("rail-light", .home, own: true, settings: rail),
        place("rail-dark", .albums, dark: true, own: true, settings: rail),
        place("rail-low-light", .songs, size: CGSize(width: 1000, height: 628), settings: rail),
        place("home-compact-light", .home, settings: compact),
        place("home-compact-dark", .home, dark: true, settings: { compact(&$0); rail(&$0) }),
        place("home-compact-phone-light", .home, size: CGSize(width: 700, height: 760), settings: compact),
        place("home-compact-large-type-light", .home, size: CGSize(width: 1180, height: 760), settings: compact,
              look: largeType),
    ]

    // MARK: Busy sources

    static let busySources: [ScreenshotScene] = [
        ScreenshotScene(name: "busy-waiting-light", inOwnWindow: true) { model, _, _ in
            model.handle([.collectionLoading(BusySourceSheet.waiting)])
        },
        // Over Now Playing, whose bar is under it.
        ScreenshotScene(name: "busy-waiting-dark", dark: true) { model, _, _ in
            model.router.showNowPlaying(true, panel: .queue)
            model.handle([.collectionLoading(BusySourceSheet.waiting)])
        },
        // Under the top bar.
        ScreenshotScene(name: "busy-ended-early-light") { model, sample, _ in
            model.handle([sample.settings(bar), .collectionLoading(BusySourceSheet.endedEarly)])
        },
        // On the first cover: a picture from macOS 15 lacked the whole page.
        ScreenshotScene(name: "busy-ended-early-dark", dark: true, inOwnWindow: true,
                        looksAt: CGPoint(x: 340, y: 260)) { model, _, _ in
            model.handle([.collectionLoading(BusySourceSheet.endedEarly)])
        },
        // A source's page, which waited for a few seconds first.
        ScreenshotScene(name: "busy-page-light") { model, _, _ in
            model.handle([.sources(PluginGuideSample.sources)])
            model.router.open(.browse(plugin: "org.jellyfesh.jellyfin", node: nil, title: "Jellyfin"))
            Task { @MainActor in
                try? await Task.sleep(for: .milliseconds(700))
                guard let client = model.client as? FakeCoreClient,
                      let asked = client.sent.lastIndex(where: { if case .browse = $0 { true } else { false } })
                else { return }
                // A command's number is its place among those sent.
                model.handle([.browsePage(BrowseBatch(request: CommandID(asked + 1), plugin: "org.jellyfesh.jellyfin",
                                                      node: nil, items: [], nextPage: nil,
                                                      error: "Jellyfin is busy. Try again in a minute."))])
            }
        },
    ]

    // MARK: Sheets (the picture is the sheet's own window)

    static let sheets: [ScreenshotScene] = [
        ScreenshotScene(name: "plugin-guide-sheet-light", inOwnWindow: true) { model, _, _ in
            model.handle([.sources(PluginGuideSample.sources)])
            model.pluginGuide.show()
        },
        // Cards on a sheet: a quiet fill with a soft edge.
        ScreenshotScene(name: "get-info-sheet-light", inOwnWindow: true) { model, sample, _ in
            // A scene is set up twice in the app's own window: the second request would be another sheet.
            guard model.router.infoRequest == nil else { return }
            model.router.infoRequest = InfoRequest.song(TrackItem(song: sample.songs[1], favorite: false), sourceName: nil)
        },
    ]
}
