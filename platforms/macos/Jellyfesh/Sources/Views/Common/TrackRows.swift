// Track rows for every list the core gives (library tracks, playlist and favourite rows, search
// and browse results), the actions on them, and the playing indicator. Rows are 52 pt
// (`player.row-height`) with the list type roles; hovering fills a row, and the playing row is
// accent-soft with accent text and a level glyph (v0.0.4, after Apple Music and Media Player).
// Rows and cards (v0.0.9, docs/ui.md): while the pointer is over a row, or it is selected or has
// keyboard focus, a play button shows over its artwork (or its number) and More at its end, which
// opens the same menu as a right-click.

import AppKit
import SwiftUI

/// What a track row shows.
struct TrackItem: Identifiable, Hashable {
    /// Unique within its list.
    var id: String
    var track: TrackReference?
    var title: String
    var artist: String?
    var album: String?
    var durationMs: UInt64?
    var artwork: ArtworkSource?
    /// The track number, on album pages.
    var number: UInt32?
    /// Nil when not known.
    var favorite: Bool?
    /// The file is gone; the row cannot play.
    var missing = false
    var playable = true
    var unplayableReason: String?
    var albumID: Int64?
    /// A library file, for Show in Finder.
    var path: String?
    /// Opens the item in its service (Open in {Service}).
    var link: String?
    /// The source it comes from, whose name names the service.
    var source: String?
    /// "Also in …": the other sources that have it, in unified search.
    var alsoIn: String? = nil
    /// A source song's artist and album, as the source names them (Go to Artist, Go to Album).
    var sourceArtistID: String? = nil
    var sourceAlbumID: String? = nil
    /// A source song whose file is on this device: the Downloaded mark (ADR-0025).
    var downloaded = false
    /// Its place in the whole list the row is of, from 0: what plays from the row starts there.
    var place = 0

    var canPlay: Bool { playable && !missing && track != nil }

    /// The same song at another place of a list.
    func at(_ place: Int) -> TrackItem {
        var item = self
        item.place = place
        return item
    }

    /// Its main action (double-click, Return, VoiceOver's default action) opens its link: it
    /// cannot play here and has one.
    var opensLink: Bool { ServiceLink.isMainAction(canPlay: canPlay, link: link) }
}

extension TrackItem {
    init(song: Song, favorite: Bool? = nil, numbered: Bool = false, place: Int = 0) {
        self.init(id: "t\(song.id)", track: song.reference, title: song.title, artist: song.artist,
                  album: song.album, durationMs: song.durationMs, artwork: song.artworkHash.map(ArtworkSource.hash),
                  number: numbered ? song.trackNumber : nil, favorite: favorite, albumID: song.albumID,
                  path: song.path, place: place)
    }

    /// Songs of the library that follow one another from `place` on in their list, with their hearts, which are one
    /// question for all of them.
    @MainActor
    static func rows(of songs: [Song], from place: Int = 0, numbered: Bool = false, client: CoreClient) async -> [TrackItem] {
        let given = (try? await client.favoriteTracks(among: songs.map(\.reference))) ?? []
        return songs.enumerated().map { index, song in
            TrackItem(song: song, favorite: given.contains(song.reference), numbered: numbered, place: place + index)
        }
    }

    init(row: SongRow, id: String, place: Int = 0) {
        self.init(id: id, track: row.track, title: row.title, artist: row.artist, album: row.album,
                  durationMs: row.durationMs, artwork: ArtworkSource(hash: row.artworkHash, location: row.artwork),
                  favorite: row.favorite, missing: row.missing, link: row.link, place: place)
        downloaded = row.downloaded
        keepSource(of: row.track, artistID: row.artistID, albumID: row.albumID)
    }

    init(result: SourceResult, artwork: ArtworkSource?) {
        self.init(id: result.id, track: result.track, title: result.title, artist: result.subtitle,
                  album: result.album, durationMs: result.durationMs, artwork: artwork,
                  playable: result.playable, unplayableReason: result.unplayableReason, link: result.link,
                  source: result.source == SearchStore.library ? nil : result.source)
        sourceArtistID = result.artistID
        sourceAlbumID = result.albumID
        downloaded = result.downloaded
    }

    /// The song the engine plays (Now Playing's More).
    init(nowPlaying now: NowPlayingInfo) {
        var source: String?
        if case .source(let song) = now.track { source = song.plugin }
        self.init(id: "now\(now.uid)", track: now.track, title: now.title, artist: now.artist, album: now.album,
                  durationMs: now.durationMs, artwork: now.artwork.flatMap { ArtworkSource(hash: nil, location: $0) },
                  path: now.path, link: now.link, source: source)
        keepSource(of: now.track)
    }

    /// A source's song keeps its source and the source's ids of its artist and album wherever it
    /// shows (Home, Favourites, playlists, the queue), so its menu offers Go to Artist and Go to
    /// Album (ADR-0027 §2). The row's own ids come first; the track's are those it was queued with.
    mutating func keepSource(of track: TrackReference?, artistID: String? = nil, albumID: String? = nil) {
        guard case .source(let song)? = track else { return }
        source = song.plugin
        sourceArtistID = artistID ?? song.artistID
        sourceAlbumID = albumID ?? song.albumID
    }
}

extension TrackReference {
    /// The same for the same song: a row's id where a list has a song once.
    var key: String {
        switch self {
        case .library(let id): return "t\(id)"
        case .file(let path): return "f\(path)"
        case .source(let song): return "s\(song.plugin)/\(song.id)"
        }
    }
}

enum TrackRowStyle {
    /// Artwork, title and artist, album, duration.
    case full
    /// A track number instead of artwork, no album (an album's own page).
    case album
    /// A place number instead of artwork, with the album (a chart).
    case ranked
    /// Artwork, title and artist, duration (narrow places).
    case compact

    /// The row shows the song's album: its own column from 720 pt of row width, else after the
    /// artist. An album's own page leaves it out (docs/ui.md v0.0.10).
    var showsAlbum: Bool { self == .full || self == .ranked }

    /// A number in place of the artwork.
    var numbered: Bool { self == .album || self == .ranked }
}

