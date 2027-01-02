// The library as the core reports it: its revision (every list queries again when it moves),
// folders, scans, playlists and favourites, and the commands that change them.

import Foundation
import Observation

/// A New Playlist… waiting for its name: the window asks for one before anything is created
/// (docs/ui.md). `contents` is what the playlist starts with: no songs (`.tracks([])`), the songs
/// chosen, or an album, artist or playlist page's songs.
struct NewPlaylistRequest: Identifiable, Equatable {
    let id = UUID()
    var contents: CollectionReference
}

@MainActor
@Observable
final class LibraryStore {
    /// Rows per query when a whole collection is read (`tracks(of:)`).
    static let pageSize = 500
    /// At most this many songs go into a playlist at once.
    static let trackLimit = 100_000

    let client: CoreClient
    private let tracker: CommandTracker
    private let toasts: ToastCenter
    /// Keeps chosen folders reachable in the sandboxed (Mac App Store) build; nil elsewhere.
    @ObservationIgnored var folderAccess: FolderAccess?

    /// Grows whenever the catalogue, a playlist, a favourite or a play count changes.
    private(set) var revision: UInt64 = 0
    /// When each part of it changed last. A list is read again when what it shows has moved, and not for a song that was
    /// played (docs/core-api.md, "Long lists"); each is told by itself, so that only who shows it hears of it.
    private(set) var songsRevision: UInt64 = 0
    private(set) var playlistsRevision: UInt64 = 0
    private(set) var favoritesRevision: UInt64 = 0
    private(set) var playsRevision: UInt64 = 0
    private(set) var scanning = false
    /// The latest scan progress or result.
    private(set) var scan: ScanState?
    private(set) var roots: [String] = []
    private(set) var stats: LibraryStatistics?
    private(set) var playlists: [PlaylistInfo] = []
    /// A playlist created from this window, to open when the core names it.
    private(set) var createdPlaylist: Int64?
    /// The New Playlist… whose name the window is asking for.
    private(set) var newPlaylist: NewPlaylistRequest?
    /// The CSV import the import sheet follows (ADR-0031): "Finding Songs…" while it searches,
    /// then what it found.
    private(set) var playlistImport: PlaylistImportProgress?

    @ObservationIgnored private var pendingCreate: CommandID?
    /// The import started here, whose progress the sheet shows.
    @ObservationIgnored private var pendingImport: CommandID?
    /// What goes into a playlist being made once the core names it, by the command making it: a
    /// source's album or playlist (New Playlist… on its card or page), whose songs the core reads.
    @ObservationIgnored private var contentsToAdd: [CommandID: CollectionReference] = [:]
    @ObservationIgnored private var loadedRevision: UInt64?

    init(client: CoreClient, tracker: CommandTracker, toasts: ToastCenter) {
        self.client = client
        self.tracker = tracker
        self.toasts = toasts
    }

    // MARK: Events

    func apply(revision value: UInt64) {
        guard value != revision else { return }
        revision = value
        let now = client.libraryRevisions() ?? LibraryRevisions(all: value)
        if songsRevision != now.songs { songsRevision = now.songs }
        if playlistsRevision != now.playlists { playlistsRevision = now.playlists }
        if favoritesRevision != now.favorites { favoritesRevision = now.favorites }
        if playsRevision != now.plays { playsRevision = now.plays }
        Task { await refresh() }
    }

    func apply(scanning value: Bool) {
        scanning = value
    }

    func apply(scan state: ScanState) {
        scan = state
        if case .progress = state {
            scanning = true
        } else {
            scanning = false
            Task { await refresh() }
        }
    }

    func playlistCreated(request: CommandID, id: Int64) {
        if let contents = contentsToAdd.removeValue(forKey: request) {
            add(contents, toPlaylist: id)
        }
        guard request == pendingCreate else { return }
        pendingCreate = nil
        createdPlaylist = id
    }

    /// A playlist another command makes (Save as Playlist…) opens, too, when the core names it.
    func expectPlaylist(from request: CommandID) {
        pendingCreate = request
    }

    func consumeCreatedPlaylist() -> Int64? {
        defer { createdPlaylist = nil }
        return createdPlaylist
    }

