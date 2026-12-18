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

    var canPlay: Bool { playable && !missing && track != nil }

    /// Its main action (double-click, Return, VoiceOver's default action) opens its link: it
    /// cannot play here and has one.
    var opensLink: Bool { ServiceLink.isMainAction(canPlay: canPlay, link: link) }
}

extension TrackItem {
    init(song: Song, favorite: Bool? = nil, numbered: Bool = false) {
        self.init(id: "t\(song.id)", track: song.reference, title: song.title, artist: song.artist,
                  album: song.album, durationMs: song.durationMs, artwork: song.artworkHash.map(ArtworkSource.hash),
                  number: numbered ? song.trackNumber : nil, favorite: favorite, albumID: song.albumID,
                  path: song.path)
    }

    init(row: SongRow, id: String) {
        self.init(id: id, track: row.track, title: row.title, artist: row.artist, album: row.album,
                  durationMs: row.durationMs, artwork: ArtworkSource(hash: row.artworkHash, location: row.artwork),
                  favorite: row.favorite, missing: row.missing, link: row.link)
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
    static let heart: CGFloat = 32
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
    @Environment(\.effects) private var effects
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
        Group {
            if style.showsAlbum, let album = albumName {
                // The album's own column needs 720 pt of row width; narrower, it follows the artist.
                ViewThatFits(in: .horizontal) {
                    columns(album: album)
                        .frame(minWidth: RowColumns.albumFrom, idealWidth: RowColumns.albumFrom, maxWidth: .infinity)
                    columns(album: nil)
                }
            } else {
                columns(album: nil)
            }
        }
        // The look's density, never shorter than the artwork with a little room.
        .frame(height: max(look.spacing(Tokens.Player.rowHeight), 44))
        .opacity(item.canPlay || item.track == nil ? 1 : 0.45)
        .background {
            RoundedRectangle(cornerRadius: look.radius(Tokens.Radius.rMd), style: .continuous)
                .fill(rowFill)
                .padding(.horizontal, -Tokens.Space.s2)
        }
        .contentShape(Rectangle())
        .onHover { hovering = $0 }
        .animation(Motion.unless(!effects.animates, Motion.hover), value: hovering)
        .animation(Motion.unless(!effects.animates, Motion.hover), value: revealed)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(accessibilityText))
        .accessibilityAddTraits(isCurrent ? .isSelected : [])
        // The row is one element for VoiceOver, so its heart and names are actions too.
        .modifier(OptionalAccessibilityAction(
            name: favorite == true ? Text("Remove from Favourites") : Text("Add to Favourites"), action: heartToggle))
        .modifier(OptionalAccessibilityAction(name: Text("Go to Album"), action: albumLink))
        .modifier(OptionalAccessibilityAction(name: Text("Go to Artist"), action: artistLink))
        .task(id: favoriteLookup) {
            guard let lookup = favoriteLookup else { return }
            let client = library.client
            if let favorite = try? await client.isFavorite(lookup.track) {
                asked = FavoriteAnswer(track: lookup.track, favorite: favorite)
            }
        }
    }

    /// The columns, with the album in a column of its own or after the artist.
    private func columns(album: String?) -> some View {
        HStack(spacing: Tokens.Space.s3) {
            leading
            if let album {
                TitleAlbumColumns(spacing: Tokens.Space.s3) {
                    titleAndNames(inlineAlbum: nil)
                    NameLink(text: album, open: albumLink)
                        .typography(Tokens.TypeRoles.listSecondary)
                        .foregroundStyle(palette[Tokens.Ink.ink70])
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            } else {
                titleAndNames(inlineAlbum: style.showsAlbum ? albumName : nil)
            }
            HStack(spacing: RowColumns.gap) {
                heartSlot
                if !phoneRows {
                    Text(item.durationMs.map { TimeText.from(milliseconds: $0) } ?? "")
                        .typography(Tokens.TypeRoles.listSecondary)
                        .monospacedDigit()
                        .foregroundStyle(palette[Tokens.Ink.ink50])
                        .lineLimit(1)
                        .frame(width: RowColumns.length, alignment: .trailing)
                }
                moreSlot
            }
        }
    }

    /// The title (with the Downloaded mark, and why the song cannot play) over the artist, the
    /// album when it has no column of its own, and the other sources that have it.
    private func titleAndNames(inlineAlbum: String?) -> some View {
        VStack(alignment: .leading, spacing: 1) {
            HStack(spacing: Tokens.Space.s1) {
                Text(title)
                    .typography(Tokens.TypeRoles.listTitle)
                    .foregroundStyle(palette[isCurrent ? Tokens.Accent.accentText : Tokens.Ink.ink90])
                    .lineLimit(1)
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
            names(inlineAlbum: inlineAlbum)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// "Artist · Album · Also in …", the artist and the album opening their pages.
    @ViewBuilder private func names(inlineAlbum: String?) -> some View {
        let artist = item.artist?.nilIfEmpty
        if artist != nil || inlineAlbum != nil || item.alsoIn != nil {
            HStack(spacing: 0) {
                if let artist {
                    NameLink(text: artist, open: artistLink)
                        .layoutPriority(1)
                }
                if let inlineAlbum {
                    if artist != nil {
                        Text(verbatim: " · ")
                    }
                    NameLink(text: inlineAlbum, open: albumLink)
                }
                if let alsoIn = item.alsoIn {
                    Text(verbatim: (artist != nil || inlineAlbum != nil ? " · " : "") + alsoIn)
                        .lineLimit(1)
                        .layoutPriority(-1)
                }
            }
            .typography(Tokens.TypeRoles.listSecondary)
            .foregroundStyle(palette[Tokens.Ink.ink70])
            .lineLimit(1)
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

    /// Hover `fill`; the playing row `accent-soft`.
    private var rowFill: Color {
        if isCurrent { return palette[Tokens.Accent.accentSoft] }
        return hovering ? palette[Tokens.Line.fill] : .clear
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

    /// Asked of the core when the row doesn't carry the mark, and again whenever the library moves.
    private var favoriteLookup: FavoriteLookup? {
        guard heartShown, item.favorite == nil, let track = item.track else { return nil }
        return FavoriteLookup(track: track, revision: library.revision)
    }

    /// The heart, or its place for a song that cannot be a favourite, so the columns line up.
    @ViewBuilder private var heartSlot: some View {
        if showsHeart {
            if heartShown {
                FavoriteHeart(favorite: favorite, title: title, toggle: heartToggle)
                    .focused($focus, equals: .heart)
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
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(palette[Tokens.Ink.ink90])
                            .frame(width: 28, height: 28)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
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
                        .buttonStyle(PressScaleStyle(scale: 0.92))
                        .focused($focus, equals: .play)
                        .accessibilityLabel(Text("Play \(title)"))
                        .help(Text("Play \(title)"))
                    }
                }
        }
    }

    /// More, or its place while it is hidden.
    @ViewBuilder private var moreSlot: some View {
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

/// The title column and the album column, 1.4 parts to 1 (RowColumns.split).
private struct TitleAlbumColumns: Layout {
    var spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let sizes = subviews.map { $0.sizeThatFits(.unspecified) }
        let height = sizes.map(\.height).max() ?? 0
        let ideal = sizes.map(\.width).reduce(0, +) + spacing * CGFloat(max(subviews.count - 1, 0))
        return CGSize(width: proposal.width ?? ideal, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let widths = RowColumns.split(bounds.width, spacing: spacing)
        var x = bounds.minX
        for (index, subview) in subviews.enumerated() {
            let width = index == 0 ? widths.title : widths.album
            subview.place(at: CGPoint(x: x, y: bounds.midY), anchor: .leading,
                          proposal: ProposedViewSize(width: width, height: bounds.height))
            x += width + spacing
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

/// A song's heart (rows, the player bar, the capsule): an outline until the song is a favourite,
/// then filled in `accent-text`; a soft circle under the pointer. Hidden until the mark is known;
/// VoiceOver hears the song's name.
struct FavoriteHeart: View {
    var favorite: Bool?
    var title: String
    var toggle: (() -> Void)?

    @Environment(\.palette) private var palette
    @State private var hovering = false

    var body: some View {
        let on = favorite == true
        Button {
            toggle?()
        } label: {
            Image(systemName: on ? "heart.fill" : "heart")
                .font(.system(size: 13, weight: .medium))
                .foregroundStyle(palette[on ? Tokens.Accent.accentText : (hovering ? Tokens.Ink.ink90 : Tokens.Ink.ink50)])
                .frame(width: RowColumns.heart, height: RowColumns.heart)
                .background(Circle().fill(hovering && toggle != nil ? palette[Tokens.Line.fillHover] : .clear))
                .contentShape(Circle())
        }
        .buttonStyle(PressScaleStyle(scale: 0.9))
        .disabled(toggle == nil)
        .opacity(favorite == nil ? 0 : 1)
        .onHover { hovering = $0 }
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
        router.showNowPlaying(false, reduceMotion: true)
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
            router.showNowPlaying(false, reduceMotion: true)
            let artist = SourcePage.artist(plugin: plugin, id: artistID, name: item.artist)
            router.open(.browse(plugin: plugin, node: artistID, title: artist.title, item: artist))
            return
        }
        guard let name = item.artist else { return }
        router.showNowPlaying(false, reduceMotion: true)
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
    static let moreSide: CGFloat = 28
}

/// More (…), which opens the same menu as the row's or card's right-click (docs/ui.md, "Rows and
/// cards"): a 28 pt circle, filled on hover; on a cover it is a glass circle, so it reads over the
/// artwork. VoiceOver and the tooltip say "More for {title}".
struct MoreMenuButton<Items: View>: View {
    var title: String
    /// Over a card's cover.
    var onCover = false
    @ViewBuilder var items: Items

    @Environment(\.palette) private var palette
    @State private var hovering = false

    var body: some View {
        Menu {
            items
        } label: {
            let glyph = Image(systemName: "ellipsis")
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(palette[hovering || onCover ? Tokens.Ink.ink90 : Tokens.Ink.ink70])
                .frame(width: RowControl.moreSide, height: RowControl.moreSide)
            if onCover {
                glyph
                    .surface(in: Circle())
                    .contentShape(Circle())
            } else {
                glyph
                    .background(Circle().fill(hovering ? palette[Tokens.Line.fillHover] : .clear))
                    .contentShape(Circle())
            }
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        .onHover { hovering = $0 }
        .accessibilityLabel(Text("More for \(title)"))
        .help(Text("More for \(title)"))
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
        Menu {
            CollectionMenuItems(collection: collection, playlistID: playlistID) { extra }
        } label: {
            Label("More", systemImage: "ellipsis")
        }
        .menuStyle(.button)
        .buttonStyle(.bordered)
        .controlSize(.large)
        .fixedSize()
        .accessibilityLabel(Text("More Actions"))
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
            HStack(alignment: .lastTextBaseline, spacing: Tokens.Space.s4) {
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
                Spacer(minLength: 0)
                actions
                RefreshButton()
            }
        }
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
        .buttonStyle(PressScaleStyle(scale: 0.97))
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
            .buttonStyle(PillButtonStyle(prominent: true))
            Button {
                play(shuffle: true)
            } label: {
                Label("Shuffle", systemImage: "shuffle")
            }
            .buttonStyle(PillButtonStyle(prominent: false))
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

/// A capsule button with a glyph and a label: accent-filled, or on a Mist surface.
struct PillButtonStyle: ButtonStyle {
    var prominent: Bool

    func makeBody(configuration: Configuration) -> some View {
        PillButtonBody(configuration: configuration, prominent: prominent)
    }
}

private struct PillButtonBody: View {
    let configuration: ButtonStyleConfiguration
    let prominent: Bool
    @State private var hovering = false
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        let shape = Capsule()
        let label = configuration.label
            .lookFont(size: 13, weight: .semibold)
            .padding(.horizontal, 18)
            .frame(minWidth: 96, minHeight: 36)
            .contentShape(shape)
        Group {
            if prominent {
                label
                    .foregroundStyle(palette[Tokens.Accent.onAccent])
                    .background(shape.fill(palette[configuration.isPressed
                        ? Tokens.Accent.accentPress
                        : (hovering ? Tokens.Accent.accentHover : Tokens.Accent.accent)]))
            } else {
                label
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                    .surface(in: shape)
                    .overlay(shape.fill(palette[Tokens.Ink.ink06]).opacity(hovering ? 1 : 0))
            }
        }
        .scaleEffect(configuration.isPressed ? 0.96 : 1)
        .opacity(isEnabled ? 1 : 0.4)
        .animation(Motion.unless(!effects.animates, Motion.press), value: configuration.isPressed)
        .animation(Motion.unless(!effects.animates, Motion.hover), value: hovering)
        .onHover { hovering = $0 }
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
    }
}