/// A song row's columns (docs/ui.md v0.0.10): the artwork (or the number), the title over the
/// artist, the album, the heart, the length and More. The heart, the length and More keep fixed
/// widths 4 pt apart, so they line up down the list. From 720 pt of row width the album has a
/// column of its own, the title taking 1.4 parts to its 1; narrower, it follows the artist.
enum RowColumns {
    static let heart = CircleSize.medium.side
    static let length: CGFloat = 48
    static let gap: CGFloat = Tokens.Space.s1
    /// The row width from which the album has a column of its own.
    static let albumFrom: CGFloat = 720
    static let titleParts: CGFloat = 1.4
    static let albumParts: CGFloat = 1

    /// Whether a row this wide gives the album a column of its own.
    static func albumColumn(rowWidth: CGFloat) -> Bool {
        rowWidth >= albumFrom
    }

    /// The title's and the album's widths in `width`, `spacing` apart.
    static func split(_ width: CGFloat, spacing: CGFloat) -> (title: CGFloat, album: CGFloat) {
        let available = max(width - spacing, 0)
        let title = (available * titleParts / (titleParts + albumParts)).rounded(.down)
        return (title, available - title)
    }
}

/// One song's row (docs/ui.md "Rows and cards", v0.0.9 and v0.0.10). While the pointer is over it,
/// or it is selected or has keyboard focus (`showsActions`), a play button shows over its artwork
/// (or its number) and plays from that row, as a double-click or Return does, and More at its end
/// opens `more`, the same menu as the row's right-click. The playing row keeps its level glyph
/// instead of the play button, and a row that cannot play here has none. More keeps its place
/// while hidden, so nothing moves.
///
/// The heart shows on every song row, the playing one included: an outline until the song is one
/// of Jellyfesh's favourites, then filled in `accent-text`; it does what Add to Favourites and
/// Remove from Favourites do. A row that doesn't carry the mark (a source's results, search) asks
/// the core. The artist and the album open their pages as Go to Artist and Go to Album do,
/// without a Tab stop; in the phone layout they are plain text and the length is left out.
struct TrackRowView<MoreItems: View>: View {
    var item: TrackItem
    var style: TrackRowStyle
    var isCurrent: Bool
    var isPlaying: Bool
    /// Selected in its list, or focused from the keyboard: the play button and More show as on
    /// hover.
    var showsActions: Bool
    /// Plays from this row (the play button).
    var play: (() -> Void)?
    /// More's menu, the same as the row's right-click menu; nil for a row without one.
    var more: MoreItems?
    /// The heart; off in the queue, whose menu leaves out the favourites.
    var showsHeart: Bool

    @Environment(\.palette) private var palette
    @Environment(\.look) private var look
    @Environment(\.phoneRows) private var phoneRows
    @Environment(LibraryStore.self) private var library
    @Environment(SourcesStore.self) private var sources
    @Environment(Router.self) private var router
    @State private var hovering = false
    /// Whether the song is a favourite, as the core answered for a row that doesn't carry it.
    @State private var asked: FavoriteAnswer?
    /// The play button, the heart or More has keyboard focus: the controls stay shown.
    @FocusState private var focus: RowControl?

    init(item: TrackItem, style: TrackRowStyle = .full, isCurrent: Bool = false, isPlaying: Bool = false,
         showsActions: Bool = false, play: (() -> Void)? = nil, more: MoreItems?, showsHeart: Bool = true) {
        self.item = item
        self.style = style
        self.isCurrent = isCurrent
        self.isPlaying = isPlaying
        self.showsActions = showsActions
        self.play = play
        self.more = more
        self.showsHeart = showsHeart
    }

