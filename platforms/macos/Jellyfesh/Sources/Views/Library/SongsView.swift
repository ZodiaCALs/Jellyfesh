// Songs: Play and Shuffle for every song, then every track, sorted by the core, a page at a time
// as the list scrolls. Play, Shuffle and a row play every song in the library in the page's order
// (`Collection::Songs`), not only the rows loaded. And Favourites: the songs marked with the heart.

import SwiftUI

struct SongsView: View {
    @Environment(AppModel.self) private var model
    @Environment(LibraryStore.self) private var library
    @Environment(PlaybackStore.self) private var playback
    @State private var selection = Set<TrackItem.ID>()

    private var songs: SongsModel { model.pages.songs }

    var body: some View {
        let list = songs.list
        List(selection: $selection) {
            PageHeader(title: String(localized: "Songs"), subtitle: subtitle) {
                HStack(spacing: Tokens.Space.s2) {
                    PlayShuffleButtons(disabled: list.items.isEmpty) { shuffle in
                        songs.playAll(shuffle: shuffle, on: playback)
                    }
                    if !list.items.isEmpty {
                        sortMenu
                    }
                }
            }
            .padding(.vertical, Tokens.Space.s4)
            .trackListRow()
            .selectionDisabled()
            ForEach(list.items) { item in
                ListedTrackRow(item: item, selected: selection.contains(item.id)) { songs.play(from: $0, on: playback) }
                    .comesIn(item.place)
                    .trackListRow()
                    .tag(item.id)
                    .onAppear { list.rowAppeared(index: item.place) }
            }
        }
        .fieldList()
        .trackListActions({ list.items }) { songs.play(from: $0.place, on: playback) }
        .overlay {
            if list.items.isEmpty, list.loadedRevision != nil || list.error != nil {
                EmptyState(title: "No Songs Yet", symbol: "music.note",
                           message: "Add a music folder to see your songs here.", error: list.error) {
                    AddMusicFolderButton()
                }
            }
        }
        .pageTitle(Text("Songs"))
        // Refresh (ADR-0044): the songs read again.
        .pageRefresh(.songs, reload: {
            Task { await list.reload(revision: library.songsRevision) }
        })
        .reads(at: [library.songsRevision, library.favoritesRevision]) {
            await songs.load(revision: library.songsRevision, favorites: library.favoritesRevision)
        }
    }

    private var subtitle: String? {
        guard let count = library.stats?.tracks, count > 0 else { return nil }
        return CountText.songs(Int(count))
    }

    /// Sort, after Play and Shuffle as on the web: the orders and Descending.
    private var sortMenu: some View {
        PillMenu {
            Picker("Sort By", selection: Binding(
                get: { songs.sort },
                set: { sort in Task { @MainActor in await songs.choose(sort, revision: library.songsRevision) } }
            )) {
                Text("Title").tag(SongSort.title)
                Text("Artist").tag(SongSort.artist)
                Text("Album").tag(SongSort.album)
                Text("Year").tag(SongSort.year)
                Text("Recently Added").tag(SongSort.added)
            }
            .pickerStyle(.inline)
            Toggle("Descending", isOn: Binding(
                get: { songs.descending },
                set: { value in Task { @MainActor in await songs.setSort(songs.sort, descending: value, revision: library.songsRevision) } }
            ))
        } words: {
            Label("Sort", systemImage: "arrow.up.arrow.down")
        }
        .help(Text("Sort Songs"))
    }
}

struct FavoritesView: View {
    @Environment(AppModel.self) private var model
    @Environment(LibraryStore.self) private var library
    @Environment(PlaybackStore.self) private var playback
    @Environment(SourceLibraryStore.self) private var sourceLibrary
    @State private var selection = Set<TrackItem.ID>()

    var body: some View {
        let list = model.pages.favorites
        // Whose heart was given, and what the library says of them.
        let revision = max(library.favoritesRevision, library.songsRevision)
        // "No Favourites Yet": no song has the heart and no source likes anything.
        let empty = list.items.isEmpty && !sourceLibrary.anyLiked && (list.loadedRevision != nil || list.error != nil)
        List(selection: $selection) {
            PageHeader(title: String(localized: "Favourites"),
                       subtitle: list.items.isEmpty ? nil : CountText.songs(list.items.count)) {
                HStack(spacing: Tokens.Space.s2) {
                    PlayShuffleButtons(collection: .favorites, disabled: list.items.isEmpty)
                    // Radio (ADR-0035): songs like the liked ones, here and in the sources.
                    RadioButton()
                }
            }
            .padding(.vertical, Tokens.Space.s4)
            .trackListRow()
            .selectionDisabled()
            ForEach(list.items) { item in
                ListedTrackRow(item: item, selected: selection.contains(item.id)) { playback.play(.favorites, from: $0) }
                    .comesIn(item.place)
                    .trackListRow()
                    .tag(item.id)
                    .onAppear { list.rowAppeared(index: item.place) }
            }
            // Nothing hearted and nothing liked anywhere, above the sources that like nothing yet.
            if empty && !sourceLibrary.likes.isEmpty {
                emptyState(error: list.error)
                    .trackListRow()
                    .selectionDisabled()
            }
            // Each signed-in source's likes, in its own section (ADR-0024).
            ForEach(sourceLibrary.likes) { shown in
                SourceLikesRows(shown: shown, selection: selection)
            }
        }
        .fieldList()
        .trackListActions({ list.items + sourceLibrary.likedSongRows }) { item in
            if let queue = sourceLibrary.queue(from: item) {
                playback.play(tracks: queue.tracks, from: queue.start)
            } else {
                playback.play(.favorites, from: item.place)
            }
        }
        .overlay {
            if empty && sourceLibrary.likes.isEmpty {
                emptyState(error: list.error)
            }
        }
        .onAppear {
            sourceLibrary.pageOpened(.favourites)
        }
        .pageTitle(Text("Favourites"))
        // Refresh (ADR-0044): the hearts read again, and the sources' likes asked for again.
        .pageRefresh(.favourites, reload: {
            Task { await list.reload(revision: revision) }
        })
        .reads(at: revision) { await list.load(revision: revision) }
    }

    private func emptyState(error: String?) -> some View {
        EmptyState(title: "No Favourites Yet", symbol: "heart", message: "Songs you mark with the heart appear here.",
                   error: error)
    }
}

/// When a page reads its lists: whenever the library moves, and at each Refresh (ADR-0044).
struct PageReads: Equatable {
    var revision: UInt64
    var reloads: Int
}
