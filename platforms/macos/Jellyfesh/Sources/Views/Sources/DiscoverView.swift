// A source's Discover page (docs/ui.md "Discover"): the source's name and status, Browse (its own
// folders) in the header, then its shelves, each with its title and See All when it has more
// (which browses it). Row shelves scroll sideways, grid shelves wrap, chart shelves are numbered
// lists. While loading, placeholders the shape of the shelves; on failure, the error and Try
// Again. A source whose terms ask for it is credited ("Content from {Service}").

import SwiftUI

struct DiscoverView: View {
    var plugin: String
    var title: String

    @Environment(AppModel.self) private var model
    @Environment(SourcesStore.self) private var sources
    @Environment(Router.self) private var router
    @Environment(\.palette) private var palette
    @Environment(\.look) private var look
    @State private var page: DiscoverModel?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: look.spacing(Tokens.Space.s7)) {
                PageHeader(title: title, subtitle: sourceLine) {
                    // "Signed in as …" is the line under the name; its accounts here (ADR-0029 §1).
                    if let source = sources.plugin(plugin), !source.signInMethods.isEmpty {
                        SourceAccountsMenu(plugin: source, window: .main)
                    }
                    if sources.plugin(plugin)?.canBrowse == true {
                        Button {
                            router.open(.browse(plugin: plugin, node: nil, title: title))
                        } label: {
                            Label("Browse", systemImage: "folder")
                        }
                        .buttonStyle(.pill)
                    }
                }
                if let source = sources.plugin(plugin) {
                    PluginUpdateNotice(plugin: source)
                }
                if let page {
                    if let error = page.error, page.shelves.isEmpty {
                        VStack(spacing: Tokens.Space.s3) {
                            EmptyState(title: "This Source Did Not Answer", symbol: "exclamationmark.triangle",
                                       error: error)
                            Button("Try Again") {
                                page.load(model.answers)
                            }
                            .buttonStyle(.pill)
                            .disabled(page.loading)
                        }
                        .frame(maxWidth: .infinity, minHeight: 240)
                    } else if !page.loaded {
                        ShelfPlaceholders()
                            .transition(.opacity)
                    } else if page.shelves.isEmpty {
                        EmptyState(title: "Nothing Here", symbol: "tray")
                            .frame(maxWidth: .infinity, minHeight: 240)
                    }
                    ForEach(page.shelves) { shelf in
                        ShelfView(plugin: plugin, shelf: shelf,
                                  title: DiscoverText.title(shelf, sourceName: sources.name(of: plugin)))
                            .transition(.opacity)
                    }
                }
                // What it gives Jellyfesh ends its page (ADR-0029).
                if let source = sources.plugin(plugin) {
                    SourceOffersSection(plugin: source)
                }
            }
            .fadesIn(when: page?.loaded)
            .pagePadding()
        }
        .clearScrollTrack()
        .pageTitle(Text(title))
        // Refresh (ADR-0044): the page fetched afresh; the shelves shown stay until it comes.
        .pageRefresh(.discover(source: plugin), onSent: { id in
            page?.refreshing(id, model.answers)
        })
        .task(id: plugin) {
            let discover = DiscoverModel(source: plugin)
            page = discover
            discover.load(model.answers)
        }
    }

    /// Under the title: the credit, else the source's badge and account.
    private var sourceLine: String? {
        if let credit = sources.attribution(of: plugin) { return credit }
        guard let source = sources.plugin(plugin) else { return nil }
        return CountText.joined([SourceText.badge(source), SourceText.account(source)])
    }
}

/// One shelf: its title, See All, and its items as a row, a grid or a chart.
private struct ShelfView: View {
    var plugin: String
    var shelf: DiscoverShelf
    var title: String

    @Environment(Router.self) private var router
    @Environment(\.look) private var look

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            HStack(alignment: .center) {
                SectionTitle(verbatim: title)
                Spacer(minLength: 0)
                if let more = shelf.more {
                    Button("See All") {
                        router.open(.browse(plugin: plugin, node: more, title: title))
                    }
                    .buttonStyle(.pillSmall)
                }
            }
            ShelfItems(shelf: shelf)
        }
    }
}

/// A shelf's items as its layout shows them: a row that scrolls sideways, a grid, or a numbered
/// list (Discover, For You).
struct ShelfItems: View {
    var shelf: DiscoverShelf

    @Environment(\.look) private var look