    var body: some View {
        let revealed = revealed
        HStack(spacing: Tokens.Space.s3) {
            leading
            words(links: revealed)
                .frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: RowColumns.gap) {
                heartSlot(revealed)
                if !phoneRows {
                    Text(item.durationMs.map { TimeText.from(milliseconds: $0) } ?? "")
                        .typography(Tokens.TypeRoles.listSecondary)
                        .monospacedDigit()
                        .foregroundStyle(palette[Tokens.Ink.ink50])
                        .lineLimit(1)
                        .frame(width: RowColumns.length, alignment: .trailing)
                }
                moreSlot(revealed)
            }
        }
        // The look's density, never shorter than the artwork with a little room.
        .frame(height: max(look.spacing(Tokens.Player.rowHeight), 44))
        .opacity(item.canPlay || item.track == nil ? 1 : 0.45)
        .background {
            // Hover `fill`; the playing row `accent-soft`.
            if isCurrent || hovering {
                RoundedRectangle(cornerRadius: look.radius(Tokens.Radius.rMd), style: .continuous)
                    .fill(palette[isCurrent ? Tokens.Accent.accentSoft : Tokens.Line.fill])
                    .padding(.horizontal, -Tokens.Space.s2)
            }
        }
        .contentShape(Rectangle())
        // At once: no movement belongs to a row while its list scrolls under the pointer.
        .onHover { hovering = $0 }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(accessibilityText))
        .accessibilityAddTraits(isCurrent ? .isSelected : [])
        // The row is one element for VoiceOver, so its heart and names are actions too.
        .modifier(OptionalAccessibilityAction(
            name: favorite == true ? Text("Remove from Favourites") : Text("Add to Favourites"), action: heartToggle))
        .modifier(OptionalAccessibilityAction(name: Text("Go to Album"), action: albumLink))
        .modifier(OptionalAccessibilityAction(name: Text("Go to Artist"), action: artistLink))
        .modifier(AsksForItsMark(lookup: favoriteLookup, answer: $asked))
    }

    /// The title (with the Downloaded mark, and why the song cannot play) over the artist, the album, and the other
    /// sources that have it. The artist and the album open their pages (`links`) while the row's controls show: until then
    /// they are plain text, of which a list is made faster.
    private func words(links: Bool) -> some View {
        let artist = item.artist?.nilIfEmpty
        let album = style.showsAlbum ? albumName : nil
        return SongColumns(beside: widthBeside, spacing: Tokens.Space.s3) {
            titleLine
            if let artist {
                name(.artist, NameLink(text: artist, open: links ? artistLink : nil))
            }
            if let album {
                if artist != nil {
                    name(.dot, Text(verbatim: " · "))
                }
                name(.album, NameLink(text: album, open: links ? albumLink : nil))
            }
            if let alsoIn = item.alsoIn {
                name(.alsoIn, Text(verbatim: (artist != nil || album != nil ? " · " : "") + alsoIn).lineLimit(1))
            }
        }
    }

    /// One of the names under the title.
    private func name(_ part: SongPart, _ view: some View) -> some View {
        view
            .typography(Tokens.TypeRoles.listSecondary)
            .foregroundStyle(palette[Tokens.Ink.ink70])
            .layoutValue(key: SongPart.self, value: part)
    }

    /// What the row takes beside its words: the artwork or the number, the heart, the length, More, and the gaps.
    private var widthBeside: CGFloat {
        (style.numbered ? 28 : 40) + Tokens.Space.s3 * 2 + (showsHeart ? RowColumns.heart + RowColumns.gap : 0)
            + (phoneRows ? 0 : RowColumns.length + RowColumns.gap) + RowControl.moreSide
    }

    @ViewBuilder private var titleLine: some View {
        let words = Text(title)
            .typography(Tokens.TypeRoles.listTitle)
            .foregroundStyle(palette[isCurrent ? Tokens.Accent.accentText : Tokens.Ink.ink90])
            .lineLimit(1)
        if item.downloaded || unplayableNote != nil {
            HStack(spacing: Tokens.Space.s1) {
                words
                if item.downloaded {
                    DownloadedMark()
                }
                if let reason = unplayableNote {
                    Image(systemName: "exclamationmark.circle")
                        .font(.system(size: 12))
                        .foregroundStyle(palette[Tokens.Ink.ink50])
                        .help(reason)
                    if item.opensLink {
                        // Its main action opens it in its service.
                        Image(systemName: "arrow.up.right.square")
                            .font(.system(size: 12))
                            .foregroundStyle(palette[Tokens.Ink.ink50])
                            .accessibilityHidden(true)
                    }
                }
            }
        } else {
            words
        }
    }

    private var title: String {
        item.title.isEmpty ? String(localized: "Unknown Title") : item.title
    }

    private var albumName: String? {
        item.album?.nilIfEmpty
    }

    /// The play button and More show.
    private var revealed: Bool {
        hovering || showsActions || focus != nil
    }

    /// What the play button does, while it shows: the row plays here and is not the one playing.
    private var shownPlay: (() -> Void)? {
        guard revealed, !isCurrent, item.canPlay else { return nil }
        return play
    }

    // MARK: The heart

    /// The song can be one of Jellyfesh's favourites: it has a track and is not a remote source's
    /// (ADR-0018). A source's own likes stay read-only.
    private var heartShown: Bool {
        showsHeart && item.track != nil && !sources.isRemote(item.track)
    }

    /// Whether the song is a favourite: the row's mark, else the core's answer; nil until known.
    private var favorite: Bool? {
        if let favorite = item.favorite { return favorite }
        guard let asked, asked.track == item.track else { return nil }
        return asked.favorite
    }

    /// What the heart does, where the song menu offers Add to or Remove from Favourites (a song
    /// that plays here), once its mark is known.
    private var heartToggle: (() -> Void)? {
        guard heartShown, item.canPlay, let track = item.track, let favorite else { return nil }
        let library = self.library
        return { library.setFavorite(track, !favorite) }
    }

    /// Asked of the core when the row doesn't carry the mark (a long list's do), and again whenever a heart was given.
    private var favoriteLookup: FavoriteLookup? {
        guard item.favorite == nil, heartShown, let track = item.track else { return nil }
        return FavoriteLookup(track: track, revision: library.favoritesRevision)
    }

    /// The heart, or its place for a song that cannot be a favourite, so the columns line up. It is a button while the
    /// row's controls show, and a picture of itself until then.
    @ViewBuilder private func heartSlot(_ revealed: Bool) -> some View {
        if showsHeart {
            if heartShown, revealed {
                FavoriteHeart(favorite: favorite, title: title, toggle: heartToggle)
                    .focused($focus, equals: .heart)
            } else if heartShown, let favorite {
                HeartMark(given: favorite)
            } else {
                Color.clear
                    .frame(width: RowColumns.heart, height: 1)
            }
        }
    }

    // MARK: The names

    /// Opens the song's album page, as Go to Album does; nil without one, or in the phone layout.
    private var albumLink: (() -> Void)? {
        guard !phoneRows, item.hasAlbumPage else { return nil }
        let (item, router, library) = (self.item, self.router, self.library)
        return { TrackPages.openAlbum(item, router: router, library: library) }
    }

    /// Opens the song's artist page, as Go to Artist does; nil without one, or in the phone layout.
    private var artistLink: (() -> Void)? {
        guard !phoneRows, item.hasArtistPage else { return nil }
        let (item, router, library) = (self.item, self.router, self.library)
        return { TrackPages.openArtist(item, router: router, library: library) }
    }

    @ViewBuilder private var leading: some View {
        if style.numbered {
            ZStack {
                if let play = shownPlay {
                    Button(action: play) {
                        Image(systemName: "play.fill")
                    }
                    .buttonStyle(IconButtonStyle(.small, prominent: true))
                    .focused($focus, equals: .play)
                    .accessibilityLabel(Text("Play \(title)"))
                    .help(Text("Play \(title)"))
                } else if isCurrent {
                    LevelGlyph(playing: isPlaying)
                } else {
                    Text(item.number.map(String.init) ?? "")
                        .typography(Tokens.TypeRoles.listSecondary)
                        .monospacedDigit()
                        .foregroundStyle(palette[Tokens.Ink.ink50])
                }
            }
            .frame(width: 28)
        } else {
            ArtworkView(source: item.artwork, size: 40, cornerRadius: Tokens.Artwork.radiusList)
                .overlay {
                    if isCurrent {
                        RoundedRectangle(cornerRadius: look.radius(Tokens.Artwork.radiusList), style: .continuous)
                            .fill(.black.opacity(0.35))
                        LevelGlyph(playing: isPlaying, color: .white)
                    } else if let play = shownPlay {
                        Button(action: play) {
                            ZStack {
                                RoundedRectangle(cornerRadius: look.radius(Tokens.Artwork.radiusList),
                                                 style: .continuous)
                                    .fill(.black.opacity(0.35))
                                Image(systemName: "play.fill")
                                    .font(.system(size: 14, weight: .semibold))
                                    .foregroundStyle(.white)
                            }
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(PressStyle())
                        .focused($focus, equals: .play)
                        .accessibilityLabel(Text("Play \(title)"))
                        .help(Text("Play \(title)"))
                    }
                }
        }
    }

    /// More, or its place while it is hidden.
    @ViewBuilder private func moreSlot(_ revealed: Bool) -> some View {
        if let more {
            if revealed {
                MoreMenuButton(title: title) { more }
                    .focused($focus, equals: .more)
            } else {
                Color.clear
                    .frame(width: RowControl.moreSide, height: RowControl.moreSide)
            }
        }
    }

    private var unplayableNote: String? {
        if item.missing { return String(localized: "The file is missing.") }
        if !item.playable { return item.unplayableReason ?? String(localized: "This track cannot be played.") }
        return nil
    }

    private var accessibilityText: String {
        var parts = [item.title]
        if let artist = item.artist, !artist.isEmpty { parts.append(artist) }
        if let album = item.album, !album.isEmpty, style.showsAlbum { parts.append(album) }
        if let alsoIn = item.alsoIn { parts.append(alsoIn) }
        if let duration = item.durationMs { parts.append(TimeText.spoken(microseconds: Int64(clamping: duration) * 1_000)) }
        if isCurrent { parts.append(isPlaying ? String(localized: "Playing") : String(localized: "Paused")) }
        if favorite == true { parts.append(String(localized: "Favourite")) }
        if item.downloaded { parts.append(String(localized: "Downloaded")) }
        if let note = unplayableNote { parts.append(note) }
        return parts.joined(separator: ", ")
    }
}

