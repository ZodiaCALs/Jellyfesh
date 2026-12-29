// What a source gives Jellyfesh, at the end of its page, and a community plugin's update notice
// (ADR-0029; docs/ui.md "Sources, accounts and For You"). The lines are the core's offers
// (`PluginSummary.offers`) in its order, in the table's words; the notice shows while this
// release's Community Plugins has a newer version, with Download when the core gives the address.

import SwiftUI

/// The words of "What {Service} Gives Jellyfesh" (pure, for tests).
enum SourceOfferText {
    static func title(service: String) -> String {
        String(localized: "What \(service) Gives Jellyfesh")
    }

    /// One offer's line; nil for Quality Levels without a level to name.
    static func line(_ offer: SourceOffer, service: String, best: StreamingQualityOption?) -> String? {
        switch offer {
        case .search: return String(localized: "Songs, albums, artists and playlists in Search")
        case .likedSongs: return String(localized: "Your liked songs")
        case .likedAlbums: return String(localized: "Your liked albums")
        case .likedArtists: return String(localized: "Your followed artists")
        case .playlists: return String(localized: "Your playlists")
        case .recommendations: return String(localized: "Recommendations in For You")
        case .discover: return String(localized: "Its own Discover page")
        case .lyrics: return String(localized: "Lyrics")
        case .comments: return String(localized: "Comments")
        case .details: return String(localized: "Details about songs, albums and artists")
        case .downloads: return String(localized: "Downloads")
        case .qualityLevels:
            guard let best else { return nil }
            return String(localized: "Streaming up to \(best.title)")
        case .remotePlayback: return String(localized: "Plays on \(service)'s own apps and devices")
        }
    }

    /// Every line for a source, in the core's order; the best level is the first of its levels.
    static func lines(for plugin: SourcePlugin) -> [String] {
        let best = plugin.qualities.first { $0 != .auto }
        return plugin.offers.compactMap { line($0, service: plugin.name, best: best) }
    }
}

/// "What {Service} Gives Jellyfesh" and its lines, ending a source's page; nothing without lines.
struct SourceOffersSection: View {
    var plugin: SourcePlugin

    @Environment(\.palette) private var palette

    var body: some View {
        let lines = SourceOfferText.lines(for: plugin)
        if !lines.isEmpty {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Text(SourceOfferText.title(service: plugin.name))
                    .lookFont(size: 17, weight: .semibold)
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                    .accessibilityAddTraits(.isHeader)
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    ForEach(lines, id: \.self) { line in
                        HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s2) {
                            Image(systemName: "checkmark")
                                .font(.system(size: 11, weight: .semibold))
                                .foregroundStyle(palette[Tokens.Accent.accentText])
                                .accessibilityHidden(true)
                            Text(line)
                                .typography(Tokens.TypeRoles.listSecondary)
                                .foregroundStyle(palette[Tokens.Ink.ink90])
                        }
                    }
                }
                .padding(Tokens.Space.s4)
                .frame(maxWidth: .infinity, alignment: .leading)
                .surfaceCard()
            }
            .padding(.vertical, Tokens.Space.s4)
        }
    }
}

/// "A newer version ({update}) is in Jellyfesh's Community Plugins.", with Download opening this
/// release's Community Plugins when the core gives its address; nothing without an update.
struct PluginUpdateNotice: View {
    var plugin: SourcePlugin

    @Environment(SourcesStore.self) private var sources
    @Environment(\.palette) private var palette

    var body: some View {
        if let update = plugin.update {
            HStack(spacing: Tokens.Space.s3) {
                Image(systemName: "arrow.down.circle")
                    .foregroundStyle(palette[Tokens.Accent.accentText])
                    .accessibilityHidden(true)
                Text("A newer version (\(update)) is in Jellyfesh's Community Plugins.")
                    .typography(Tokens.TypeRoles.listSecondary)
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                if let url = sources.communityPluginsURL {
                    PillLink("Download", destination: url)
                }
            }
            .padding(Tokens.Space.s3)
            .frame(maxWidth: .infinity, alignment: .leading)
            .surfaceCard()
        }
    }
}
