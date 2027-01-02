// The sidebar sections' lists, kept for the window's life so switching sections keeps what was
// loaded. Each queries the core again when what it shows has changed (docs/core-api.md, "Long
// lists"); the order of every list is the core's (ADR-0001: no sorting in the shell).

import Foundation
import Observation

/// Home: what was added and played recently.
@MainActor
@Observable
final class HomeModel {
    static let shelfSize = 12
    /// The rows of a list in the Shelves layout, and the most a section shows in Compact, where they
    /// fill three columns (ADR-0050).
    static let listSize = 10
    static let compactSize = 12

    private let client: CoreClient
    private(set) var stats: LibraryStatistics?
    private(set) var recentAlbums: [AlbumSummary] = []
    private(set) var recentlyPlayed: [SongRow] = []
    private(set) var mostPlayed: [SongRow] = []
    /// Home's Favourites section, when the look shows it (ADR-0020).
    private(set) var favorites: [SongRow] = []
    private(set) var loaded = false
    /// What the sections were read at.
    @ObservationIgnored private var read: Revisions?

    /// When what Home shows changed last, part by part: a song that was played reads Recently Played and Most Played
    /// again, and nothing else.
    struct Revisions: Equatable {
        var songs: UInt64
        var plays: UInt64
        var favorites: UInt64
    }

    init(client: CoreClient) {
        self.client = client
    }

    func load(at now: Revisions) async {
        let before = read
        guard before != now else { return }
        read = now
        let songsMoved = before?.songs != now.songs
        if songsMoved {
            async let stats = client.stats()
            // The core orders albums by when they were added; newest first.
            async let albums = client.albums(order: .added, descending: true, offset: 0, limit: Self.shelfSize)
            self.stats = try? await stats
            recentAlbums = (try? await albums) ?? []
        }
        if songsMoved || before?.plays != now.plays {
            async let played = client.recentlyPlayed(limit: Self.compactSize)
            async let most = client.mostPlayed(limit: Self.compactSize)
            recentlyPlayed = (try? await played) ?? []
            mostPlayed = (try? await most) ?? []
        }
        if songsMoved || before?.favorites != now.favorites {
            favorites = (try? await client.favorites(offset: 0, limit: Self.compactSize)) ?? []
        }
        loaded = true
    }

    /// Reads every section again (a Refresh, ADR-0044).
    func reload(at now: Revisions) async {
        read = nil
        await load(at: now)
    }
}

/// The direction a sort starts in when the person chooses it: newest first for years and Recently
/// Added, A to Z for the others, as on Windows, Linux and Android (docs/parity.md V6). Descending
/// then flips it.
enum SortDirection {
    static func startsDescending(_ order: AlbumOrder) -> Bool {
        order == .year || order == .added
    }

    static func startsDescending(_ sort: SongSort) -> Bool {
        sort == .year || sort == .added
    }
}

/// Albums: a grid in the order the person picks, sorted by the core.
@MainActor
@Observable
final class AlbumsModel {
    private let client: CoreClient
    private(set) var order: AlbumOrder = .title
    private(set) var descending = false
    private(set) var list: PagedList<AlbumSummary>

    init(client: CoreClient) {
        self.client = client
        list = Self.makeList(client: client, order: .title, descending: false)
    }

    func setOrder(_ order: AlbumOrder, descending: Bool, revision: UInt64) async {
        guard order != self.order || descending != self.descending else { return }
        self.order = order
        self.descending = descending
        list = Self.makeList(client: client, order: order, descending: descending)
        await list.load(revision: revision)
    }

    /// The sort menu's choice: the order in the direction it starts in (`SortDirection`).
    func choose(_ order: AlbumOrder, revision: UInt64) async {
        await setOrder(order, descending: SortDirection.startsDescending(order), revision: revision)
    }

    private static func makeList(client: CoreClient, order: AlbumOrder, descending: Bool) -> PagedList<AlbumSummary> {
        PagedList(pageSize: 120) { offset, limit in
            try await client.albums(order: order, descending: descending, offset: offset, limit: limit)
        }
    }
}

/// Songs: every track, sorted by the core.
@MainActor
@Observable
final class SongsModel {
    private let client: CoreClient
    private(set) var sort: SongSort = .artist
    private(set) var descending = false
    private(set) var list: PagedList<TrackItem>
    /// The favourites' revision that the songs' hearts are of.
    @ObservationIgnored private var heartsRevision: UInt64?

    init(client: CoreClient) {
        self.client = client
        list = Self.makeList(client: client, sort: .artist, descending: false)
    }

    func setSort(_ sort: SongSort, descending: Bool, revision: UInt64) async {
        guard sort != self.sort || descending != self.descending else { return }
        self.sort = sort
        self.descending = descending
        list = Self.makeList(client: client, sort: sort, descending: descending)
        await list.load(revision: revision)
    }

    /// Reads the songs when they have changed, and else only their hearts when one was given or taken.
    func load(revision: UInt64, favorites: UInt64) async {
        let (list, hearts) = (list, heartsRevision)
        heartsRevision = favorites
        if list.loadedRevision != revision {
            await list.load(revision: revision)
        } else if hearts != favorites {
            await readHearts(of: list)
        }
    }

    /// Which of the songs read have a heart, in one question for them all.
    private func readHearts(of list: PagedList<TrackItem>) async {
        let tracks = list.items.compactMap(\.track)
        guard !tracks.isEmpty, let given = try? await client.favoriteTracks(among: tracks) else { return }
        list.revise { item in
            let favorite = item.track.map { given.contains($0) } == true
            defer { item.favorite = favorite }
            return item.favorite != favorite
        }
    }

    /// The sort menu's choice: the order in the direction it starts in (`SortDirection`).
    func choose(_ sort: SongSort, revision: UInt64) async {
        await setSort(sort, descending: SortDirection.startsDescending(sort), revision: revision)
    }

    /// Every song in the library in the page's order (`Collection::Songs`): the core plays them
    /// all, however many are loaded here.
    var collection: CollectionReference {
        .songs(sort: sort, descending: descending)
    }

    /// Play and Shuffle on the Songs page: every song, in this order or shuffled by the core.
    func playAll(shuffle: Bool, on playback: PlaybackStore) {
        guard !list.items.isEmpty else { return }
        playback.play(collection, shuffle: shuffle)
    }

    /// A row: every song in this order, from the row (its place in the page's order).
    func play(from index: Int, on playback: PlaybackStore) {
        playback.play(collection, from: index)
    }

    private static func makeList(client: CoreClient, sort: SongSort, descending: Bool) -> PagedList<TrackItem> {
        PagedList(pageSize: 200) { offset, limit in
            let songs = try await client.songs(SongQuery(offset: offset, limit: limit, sort: sort, descending: descending))
            return await TrackItem.rows(of: songs, from: offset, client: client)
        }
    }
}

/// The lists behind the sidebar sections.
@MainActor
final class LibraryPages {
    let home: HomeModel
    let albums: AlbumsModel
    let artists: PagedList<ArtistSummary>
    let songs: SongsModel
    let favorites: PagedList<TrackItem>

    init(client: CoreClient) {
        home = HomeModel(client: client)
        albums = AlbumsModel(client: client)
        songs = SongsModel(client: client)
        artists = PagedList(pageSize: 200) { offset, limit in
            try await client.artists(offset: offset, limit: limit)
        }
        favorites = PagedList(pageSize: 200) { offset, limit in
            try await client.favorites(offset: offset, limit: limit).enumerated().map { place, row in
                TrackItem(row: row, id: row.track.key, place: offset + place)
            }
        }
    }
}