/// A row is the same as long as what it shows is: what its buttons do follows from the song and its place.
extension TrackRowView: Equatable {
    static func == (a: TrackRowView, b: TrackRowView) -> Bool {
        a.item == b.item && a.style == b.style && a.isCurrent == b.isCurrent && a.isPlaying == b.isPlaying
            && a.showsActions == b.showsActions && a.showsHeart == b.showsHeart
    }
}

/// A song's row in a long list. It asks by itself whether its song is the one that plays, so the list is not made again
/// when the music goes on, and a row whose song is not concerned stays as it is.
struct ListedTrackRow: View {
    var item: TrackItem
    var style: TrackRowStyle = .full
    /// It is selected, or has the keyboard's focus.
    var selected = false
    /// Plays the list from the row's place in it.
    var play: (Int) -> Void

    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        let current = item.track != nil && item.track == playback.nowPlaying?.track
        TrackRowView(item: item, style: style, isCurrent: current, isPlaying: current && playback.isPlaying,
                     showsActions: selected, play: { play(item.place) })
            .equatable()
    }
}

/// The songs selected in a list.
@MainActor
@Observable
final class ListSelection {
    var ids = Set<TrackItem.ID>()
}

/// A list whose songs can be selected. What is selected is read here and by the rows in sight, and not by the page that makes
/// the rows: a click doesn't make thousands of them again.
struct SongList<Content: View>: View {
    private var selection: ListSelection
    private var content: Content

    init(_ selection: ListSelection, @ViewBuilder content: () -> Content) {
        self.selection = selection
        self.content = content()
    }

    var body: some View {
        @Bindable var selection = selection
        List(selection: $selection.ids) { content }
    }
}

/// A song's row in a `SongList`. A List makes what stands around a row for every one of its rows, in sight or not: what a row
/// needs only while it is in sight is inside it.
struct SongListRow: View {
    var item: TrackItem
    var style: TrackRowStyle = .full
    var selection: ListSelection
    /// It has come into sight.
    var appears: () -> Void = {}
    /// Plays the list from the row's place in it.
    var play: (Int) -> Void

    var body: some View {
        ListedTrackRow(item: item, style: style, selected: selection.ids.contains(item.id), play: play)
            .comesIn(item.place)
            .onAppear(perform: appears)
    }
}

extension TrackRowView where MoreItems == TrackActionsMenu {
    /// A song's row whose More is the song menu (docs/ui.md, "Song menu").
    init(item: TrackItem, style: TrackRowStyle = .full, isCurrent: Bool = false, isPlaying: Bool = false,
         showsActions: Bool = false, play: (() -> Void)? = nil) {
        self.init(item: item, style: style, isCurrent: isCurrent, isPlaying: isPlaying, showsActions: showsActions,
                  play: play, more: TrackActionsMenu(items: [item]))
    }
}

/// The core's answer to whether a song is a favourite, for the song it was asked about.
private struct FavoriteAnswer {
    var track: TrackReference
    var favorite: Bool
}

/// What a row asks the core about its heart: the song, at the library's revision.
private struct FavoriteLookup: Equatable {
    var track: TrackReference
    var revision: UInt64
}

/// Asks the core whether a song is a favourite, for a row that doesn't carry the mark.
private struct AsksForItsMark: ViewModifier {
    var lookup: FavoriteLookup?
    @Binding var answer: FavoriteAnswer?
    @Environment(LibraryStore.self) private var library

    @ViewBuilder func body(content: Content) -> some View {
        if let lookup {
            content.task(id: lookup) {
                let client = library.client
                if let favorite = try? await client.isFavorite(lookup.track) {
                    answer = FavoriteAnswer(track: lookup.track, favorite: favorite)
                }
            }
        } else {
            content
        }
    }
}

/// What each of a song's words is, for the layout that places them.
private enum SongPart: LayoutValueKey {
    case title, artist, dot, album, alsoIn

    static let defaultValue = SongPart.title
}

