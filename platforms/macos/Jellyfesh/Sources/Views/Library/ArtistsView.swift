// Artists, a page at a time in the core's order, then each signed-in source's followed artists,
// read-only, as Favourites shows its likes (docs/ui.md, "Albums and Artists"); and an artist's
// page: their albums and songs.

import SwiftUI

struct ArtistsView: View {
    @Environment(AppModel.self) private var model
    @Environment(LibraryStore.self) private var library
    @Environment(PlaybackStore.self) private var playback
    @Environment(SourceLibraryStore.self) private var sourceLibrary
    @Environment(\.palette) private var palette

    var body: some View {
        let list = model.pages.artists
        let followed = sourceLibrary.sections(.likedArtists)
        let empty = list.items.isEmpty && (list.loadedRevision != nil || list.error != nil)
        List {
            PageHeader(title: String(localized: "Artists"), subtitle: subtitle)
                .padding(.vertical, Tokens.Space.s4)
                .trackListRow()
            ForEach(Array(list.items.enumerated()), id: \.element.id) { index, artist in
                PageRow(route: .artist(artist)) { _, _ in
                    HStack(spacing: Tokens.Space.s3) {
                        Image(systemName: "music.mic")
                            .font(.system(size: 15))
                            .foregroundStyle(palette[Tokens.Ink.ink50])
                            .frame(width: 40, height: 40)
                            .background(Circle().fill(palette[Tokens.Ink.ink06]))
                        VStack(alignment: .leading, spacing: 1) {
                            Text(artist.name.isEmpty ? String(localized: "Unknown Artist") : artist.name)
                                .typography(Tokens.TypeRoles.listTitle)
                                .foregroundStyle(palette[Tokens.Ink.ink90])
                                .lineLimit(1)
                            Text(CountText.songs(Int(artist.trackCount)))
                                .typography(Tokens.TypeRoles.listSecondary)
                                .foregroundStyle(palette[Tokens.Ink.ink70])
                        }
                        Spacer(minLength: 0)
                    }
                    .frame(height: Tokens.Player.rowHeight)
                }
                .comesIn(index)
                .trackListRow()
                .contextMenu {
                    Button("Play") { playback.play(.artist(id: artist.id)) }
                    Button("Shuffle") { playback.play(.artist(id: artist.id), shuffle: true) }
                    Divider()
                    Button("Play Next") { playback.enqueue(.artist(id: artist.id), next: true) }
                    Button("Play Last") { playback.enqueue(.artist(id: artist.id), next: false) }
                    AddToPlaylistMenu(collection: .artist(id: artist.id))
                }
                .onAppear { list.rowAppeared(artist) }
            }
            // No artists in the library, above the sources' followed artists.
            if empty && !followed.isEmpty {
                emptyState(error: list.error)
                    .trackListRow()
                    .selectionDisabled()
            }
            ForEach(followed) { source in
                SourceLibrarySection(source: source)
                    .trackListRow()
                    .selectionDisabled()
            }
        }
        .fieldList()
        .overlay {
            if empty && followed.isEmpty {
                emptyState(error: list.error)
            }
        }
        .onAppear {
            sourceLibrary.pageOpened(.artists)
        }
        .pageTitle(Text("Artists"))
        // Refresh (ADR-0044): the artists read again, and the sources' followed artists asked for
        // again.
        .pageRefresh(.artists, reload: {
            Task { await list.reload(revision: library.revision) }
        })
        .task(id: library.revision) {
            await list.load(revision: library.revision)
        }
    }

    private var subtitle: String? {
        guard let count = library.stats?.artists, count > 0 else { return nil }
        return CountText.artists(Int(count))
    }

    private func emptyState(error: String?) -> some View {
        EmptyState(title: "No Artists Yet", symbol: "music.mic",
                   message: "Add a music folder to see your artists here.", error: error) {
            AddMusicFolderButton()
        }
    }
}

struct ArtistDetailView: View {
    var artist: ArtistSummary

    @Environment(LibraryStore.self) private var library
    @Environment(PlaybackStore.self) private var playback
    @State private var albums: [AlbumSummary] = []
    @State private var songs: [Song] = []
    @State private var favorites = Set<TrackReference>()
    @State private var error: String?
    /// Refreshes so far: each reads the page again.
    @State private var reloads = 0

    private let columns = [
        GridItem(.adaptive(minimum: 150, maximum: 200), spacing: Tokens.Space.s5, alignment: .top),
    ]

    var body: some View {
        let items = songs.map { TrackItem(song: $0, favorite: favorites.contains($0.reference)) }
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s7) {
                // The library has no pictures of artists: the circle keeps their place.
                CollectionHeader(
                    artwork: nil,
                    placeholder: "music.mic",
                    round: true,
                    kind: String(localized: "Artist"),
                    title: artist.name.isEmpty ? String(localized: "Unknown Artist") : artist.name,
                    facts: CountText.joined([
                        albums.isEmpty ? nil : CountText.albums(albums.count),
                        songs.isEmpty ? nil : CountText.songs(songs.count),
                    ])
                ) {
                    PlayShuffleButtons(collection: .artist(id: artist.id), disabled: songs.isEmpty)
                    CollectionMoreMenu(collection: .artist(id: artist.id))
                        .disabled(songs.isEmpty)
                }
                if !albums.isEmpty {
                    VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                        SectionTitle("Albums")
                        LazyVGrid(columns: columns, alignment: .leading, spacing: Tokens.Space.s6) {
                            ForEach(Array(albums.enumerated()), id: \.element.id) { index, album in
                                AlbumCard(album: album)
                                    .comesIn(index, covers: true)
                            }
                        }
                    }
                }
                if !items.isEmpty {
                    VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                        SectionTitle("Songs")
                        TrackStack(items: items, comesAfter: min(albums.count, 4)) { index in
                            // The rows as shown, so the queue matches the page.
                            playback.play(.tracks(items.compactMap(\.track)), from: index)
                        }
                        .surfaceCard()
                    }
                }
                if let error {
                    Text(error)
                        .foregroundStyle(.secondary)
                }
            }
            .pagePadding()
        }
        .clearScrollTrack()
        .pageTitle(Text(artist.name))
        // Refresh (ADR-0044): the artist's albums and songs read again.
        .pageRefresh(.artist(id: artist.id), reload: { reloads += 1 })
        .task(id: PageReads(revision: library.revision, reloads: reloads)) {
            await load()
        }
    }

    private func load() async {
        let client = library.client
        do {
            async let albumList = client.artistAlbums(artistID: artist.id)
            async let songList = client.songs(SongQuery(offset: 0, limit: 500, sort: .album, artistID: artist.id))
            albums = try await albumList
            songs = try await songList
            favorites = (try? await client.favoriteTracks(among: songs.map(\.reference))) ?? []
            error = nil
        } catch {
            self.error = CoreClientError.describe(error)
        }
    }
}