    var body: some View {
        Group {
            switch shelf.layout {
            case .row:
                CoverShelf {
                    ForEach(Array(shelf.items.enumerated()), id: \.element.id) { index, item in
                        ShelfItemCard(item: item, shelf: shelf)
                            .frame(width: 160)
                            .comesIn(index, covers: true)
                    }
                }
            case .grid:
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 150, maximum: 220), spacing: look.spacing(Tokens.Space.s5),
                                             alignment: .top)],
                          alignment: .leading, spacing: look.spacing(Tokens.Space.s6)) {
                    ForEach(Array(shelf.items.enumerated()), id: \.element.id) { index, item in
                        ShelfItemCard(item: item, shelf: shelf)
                            .comesIn(index, covers: true)
                    }
                }
            case .chart:
                VStack(spacing: 0) {
                    ForEach(Array(shelf.items.enumerated()), id: \.element.id) { index, item in
                        ChartRow(number: index + 1, item: item, shelf: shelf)
                            .comesIn(index)
                    }
                }
                .padding(.horizontal, Tokens.Space.s3)
                .surfaceCard()
            }
        }
    }
}

/// An item of a row or grid shelf: a container opens its page (SourceCard); a song plays the
/// shelf's songs from it, and its More and right-click open the song menu.
private struct ShelfItemCard: View {
    var item: SourceResult
    var shelf: DiscoverShelf

    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        let artwork = item.artworkSource
        if item.kind == .track {
            CoverCard(artwork: artwork, placeholder: SourcePage.placeholder(.track), title: item.title,
                      subtitle: item.subtitle, accessibilityText: CountText.joined([item.title, item.subtitle]),
                      action: { ShelfPlay.play(item, of: shelf, playback: playback) }, play: nil) {
                TrackActionsMenu(items: [TrackItem(result: item, artwork: nil)])
            }
        } else {
            SourceCard(item: item, artwork: artwork)
        }
    }
}

/// A chart shelf's row: the place, then the song (or container) as its list shows it.
private struct ChartRow: View {
    var number: Int
    var item: SourceResult
    var shelf: DiscoverShelf

    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        let artwork = item.artworkSource
        if item.kind == .track {
            let shown = SourcePage.trackItem(item, artwork: artwork, number: UInt32(number))
            TrackRowView(item: shown, style: .ranked,
                         isCurrent: item.track != nil && item.track == playback.nowPlaying?.track,
                         isPlaying: playback.isPlaying,
                         play: { ShelfPlay.play(item, of: shelf, playback: playback) })
                .onTapGesture(count: 2) { ShelfPlay.play(item, of: shelf, playback: playback) }
                .contextMenu {
                    TrackActionsMenu(items: [shown])
                }
                .accessibilityAction { ShelfPlay.play(item, of: shelf, playback: playback) }
        } else {
            ResultRow(item: item, artwork: artwork)
        }
    }
}

/// Playing from a shelf.
@MainActor
private enum ShelfPlay {
    /// The shelf's songs from `item`; one that cannot play here opens in its service instead.
    static func play(_ item: SourceResult, of shelf: DiscoverShelf, playback: PlaybackStore) {
        if let queue = DiscoverText.queue(of: shelf, from: item) {
            playback.play(tracks: queue.tracks, from: queue.start)
        } else if ServiceLink.isMainAction(canPlay: item.playable && item.track != nil, link: item.link) {
            ServiceLink.open(item.link)
        }
    }
}

/// While a page loads: shelves of grey covers (two by default).
struct ShelfPlaceholders: View {
    var count = 2

    @Environment(\.palette) private var palette
    @Environment(\.look) private var look

    var body: some View {
        VStack(alignment: .leading, spacing: look.spacing(Tokens.Space.s7)) {
            ForEach(0..<count, id: \.self) { _ in
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    RoundedRectangle(cornerRadius: Tokens.Radius.rXs, style: .continuous)
                        .fill(palette[Tokens.Ink.ink06])
                        .frame(width: 140, height: 18)
                    HStack(spacing: look.spacing(Tokens.Space.s5)) {
                        ForEach(0..<5, id: \.self) { _ in
                            RoundedRectangle(cornerRadius: look.radius(Tokens.Artwork.radiusGrid), style: .continuous)
                                .fill(palette[Tokens.Ink.ink06])
                                .frame(width: 160, height: 160)
                        }
                    }
                }
            }
        }
        .accessibilityHidden(true)
        // As wide as the page and no wider: the row of five is cut at its edge.
        .frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)
        .clipped()
    }
}