/// A song's words in its row: the title over the artist, and the album in a column of its own, the title's 1.4 parts to its
/// 1 (RowColumns.split); in a row too narrow for that it follows the artist. One layout of the same words, and not two to
/// choose between: a list makes a row for every song that comes into sight.
private struct SongColumns: Layout {
    /// What the row takes beside these words.
    var beside: CGFloat
    var spacing: CGFloat

    /// Between the title and the names.
    private static let between: CGFloat = 1

    struct Sizes {
        /// Nil until they are asked for: the words are measured once, and not again as the cache is brought up to date.
        private(set) var measured: [SongPart: CGSize]?
        var ideal: [SongPart: CGSize] { measured ?? [:] }
        var title: CGSize { ideal[.title] ?? .zero }
        /// How high the line under the title is.
        var names: CGFloat { ideal.filter { $0.key != .title }.values.map(\.height).max() ?? 0 }
        var height: CGFloat { title.height + (names > 0 ? SongColumns.between + names : 0) }

        mutating func measure(_ subviews: LayoutSubviews) {
            guard measured == nil else { return }
            var sizes: [SongPart: CGSize] = [:]
            for subview in subviews { sizes[subview[SongPart.self]] = subview.sizeThatFits(.unspecified) }
            measured = sizes
        }
    }

    func makeCache(subviews: Subviews) -> Sizes { Sizes() }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Sizes) -> CGSize {
        cache.measure(subviews)
        let names: CGFloat = cache.ideal.filter { $0.key != .title }.values.reduce(0) { $0 + $1.width }
        return CGSize(width: proposal.width ?? max(cache.title.width, names), height: cache.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Sizes) {
        cache.measure(subviews)
        let columns = cache.ideal[.album] != nil && RowColumns.albumColumn(rowWidth: bounds.width + beside)
        let widths = RowColumns.split(bounds.width, spacing: spacing)
        let width = columns ? widths.title : bounds.width
        let top = bounds.midY - cache.height / 2
        let second = top + cache.title.height + Self.between
        // The artist first, then the album, then where else it is: the last gives way first.
        var x = bounds.minX
        for subview in subviews {
            let part = subview[SongPart.self]
            let ideal = cache.ideal[part] ?? .zero
            switch part {
            case .title:
                subview.place(at: CGPoint(x: bounds.minX, y: top), proposal: ProposedViewSize(width: width, height: ideal.height))
            case .album where columns:
                subview.place(at: CGPoint(x: bounds.minX + width + spacing, y: bounds.midY), anchor: .leading,
                              proposal: ProposedViewSize(width: widths.album, height: ideal.height))
            case .dot where columns:
                // Nothing to part: out of sight.
                subview.place(at: CGPoint(x: -10_000, y: second), proposal: .zero)
            default:
                let left = max(bounds.minX + width - x, 0)
                subview.place(at: CGPoint(x: x, y: second),
                              proposal: ProposedViewSize(width: min(ideal.width, left), height: ideal.height))
                x += min(ideal.width, left)
            }
        }
    }
}

/// A name under a song's title (its artist, its album; in rows and the player bar) that opens its
/// page: underlined while the pointer is over it, and no Tab stop, since the song menu and More
/// have Go to Artist and Go to Album (docs/ui.md v0.0.10). Without a page it is plain text.
struct NameLink: View {
    var text: String
    var open: (() -> Void)?

    @Environment(\.palette) private var palette
    @State private var hovering = false

    var body: some View {
        if let open {
            Button(action: open) {
                Text(text)
                    .underline(hovering)
                    .lineLimit(1)
                    .foregroundStyle(palette[hovering ? Tokens.Ink.ink90 : Tokens.Ink.ink70])
            }
            .buttonStyle(.plain)
            .focusable(false)
            .onHover { hovering = $0 }
        } else {
            Text(text)
                .lineLimit(1)
        }
    }
}

/// A song's heart as it looks at rest (FavoriteHeart).
private struct HeartMark: View {
    var given: Bool
    @Environment(\.palette) private var palette

    var body: some View {
        Image(systemName: given ? "heart.fill" : "heart")
            .font(.system(size: CircleSize.medium.glyph, weight: .medium))
            .foregroundStyle(palette[given ? Tokens.Accent.accentText : Tokens.Ink.ink50])
            .frame(width: RowColumns.heart, height: RowColumns.heart)
    }
}

/// A song's heart (rows, the player bar, the capsule): an outline until the song is a favourite,
/// then filled in `accent-text`; a soft circle under the pointer. Hidden until the mark is known;
/// VoiceOver hears the song's name.
struct FavoriteHeart: View {
    var favorite: Bool?
    var title: String
    var toggle: (() -> Void)?

    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @State private var hovering = false
    /// What the person chose, until the core has it: the heart answers the click itself.
    @State private var chosen: Bool?
    @State private var scale: CGFloat = 1

    var body: some View {
        let on = chosen ?? (favorite == true)
        Button {
            effects.moves.answer(!on, $scale)
            withAnimation(effects.moves.shapes) { chosen = !on }
            toggle?()
            Task {
                // The core refused, or has nothing new to say.
                try? await Task.sleep(for: .seconds(2))
                chosen = nil
            }
        } label: {
            Image(systemName: on ? "heart.fill" : "heart")
                .contentTransition(effects.moves.answerShape)
                .scaleEffect(scale)
                .font(.system(size: CircleSize.medium.glyph, weight: .medium))
                .foregroundStyle(palette[on ? Tokens.Accent.accentText : (hovering ? Tokens.Ink.ink90 : Tokens.Ink.ink50)])
                .frame(width: RowColumns.heart, height: RowColumns.heart)
                .background(Circle().fill(hovering && toggle != nil ? palette[Tokens.Line.fillHover] : .clear))
                .contentShape(Circle())
        }
        .buttonStyle(PressStyle())
        .disabled(toggle == nil)
        .opacity(favorite == nil ? 0 : 1)
        .onHover { hovering = $0 }
        .onChange(of: favorite) { _, _ in chosen = nil }
        .accessibilityLabel(on ? Text("Remove \(title) from Favourites") : Text("Add \(title) to Favourites"))
        .help(on ? Text("Remove from Favourites") : Text("Add to Favourites"))
    }
}