    /// Folders, counts and playlists, queried again when they moved.
    func refresh(force: Bool = false) async {
        let current = max(songsRevision, playlistsRevision)
        guard force || loadedRevision != current else { return }
        loadedRevision = current
        async let roots = client.roots()
        async let stats = client.stats()
        async let playlists = client.playlists()
        if let value = try? await roots { self.roots = value }
        if let value = try? await stats { self.stats = value }
        if let value = try? await playlists { self.playlists = value }
    }

    var isEmpty: Bool { (stats?.tracks ?? 0) == 0 && roots.isEmpty }

    // MARK: Folders

    func addFolder(_ path: String) {
        send(.addRoot(path: path))
    }

    /// A folder chosen in the open panel: kept reachable on later launches where the build is
    /// sandboxed, and added.
    func addFolder(_ url: URL) {
        folderAccess?.remember(url)
        addFolder(url.path)
    }

    func removeFolder(_ path: String) {
        folderAccess?.forget(path)
        send(.removeRoot(path: path))
    }

    func rescan() {
        send(.rescan)
    }

    // MARK: Playlists

    @discardableResult
    func createPlaylist(name: String, tracks: [TrackReference] = []) -> CommandID {
        let request = send(.createPlaylist(name: name, tracks: tracks))
        pendingCreate = request
        return request
    }

    /// New Playlist…: asks for the name first (the window shows the question), then makes the
    /// playlist with `contents`.
    func askForNewPlaylist(with contents: CollectionReference = .tracks([])) {
        newPlaylist = NewPlaylistRequest(contents: contents)
    }

    /// The name was given: makes the playlist. A blank name gives the default one.
    func createNewPlaylist(named name: String) {
        guard let request = newPlaylist else { return }
        newPlaylist = nil
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let title = trimmed.isEmpty ? String(localized: "New Playlist") : trimmed
        switch request.contents {
        case .tracks(let tracks):
            createPlaylist(name: title, tracks: tracks)
            return
        case .source, .likedSongs:
            // The core reads a source's songs: the playlist is made, then they are added to it.
            let making = createPlaylist(name: title)
            contentsToAdd[making] = request.contents
            return
        default:
            break
        }
        Task { [weak self] in
            guard let self else { return }
            do {
                let tracks = try await self.tracks(of: request.contents)
                self.createPlaylist(name: title, tracks: tracks)
            } catch {
                self.toasts.show(CoreClientError.describe(error))
            }
        }
    }

    /// The question was dismissed: nothing is made.
    func cancelNewPlaylist() {
        newPlaylist = nil
    }

    func renamePlaylist(_ id: Int64, to name: String) {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        send(.renamePlaylist(id: id, name: trimmed))
    }

    func deletePlaylist(_ id: Int64) {
        send(.deletePlaylist(id: id))
    }

    func add(_ tracks: [TrackReference], toPlaylist id: Int64) {
        guard !tracks.isEmpty else { return }
        send(.addToPlaylist(id: id, tracks: tracks))
    }

    /// Add to Playlist… for songs, or for a whole album, artist or playlist: a library collection's
    /// songs are read first, in its order; a source's album or playlist goes to the core, which
    /// reads its songs through the source (`addCollectionToPlaylist`).
    func add(_ collection: CollectionReference, toPlaylist id: Int64) {
        switch collection {
        case .tracks(let tracks):
            add(tracks, toPlaylist: id)
            return
        case .source, .likedSongs:
            send(.addCollectionToPlaylist(id: id, collection: collection))
            return
        default:
            break
        }
        Task { [weak self] in
            guard let self else { return }
            do {
                let tracks = try await self.tracks(of: collection)
                self.add(tracks, toPlaylist: id)
            } catch {
                self.toasts.show(CoreClientError.describe(error))
            }
        }
    }

