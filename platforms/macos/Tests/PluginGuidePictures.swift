// Pictures of the plugin guide (ADR-0048): each page as its sheet shows it, with the services Add a Source has
// and plugins under their own names and icons (those of the repository; nobody is signed in to anything), then
// the sheet on the window (ScreenshotScenes.swift).

import SwiftUI
@testable import Jellyfesh

@MainActor
enum PluginGuideSample {
    private static let root: URL = {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() } // the file, Tests, macos, platforms
        return root
    }()

    private static func plugin(_ id: String, _ name: String, icon: String? = nil, unofficial: Bool = false,
                               on: Bool = true, isExtension: Bool = false) -> SourcePlugin {
        var plugin = Fixture.plugin(id, badge: unofficial ? .community : .official, enabled: on)
        plugin.name = name
        plugin.isExtension = isExtension
        plugin.iconPath = icon.map { root.appendingPathComponent("plugins/\($0)/icon.png").path }
        return plugin
    }

    static let plugins: [SourcePlugin] = [
        plugin("org.jellyfesh.jellyfin", "Jellyfin", icon: "jellyfin"),
        plugin("org.jellyfesh.subsonic", "Subsonic", icon: "subsonic"),
        plugin("org.jellyfesh.spotify", "Spotify", icon: "spotify", on: false),
        plugin("community.unofficial.netease", "NetEase Cloud Music (Unofficial)", unofficial: true, on: false),
        plugin("org.jellyfesh.ai-lyrics", "AI Lyrics", icon: "ai-lyrics", isExtension: true),
        plugin("org.jellyfesh.customize", "Customize", icon: "customize", isExtension: true),
    ]

    /// The core's services (core/jf-plugin-model/src/presets.rs).
    static let presets: [SourcePreset] = [
        Fixture.preset("jellyfin", name: "Jellyfin", plugin: "org.jellyfesh.jellyfin"),
        Fixture.preset(),
        Fixture.preset("subsonic", name: "Subsonic"),
        Fixture.preset("qqmusic", name: "QQ Music", plugin: "org.jellyfesh.qqmusic", needsAddress: false),
        Fixture.preset("spotify", name: "Spotify", plugin: "org.jellyfesh.spotify", needsAddress: false),
        Fixture.preset("netease", name: "NetEase Cloud Music", plugin: "org.jellyfesh.netease", needsAddress: false),
    ]

    static let sources: SourcesState = {
        var sources = SourcesState(version: 1, plugins: plugins, presets: presets, allowCommunity: false)
        sources.communityWarning = true
        return sources
    }()
}

/// One page of the guide by itself.
@MainActor
struct PluginGuideShot {
    var name: String
    var page: Int
    var dark = false
    var japanese = false
    var largeType = false
    /// The App Store's build.
    var store = false

    static let all: [PluginGuideShot] = [
        PluginGuideShot(name: "plugin-guide-1-light", page: 0),
        PluginGuideShot(name: "plugin-guide-1-dark", page: 0, dark: true),
        PluginGuideShot(name: "plugin-guide-2-light", page: 1),
        PluginGuideShot(name: "plugin-guide-3-dark", page: 2, dark: true),
        PluginGuideShot(name: "plugin-guide-4-light", page: 3),
        PluginGuideShot(name: "plugin-guide-5-dark", page: 4, dark: true),
        PluginGuideShot(name: "plugin-guide-japanese-light", page: 2, japanese: true),
        PluginGuideShot(name: "plugin-guide-large-type-light", page: 3, largeType: true),
        PluginGuideShot(name: "plugin-guide-store-light", page: 3, store: true),
    ]

    var sources: SourcesState {
        var sources = PluginGuideSample.sources
        sources.canInstallPlugins = !store
        return sources
    }
}

struct PluginGuideShotView: View {
    var shot: PluginGuideShot

    var body: some View {
        let palette = shot.dark ? Palette.fallbackDark : .fallbackLight
        var look = LookState.luminous
        look.customized = shot.largeType
        look.textScale = shot.largeType ? 1.3 : 1
        return PluginGuideSheet()
            .sheetGround()
            .background(Color(nsColor: .windowBackgroundColor))
            .environment(\.palette, palette)
            .environment(\.effects, Effects(still: true))
            .environment(\.look, LookStyle(state: look))
            .environment(\.locale, Locale(identifier: shot.japanese ? "ja" : "en"))
            .tint(palette[Tokens.Accent.accent])
    }
}