/// A VoiceOver action, when there is something for it to do.
private struct OptionalAccessibilityAction: ViewModifier {
    var name: Text
    var action: (() -> Void)?

    @ViewBuilder func body(content: Content) -> some View {
        if let action {
            content.accessibilityAction(named: name, action)
        } else {
            content
        }
    }
}

private struct PhoneRowsKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// The window is in the phone layout (up to 760 pt): song rows leave out the length, and their
    /// names are text (docs/ui.md v0.0.10).
    var phoneRows: Bool {
        get { self[PhoneRowsKey.self] }
        set { self[PhoneRowsKey.self] = newValue }
    }
}

extension TrackItem {
    /// The library id of a library song.
    var librarySongID: Int64? {
        if case .library(let id)? = track { return id }
        return nil
    }

    /// The song knows its album's page: the library's album, or its source's.
    var hasAlbumPage: Bool {
        albumID != nil || (librarySongID != nil && !(album ?? "").isEmpty) || (source != nil && sourceAlbumID != nil)
    }

    /// The song knows its artist's page: the library's artist, or its source's.
    var hasArtistPage: Bool {
        (librarySongID != nil && !(artist ?? "").isEmpty) || (source != nil && sourceArtistID != nil)
    }
}

/// Go to Album and Go to Artist, from the song menu and from the names in a song's row: a source's
/// song opens the source's album and artist pages, a library song the library's.
@MainActor
enum TrackPages {
    static func openAlbum(_ item: TrackItem, router: Router, library: LibraryStore) {
        router.showNowPlaying(false)
        if let plugin = item.source, let albumID = item.sourceAlbumID {
            let album = SourcePage.album(plugin: plugin, id: albumID, title: item.album, artist: item.artist)
            router.open(.browse(plugin: plugin, node: albumID, title: album.title, item: album))
            return
        }
        if let albumID = item.albumID {
            router.open(.album(AlbumSummary(id: albumID, title: item.album ?? "", albumArtist: item.artist,
                                            year: nil, trackCount: 0, artworkHash: nil)))
            return
        }
        guard let id = item.librarySongID else { return }
        Task { @MainActor in
            guard let song = await library.song(id: id), let albumID = song.albumID else { return }
            router.open(.album(AlbumSummary(id: albumID, title: song.album ?? "",
                                            albumArtist: song.albumArtist ?? song.artist, year: song.year,
                                            trackCount: 0, artworkHash: song.artworkHash)))
        }
    }

    static func openArtist(_ item: TrackItem, router: Router, library: LibraryStore) {
        if let plugin = item.source, let artistID = item.sourceArtistID {
            router.showNowPlaying(false)
            let artist = SourcePage.artist(plugin: plugin, id: artistID, name: item.artist)
            router.open(.browse(plugin: plugin, node: artistID, title: artist.title, item: artist))
            return
        }
        guard let name = item.artist else { return }
        router.showNowPlaying(false)
        Task { @MainActor in
            if let artist = await library.artist(named: name) {
                router.open(.artist(artist))
            }
        }
    }
}

/// A row's controls that show on hover or focus.
enum RowControl: Hashable {
    case play, heart, more

    /// More's side, kept free while it is hidden.
    static let moreSide = CircleSize.small.side
}

/// More (…), which opens the same menu as the row's or card's right-click (docs/ui.md, "Rows and
/// cards"): a 28 pt circle, filled on hover; on a cover it is a glass circle, so it reads over the
/// artwork. VoiceOver and the tooltip say "More for {title}".
struct MoreMenuButton<Items: View>: View {
    var title: String
    /// Over a card's cover.
    var onCover = false
    @ViewBuilder var items: Items

    var body: some View {
        IconMenu(symbol: "ellipsis", size: .small, backing: onCover ? .surface : .none,
                 label: Text("More for \(title)")) {
            items
        }
    }
}

/// The Downloaded mark (ADR-0025): a song whose file is on this device, which plays offline too.
struct DownloadedMark: View {
    @Environment(\.palette) private var palette

    var body: some View {
        Image(systemName: "arrow.down.circle.fill")
            .font(.system(size: 12))
            .foregroundStyle(palette[Tokens.Ink.ink50])
            .accessibilityLabel(Text("Downloaded"))
            .help(Text("Downloaded"))
    }
}

/// The playing row's mark: three level bars that move only while playing, and stand still while
/// paused, under reduced motion and while the window is hidden.
struct LevelGlyph: View {
    var playing: Bool
    var color: Color?
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects

    /// Bar heights (fractions of the glyph) at rest and in the four phases they cycle through.
    private static let still: [CGFloat] = [0.55, 1, 0.4]
    private static let phases: [[CGFloat]] = [[0.35, 0.9, 0.55], [0.9, 0.45, 0.75], [0.5, 0.7, 0.3], [0.7, 0.3, 1]]

    var body: some View {
        let tint = color ?? palette[Tokens.Accent.accentText]
        Group {
            if playing && effects.animates && effects.windowVisible {
                PhaseAnimator([0, 1, 2, 3]) { phase in
                    LevelBars(levels: Self.phases[phase], tint: tint)
                } animation: { _ in
                    .easeInOut(duration: 0.3)
                }
            } else {
                LevelBars(levels: Self.still, tint: tint)
            }
        }
        .frame(width: 14, height: 12)
        .accessibilityHidden(true)
    }
}

private struct LevelBars: View {
    var levels: [CGFloat]
    var tint: Color

    var body: some View {
        HStack(alignment: .bottom, spacing: 2) {
            ForEach(levels.indices, id: \.self) { index in
                Capsule()
                    .fill(tint)
                    .frame(width: 3, height: max(3, 12 * levels[index]))
            }
        }
        .frame(height: 12, alignment: .bottom)
    }
}

/// A song's menu (docs/ui.md): Play Next, Play Last, Add to Playlist…, Add to or Remove from
/// Favourites, Download (a source's songs, when it offers downloads; ADR-0025), Go to Album, Go to
/// Artist (a source's songs open the source's album and artist pages), Create Synced Lyrics
/// (library songs, while AI Lyrics is offered), Open in {Service}, Show in Finder and Get Info. A
/// remote source's
/// songs never join the queue, playlists or favourites (ADR-0018), so they offer only what opens
/// elsewhere. Rows that do not carry a library song's album or file look them up when chosen.
struct TrackActionsMenu: View {
    /// The rows the actions apply to (the selection, or the row clicked).
    var items: [TrackItem]
    /// Play Next, Play Last and the favourites; off for the song playing now (Now Playing's More,
    /// beside its heart).
    var queueActions = true

