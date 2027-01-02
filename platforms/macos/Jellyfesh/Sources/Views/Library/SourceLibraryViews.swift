// The sources' likes and playlists on Favourites and Playlists (ADR-0024, docs/ui.md): one section
// per signed-in source after the library's own, with its name, its credit where its terms ask for
// one ("Content from Spotify"), and when the cached lists were updated ("Updated 5 minutes ago");
// then its lists: songs as rows that play, albums as cards, artists and playlists as rows that open
// their pages (a playlist whose songs its service doesn't list says so there), each with Show More
// while the source has more; or "Nothing liked in {Service} yet.". They are read-only: the heart
// marks a song in Jellyfesh only.

import SwiftUI

struct SourceLibrarySection: View {
    var source: SourceLibraryInfo

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            SourceSectionHeader(source: source)
            ForEach(source.lists, id: \.part) { list in
                SourceListView(plugin: source.plugin, list: list, showsTitle: source.lists.count > 1)
            }
        }
        .padding(.vertical, Tokens.Space.s3)
    }
}

/// A source's likes among the rows of Favourites. Its songs are rows of the page's own list, which makes them as they come
/// into sight however many there are; they lie on one card, as the source's other lists do.
struct SourceLikesRows: View {
    var shown: SourceLikes
    var selection: ListSelection

    @Environment(\.palette) private var palette

    var body: some View {
        let source = shown.source
        SourceSectionHeader(source: source)
            .padding(.top, Tokens.Space.s3)
            .likesRow()
        if shown.nothingLiked {
            Text("Nothing liked in \(source.name) yet.")
                .lookFont(size: 13)
                .foregroundStyle(palette[Tokens.Ink.ink70])
                .likesRow()
        } else {
            ForEach(source.lists, id: \.part) { list in
                if list.part == .likedSongs, !list.entries.isEmpty {
                    LikedSongRows(plugin: source.plugin, list: list, showsTitle: source.lists.count > 1, selection: selection)
                } else {
                    SourceListView(plugin: source.plugin, list: list, showsTitle: source.lists.count > 1)
                        .likesRow()
                }
            }
        }
    }
}

/// A source's liked songs as rows, between their title with Play and Shuffle and Show More.
private struct LikedSongRows: View {
    var plugin: String
    var list: SourceList
    var showsTitle: Bool
    var selection: ListSelection

    @Environment(SourceLibraryStore.self) private var store
    @Environment(SourcesStore.self) private var sources
    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        let rows = store.songRows(of: list, plugin: plugin)
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            SourceListTitle(list: list, shown: showsTitle)
            // The liked songs play and shuffle whole, every page; a Shuffle gathers them all first (ADR-0044).
            if SourceLibraryStore.playsWhole(list, remote: sources.isRemote(plugin)) {
                PlayShuffleButtons(collection: .likedSongs(plugin: plugin))
            }
        }
        .likesRow()
        ForEach(rows) { item in
            LikedSongRow(item: item, last: item.place == rows.count - 1, selection: selection) { place in
                if let queue = store.queue(from: rows[place]) { playback.play(tracks: queue.tracks, from: queue.start) }
            }
            .tag(item.id)
        }
        .trackListRow()
        ShowMoreOfList(plugin: plugin, list: list)
            .likesRow()
    }
}

/// One of them, on its piece of the card.
private struct LikedSongRow: View {
    var item: TrackItem
    var last: Bool
    var selection: ListSelection
    var play: (Int) -> Void

    var body: some View {
        ListedTrackRow(item: item, selected: selection.ids.contains(item.id), play: play)
            .padding(.horizontal, Tokens.Space.s2)
            .modifier(CardSlice(first: item.place == 0, last: last))
    }
}

private extension View {
    /// A row of Favourites that is no song.
    func likesRow() -> some View {
        frame(maxWidth: .infinity, alignment: .leading)
            .padding(.vertical, Tokens.Space.s2)
            .trackListRow()
            .selectionDisabled()
    }
}

/// A piece of a surface card that is as long as a list: the first row has its upper corners, the last its lower ones, and
/// a hairline parts each from the next. It has no shadow, which would fall from every piece on the one under it.
private struct CardSlice: ViewModifier {
    var first: Bool
    var last: Bool

    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look

    func body(content: Content) -> some View {
        let radius = look.radius(surfaceRadius)
        let (top, bottom) = (first ? radius : 0, last ? radius : 0)
        let corners = RectangleCornerRadii(topLeading: top, bottomLeading: bottom, bottomTrailing: bottom, topTrailing: top)
        content
            .background {
                UnevenRoundedRectangle(cornerRadii: corners)
                    .fill(effects.solidGlass ? palette[Tokens.Glass.cloud]
                        : GlassLevel.mist.tintColor(palette, transparency: effects.transparency, recipe: look.glassRecipe))
            }
            .overlay {
                SliceEdge(first: first, last: last, radius: radius)
                    .stroke(palette[effects.solidGlass ? Tokens.Line.lineSoft : Tokens.Glass.glassEdge], lineWidth: 1)
                    .allowsHitTesting(false)
            }
            .overlay(alignment: .bottom) {
                if !last { Divider().opacity(0.5) }
            }
    }
}