    /// A library collection's tracks in its order (the core's queries page them). A source's
    /// containers have none here: the core plays them and adds them to playlists itself.
    func tracks(of collection: CollectionReference) async throws -> [TrackReference] {
        let client = self.client
        switch collection {
        case .tracks(let tracks):
            return tracks
        case .album(let id):
            return try await client.albumSongs(albumID: id).map(\.reference)
        case .artist(let id):
            let songs: [Song] = try await Self.everyPage { offset, limit in
                try await client.songs(SongQuery(offset: offset, limit: limit, sort: .album, artistID: id))
            }
            return songs.map(\.reference)
        case .playlist(let id):
            let rows: [PlaylistRow] = try await Self.everyPage { offset, limit in
                try await client.playlistEntries(id: id, offset: offset, limit: limit)
            }
            return rows.map(\.row.track)
        case .favorites:
            let rows: [SongRow] = try await Self.everyPage { offset, limit in
                try await client.favorites(offset: offset, limit: limit)
            }
            return rows.map(\.track)
        case .songs(let sort, let descending):
            let songs: [Song] = try await Self.everyPage { offset, limit in
                try await client.songs(SongQuery(offset: offset, limit: limit, sort: sort, descending: descending))
            }
            return songs.map(\.reference)
        case .source, .likedSongs:
            return []
        }
    }

    /// Every page of a paged query, in order, up to `trackLimit` rows.
    private static func everyPage<Item>(
        _ fetch: (_ offset: Int, _ limit: Int) async throws -> [Item]
    ) async throws -> [Item] {
        var items: [Item] = []
        var page: [Item] = []
        repeat {
            page = try await fetch(items.count, pageSize)
            items.append(contentsOf: page)
        } while page.count == pageSize && items.count < trackLimit
        return items
    }

    // MARK: Lookups for a song's menu

    /// A library track, for what its row does not carry (its album, its file).
    func song(id: Int64) async -> Song? {
        try? await client.song(id: id)
    }

    /// The library's artist with this name (Go to Artist): songs carry only the artist's name.
    func artist(named name: String) async -> ArtistSummary? {
        guard !name.isEmpty, let found = try? await client.searchLibrary(name, limit: 25) else { return nil }
        return found.artists.first { $0.name.localizedCaseInsensitiveCompare(name) == .orderedSame }
    }

    func removeEntries(_ entries: [Int64], fromPlaylist id: Int64) {
        guard !entries.isEmpty else { return }
        send(.removeFromPlaylist(id: id, entries: entries))
    }

    /// Moves a playlist entry; indices as SwiftUI's `onMove` gives them.
    func moveEntry(from: Int, to: Int, in rows: [PlaylistRow], playlist id: Int64) {
        guard rows.indices.contains(from) else { return }
        let destination = to > from ? to - 1 : to
        guard destination != from else { return }
        send(.movePlaylistEntry(id: id, entry: rows[from].entryID, to: UInt32(clamping: destination)))
    }

    /// Import Playlist…: an M3U, M3U8 or CSV file becomes a playlist, which opens once the core
    /// names it. A CSV import reports its progress and result (`playlistImport`).
    func importPlaylist(_ path: String) {
        let id = client.send(.importPlaylist(path: path))
        tracker.watch(id) { [weak self] message in
            guard let self else { return }
            if self.playlistImport?.request == id {
                self.playlistImport = nil
            }
            self.toasts.show(message)
        }
        pendingCreate = id
        pendingImport = id
    }

    /// A CSV import's progress, for the import started here.
    func apply(importProgress progress: PlaylistImportProgress) {
        guard progress.request == pendingImport || progress.request == playlistImport?.request else { return }
        playlistImport = progress
    }

    /// Cancel, while the import searches: the songs found so far make the playlist, and the result
    /// follows.
    func cancelPlaylistImport() {
        guard let progress = playlistImport, !progress.finished else { return }
        send(.cancelPlaylistImport(request: progress.request))
    }

    /// Done, after an import.
    func dismissPlaylistImport() {
        playlistImport = nil
        pendingImport = nil
    }

    func exportPlaylist(_ id: Int64, to path: String) async {
        do {
            try await client.exportPlaylist(id: id, to: path)
        } catch {
            toasts.show(CoreClientError.describe(error))
        }
    }

    // MARK: Favourites

    func setFavorite(_ track: TrackReference, _ favorite: Bool) {
        send(.setFavorite(track, favorite: favorite))
    }

    @discardableResult
    private func send(_ command: CoreCommand) -> CommandID {
        let id = client.send(command)
        tracker.watch(id) { [weak self] message in
            self?.toasts.show(message)
        }
        return id
    }
}

extension CoreClientError {
    /// A message for any error a query throws.
    static func describe(_ error: Error) -> String {
        (error as? CoreClientError)?.errorDescription ?? error.localizedDescription
    }
}