    @Environment(PlaybackStore.self) private var playback
    @Environment(LibraryStore.self) private var library
    @Environment(SourcesStore.self) private var sources
    @Environment(Router.self) private var router
    @Environment(AiLyricsStore.self) private var aiLyrics
    @Environment(ProStore.self) private var pro
    @Environment(DownloadsStore.self) private var downloads

    /// The rows' tracks that can join the queue and playlists: playable, not a remote source's.
    private var tracks: [TrackReference] {
        items.filter { $0.canPlay && !sources.isRemote($0.track) }.compactMap(\.track)
    }

    /// The rows' source songs that can download: from a source that offers downloads, and not
    /// downloaded yet.
    private var downloadable: [SourceSong] {
        items.compactMap { item -> SourceSong? in
            guard !item.downloaded, case .source(let song)? = item.track, sources.offersDownloads(song.plugin)
            else { return nil }
            return song
        }
    }

    var body: some View {
        if !tracks.isEmpty {
            if queueActions {
                Button("Play Next") {
                    playback.enqueue(tracks, next: true)
                }
                Button("Play Last") {
                    playback.enqueue(tracks, next: false)
                }
                Divider()
            }
            AddToPlaylistMenu(collection: .tracks(tracks))
            if queueActions {
                if items.count == 1, let item = items.first, let track = item.track {
                    if item.favorite == true {
                        Button("Remove from Favourites") { library.setFavorite(track, false) }
                    } else {
                        Button("Add to Favourites") { library.setFavorite(track, true) }
                    }
                } else {
                    Button("Add to Favourites") {
                        for track in tracks { library.setFavorite(track, true) }
                    }
                }
            }
        }
        let songs = downloadable
        if !songs.isEmpty {
            Button("Download") {
                let name = songs.count == 1 ? songs[0].title : String(localized: "\(songs.count) songs")
                downloads.start(songs.map { .track($0) }, name: name)
            }
        }
        if items.count == 1, let item = items.first {
            let link = ServiceLink.url(item.link) != nil && item.source != nil
            if !tracks.isEmpty && (item.hasAlbumPage || item.hasArtistPage || Self.hasFile(item) || link) {
                Divider()
            }
            if item.hasAlbumPage {
                Button("Go to Album") { TrackPages.openAlbum(item, router: router, library: library) }
            }
            if item.hasArtistPage {
                Button("Go to Artist") { TrackPages.openArtist(item, router: router, library: library) }
            }
            if aiLyrics.isOffered, let id = Self.songID(item) {
                Button("Create Synced Lyrics") {
                    aiLyrics.make(.library(id: id), pro: pro)
                }
            }
            OpenInServiceButton(link: item.link, source: item.source)
            if Self.hasFile(item) {
                Button("Show in Finder") { showInFinder(item) }
            }
            if item.track != nil {
                Button("Get Info") {
                    router.infoRequest = InfoRequest.song(item, sourceName: item.source.map { sources.name(of: $0) })
                }
            }
        }
    }

    /// The library id of a library song.
    private static func songID(_ item: TrackItem) -> Int64? {
        item.librarySongID
    }

    /// A file played without the library.
    private static func filePath(_ item: TrackItem) -> String? {
        if case .file(let path)? = item.track { return path }
        return nil
    }

    private static func hasFile(_ item: TrackItem) -> Bool {
        item.path != nil || filePath(item) != nil || songID(item) != nil
    }

    private func showInFinder(_ item: TrackItem) {
        if let path = item.path ?? Self.filePath(item) {
            Self.reveal(path)
            return
        }
        guard let id = Self.songID(item) else { return }
        Task { @MainActor in
            if let song = await library.song(id: id) {
                Self.reveal(song.path)
            }
        }
    }

    private static func reveal(_ path: String) {
        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)])
    }
}

/// Add to Playlist…: a new playlist (named first) or one of the person's, for the songs chosen or a
/// whole album, artist or playlist. `excluding` leaves out the playlist whose page it is on.
struct AddToPlaylistMenu: View {
    var collection: CollectionReference
    var excluding: Int64?
    @Environment(LibraryStore.self) private var library

    var body: some View {
        Menu("Add to Playlist…") {
            Button("New Playlist…") {
                library.askForNewPlaylist(with: collection)
            }
            if !targets.isEmpty {
                Divider()
                ForEach(targets) { playlist in
                    Button(playlist.name) {
                        library.add(collection, toPlaylist: playlist.id)
                    }
                }
            }
        }
    }

    private var targets: [PlaylistInfo] {
        library.playlists.filter { $0.id != excluding }
    }
}

/// The More menu of an album, artist or playlist page (docs/ui.md): the collection's entries
/// (CollectionMenuItems) with what the page adds (a playlist's Rename…, Export Playlist… and Delete
/// Playlist…).
struct CollectionMoreMenu<Extra: View>: View {
    var collection: CollectionReference
    /// The playlist whose page this is, left out of Add to Playlist….
    var playlistID: Int64?
    @ViewBuilder var extra: Extra

    var body: some View {
        IconMenu(symbol: "ellipsis", size: .page, backing: .pill, label: Text("More Actions")) {
            CollectionMenuItems(collection: collection, playlistID: playlistID) { extra }
        }
    }
}

extension CollectionMoreMenu where Extra == EmptyView {
    init(collection: CollectionReference) {
        self.init(collection: collection, playlistID: nil) { EmptyView() }
    }
}

/// A collection's entries, in its page's More and its card's menu: Play Next, Play Last and Add to
/// Playlist…, then what the caller adds (a playlist page's Rename… and the rest, a card's Go to
/// Artist), then Get Info for an album or an artist.
struct CollectionMenuItems<Extra: View>: View {
    var collection: CollectionReference
    /// The playlist whose page this is, left out of Add to Playlist….
    var playlistID: Int64? = nil
    @ViewBuilder var extra: Extra
    @Environment(PlaybackStore.self) private var playback
    @Environment(Router.self) private var router