/// The card's edge as far as it runs along one row.
private struct SliceEdge: Shape {
    var first: Bool
    var last: Bool
    var radius: CGFloat

    func path(in rect: CGRect) -> Path {
        let edge = rect.insetBy(dx: 0.5, dy: 0)
        let (top, bottom) = (edge.minY + (first ? 0.5 : 0), edge.maxY - (last ? 0.5 : 0))
        var path = Path()
        // Down the left side, and down the right one, each with the corners it has.
        for (side, inwards) in [(edge.minX, CGFloat(1)), (edge.maxX, -1)] {
            let middle = CGPoint(x: edge.midX, y: top)
            if first {
                path.move(to: middle)
                path.addArc(tangent1End: CGPoint(x: side, y: top), tangent2End: CGPoint(x: side, y: bottom), radius: radius)
            } else {
                path.move(to: CGPoint(x: side, y: top))
            }
            if last {
                path.addLine(to: CGPoint(x: side, y: bottom - radius))
                path.addArc(tangent1End: CGPoint(x: side, y: bottom), tangent2End: CGPoint(x: side + inwards * radius, y: bottom),
                            radius: radius)
                path.addLine(to: CGPoint(x: edge.midX, y: bottom))
            } else {
                path.addLine(to: CGPoint(x: side, y: bottom))
            }
        }
        return path
    }
}

/// A source's name over its lists, its credit, and when they were updated.
private struct SourceSectionHeader: View {
    var source: SourceLibraryInfo

    @Environment(SourceLibraryStore.self) private var store
    @Environment(SourcesStore.self) private var sources
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            SectionTitle(verbatim: source.name)
            if let credit = sources.attribution(of: source.plugin) {
                Text(credit)
                    .typography(Tokens.TypeRoles.listSecondary)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
            }
            if let updated = source.lists.lazy.compactMap({ store.updatedLine($0) }).first {
                Text(updated)
                    .typography(Tokens.TypeRoles.listSecondary)
                    .foregroundStyle(palette[Tokens.Ink.ink50])
            }
        }
    }
}

/// A list's kind as a heading, when the source shows more than one, and why it failed.
private struct SourceListTitle: View {
    var list: SourceList
    var shown: Bool
    @Environment(\.palette) private var palette

    var body: some View {
        if shown {
            Text(SourceListView.title(of: list.part))
                .lookFont(size: 13, weight: .semibold)
                .foregroundStyle(palette[Tokens.Ink.ink70])
        }
        if let error = list.error {
            Text(error)
                .lookFont(size: 13)
                .foregroundStyle(palette[Tokens.Ink.ink70])
        }
    }
}

/// Show More under a list, while the source has more of it.
private struct ShowMoreOfList: View {
    var plugin: String
    var list: SourceList
    @Environment(SourceLibraryStore.self) private var store

    var body: some View {
        let loading = store.loadingMore.contains(SourceLibraryStore.moreKey(plugin, list.part))
        if list.next != nil || loading {
            HStack(spacing: Tokens.Space.s2) {
                Button("Show More") {
                    store.more(plugin: plugin, part: list.part)
                }
                .buttonStyle(.pillSmall)
                .disabled(loading)
                if loading {
                    ProgressView()
                        .controlSize(.small)
                }
            }
        }
    }
}

/// One of a source's lists, with Show More while the source has more.
private struct SourceListView: View {
    var plugin: String
    var list: SourceList
    /// The list's kind as a heading, when the source shows more than one.
    var showsTitle: Bool

    private let columns = [
        GridItem(.adaptive(minimum: 140, maximum: 190), spacing: Tokens.Space.s5, alignment: .top),
    ]

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            SourceListTitle(list: list, shown: showsTitle)
            if list.entries.isEmpty && list.loading {
                ProgressView()
                    .controlSize(.small)
                    .transition(.opacity)
            }
            entries
                .transition(.opacity)
            ShowMoreOfList(plugin: plugin, list: list)
        }
        .fadesIn(when: list.entries.isEmpty)
    }

    @ViewBuilder private var entries: some View {
        switch list.part {
        case .likedSongs:
            // Rows of Favourites' own list (LikedSongRows), once there are some.
            EmptyView()
        case .likedAlbums:
            LazyVGrid(columns: columns, alignment: .leading, spacing: Tokens.Space.s5) {
                ForEach(Array(list.entries.enumerated()), id: \.element.id) { index, entry in
                    SourceCard(item: entry.item, artwork: entry.item.artworkSource)
                        .comesIn(index, covers: true)
                }
            }
        case .likedArtists, .playlists:
            if !list.entries.isEmpty {
                VStack(spacing: 0) {
                    ForEach(list.entries) { entry in
                        ResultRow(item: entry.item, artwork: entry.item.artworkSource, songsListed: entry.songsListed)
                    }
                }
                .padding(.horizontal, Tokens.Space.s2)
                .surfaceCard()
            }
        }
    }

    static func title(of part: SourceListPart) -> LocalizedStringKey {
        switch part {
        case .likedSongs: return "Songs"
        case .likedAlbums: return "Albums"
        case .likedArtists: return "Artists"
        case .playlists: return "Playlists"
        }
    }
}