    var body: some View {
        Button("Play Next") {
            playback.enqueue(collection, next: true)
        }
        Button("Play Last") {
            playback.enqueue(collection, next: false)
        }
        AddToPlaylistMenu(collection: collection, excluding: playlistID)
        extra
        if let request = info {
            Divider()
            Button("Get Info") {
                router.infoRequest = request
            }
        }
    }

    /// Get Info for an album or an artist.
    private var info: InfoRequest? {
        switch collection {
        case .album(let id): return InfoRequest(item: .album(id: id), kind: .album, known: KnownDetails())
        case .artist(let id): return InfoRequest(item: .artist(id: id), kind: .artist, known: KnownDetails())
        default: return nil
        }
    }
}

/// A page's header: a title, an optional line under it and actions, then the page's Refresh when it
/// has one (ADR-0044); Back above them on a page opened from another (`showsBackButton`), and on the
/// Library tab's pages in the phone layout the switcher between them (`showsLibrarySwitcher`).
struct PageHeader<Actions: View>: View {
    var title: String
    var subtitle: String?
    @ViewBuilder var actions: Actions
    @Environment(\.palette) private var palette
    @Environment(\.showsBackButton) private var showsBackButton
    @Environment(\.showsLibrarySwitcher) private var showsLibrarySwitcher

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if showsBackButton {
                BackButton()
            }
            if showsLibrarySwitcher {
                LibrarySwitcher()
                    .padding(.bottom, Tokens.Space.s1)
            }
            // The actions beside the title, or under it where the page is too narrow for both: a
            // button's words are never cut.
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .lastTextBaseline, spacing: Tokens.Space.s4) {
                    titles
                    Spacer(minLength: 0)
                    buttons
                }
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    titles
                    buttons
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    private var titles: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            // A large title (Luminous: `type.text-h1`, 48 pt bold) that scrolls with the page.
            Text(title)
                .lookFont(size: Tokens.TypeScale.textH1.rounded(), weight: .bold)
                .lineLimit(2)
                .foregroundStyle(palette[Tokens.Ink.ink90])
                .accessibilityAddTraits(.isHeader)
            if let subtitle, !subtitle.isEmpty {
                Text(subtitle)
                    .typography(Tokens.TypeRoles.listSecondary)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
            }
        }
    }

    private var buttons: some View {
        // Centred on each other, whatever their baselines: capsules and circles of one height.
        HStack(alignment: .center, spacing: Tokens.Space.s2) {
            actions
            RefreshButton()
        }
        // As wide as their words, before the title takes its room.
        .layoutPriority(1)
    }
}

/// Back, at the top of a page opened from another (Jellyfesh Web's): goes back a page, as Esc does.
/// Accent text after a chevron, the chevron on the page's edge, a soft fill on hover.
struct BackButton: View {
    @Environment(Router.self) private var router
    @Environment(\.palette) private var palette
    @State private var hovering = false

    var body: some View {
        Button {
            router.back()
        } label: {
            HStack(spacing: Tokens.Space.s1) {
                Image(systemName: "chevron.left")
                    .font(.system(size: 14, weight: .semibold))
                Text("Back")
                    .lookFont(size: 15, weight: .semibold)
            }
            .foregroundStyle(palette[Tokens.Accent.accentText])
            .padding(.leading, 6)
            .padding(.trailing, Tokens.Space.s3)
            .frame(minHeight: 40)
            .background(Capsule().fill(hovering ? palette[Tokens.Line.fillHover] : .clear))
            .contentShape(Capsule())
        }
        .buttonStyle(PressStyle())
        .onHover { hovering = $0 }
        .padding(.leading, -Tokens.Space.s2)
        .help(Text("Back"))
    }
}

private struct ShowsBackButtonKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// The page was opened from another: its header starts with Back.
    var showsBackButton: Bool {
        get { self[ShowsBackButtonKey.self] }
        set { self[ShowsBackButtonKey.self] = newValue }
    }
}

extension PageHeader where Actions == EmptyView {
    init(title: String, subtitle: String? = nil) {
        self.init(title: title, subtitle: subtitle) { EmptyView() }
    }
}

/// Play (the page's one accent fill) and Shuffle (glass), as a page's actions: for a collection
/// the core plays, or for a list it has no collection for (Songs), which `play` plays.
struct PlayShuffleButtons: View {
    private let collection: CollectionReference?
    private let action: ((_ shuffle: Bool) -> Void)?
    private let disabled: Bool
    @Environment(PlaybackStore.self) private var playback

    init(collection: CollectionReference, disabled: Bool = false) {
        self.collection = collection
        self.action = nil
        self.disabled = disabled
    }

    init(disabled: Bool = false, play: @escaping (_ shuffle: Bool) -> Void) {
        self.collection = nil
        self.action = play
        self.disabled = disabled
    }

    var body: some View {
        HStack(spacing: Tokens.Space.s2) {
            Button {
                play(shuffle: false)
            } label: {
                Label("Play", systemImage: "play.fill")
            }
            .buttonStyle(.pillProminent)
            Button {
                play(shuffle: true)
            } label: {
                Label("Shuffle", systemImage: "shuffle")
            }
            .buttonStyle(.pill)
        }
        .disabled(disabled)
    }

    private func play(shuffle: Bool) {
        if let action {
            action(shuffle)
        } else if let collection {
            playback.play(collection, shuffle: shuffle)
        }
    }
}

extension View {
    /// List rows without separators or default insets, over the Misty field.
    func trackListRow() -> some View {
        listRowInsets(EdgeInsets(top: 0, leading: Tokens.Space.s4, bottom: 0, trailing: Tokens.Space.s4))
            .listRowSeparator(.hidden)
            .listRowBackground(Color.clear)
    }

    /// A list over the Misty field.
    func fieldList() -> some View {
        listStyle(.plain)
            .scrollContentBackground(.hidden)
            .clearScrollTrack()
    }
}
