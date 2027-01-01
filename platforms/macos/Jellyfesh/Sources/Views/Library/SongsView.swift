// Songs: Play and Shuffle for every song, then every track, sorted by the core, a page at a time
// as the list scrolls. Play, Shuffle and a row play every song in the library in the page's order
// (`Collection::Songs`), not only the rows loaded. And Favourites: the songs marked with the heart.

import SwiftUI

struct SongsView: View {
    @Environment(AppModel.self) private var model
    @Environment(LibraryStore.self) private var library
    @Environment(PlaybackStore.self) private var playback
    @State private var selection = Set<TrackItem.ID>()
    @State private var favorites = Set<TrackReference>()

    private var songs: SongsModel { model.pages.songs }

    var body: some View {
        let list = songs.list
        let items = list.items.map { TrackItem(song: $0, favorite: favorites.contains($0.reference)) }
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
            ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                TrackRowView(item: item, isCurrent: item.track == playback.nowPlaying?.track,
                             isPlaying: playback.isPlaying, showsActions: selection.contains(item.id),
                             play: { songs.play(from: index, on: playback) })
                    .comesIn(index)
                    .trackListRow()
                    .tag(item.id)
                    .onAppear { list.rowAppeared(index: index) }
            }
        }
        .fieldList()
        .trackListActions(items) { index in
            songs.play(from: index, on: playback)
        }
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
            Task { await list.reload(revision: library.revision) }
        })
        .task(id: library.revision) {
            await list.load(revision: library.revision)
        }
        .task(id: FavoriteMarksKey(revision: library.revision, rows: list.items.count)) {
            // Favourite marks for the rows loaded so far, again whenever the library moves (a
            // row's heart changes it).
            let refs = list.items.map(\.reference)
            guard !refs.isEmpty else { return }
            if let found = try? await library.client.favoriteTracks(among: refs) {
                favorites = found
            }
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
                set: { sort in Task { @MainActor in await songs.choose(sort, revision: library.revision) } }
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
                set: { value in Task { @MainActor in await songs.setSort(songs.sort, descending: value, revision: library.revision) } }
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
        let items = list.items.enumerated().map { TrackItem(row: $0.element.row, id: "f\($0.offset)") }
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
            ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                TrackRowView(item: item, isCurrent: item.track == playback.nowPlaying?.track,
                             isPlaying: playback.isPlaying, showsActions: selection.contains(item.id),
                             play: { playback.play(.favorites, from: index) })
                    .comesIn(index)
                    .trackListRow()
                    .tag(item.id)
                    .onAppear { list.rowAppeared(index: index) }
            }
            // Nothing hearted and nothing liked anywhere, above the sources that like nothing yet.
            if empty && !sourceLibrary.likes.isEmpty {
                emptyState(error: list.error)
                    .trackListRow()
                    .selectionDisabled()
            }
            // Each signed-in source's likes, in its own section (ADR-0024).
            ForEach(sourceLibrary.likes) { shown in
                SourceLibrarySection(source: shown.source, nothingLiked: shown.nothingLiked)
                    .trackListRow()
                    .selectionDisabled()
            }
        }
        .fieldList()
        .trackListActions(items) { index in
            playback.play(.favorites, from: index)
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
            Task { await list.reload(revision: library.revision) }
        })
        .task(id: library.revision) {
            await list.load(revision: library.revision)
        }
    }

    private func emptyState(error: String?) -> some View {
        EmptyState(title: "No Favourites Yet", symbol: "heart", message: "Songs you mark with the heart appear here.",
                   error: error)
    }
}

/// When Songs asks which of its rows are favourites: as rows load, and whenever the library moves.
private struct FavoriteMarksKey: Equatable {
    var revision: UInt64
    var rows: Int
}

/// When a page reads its lists: whenever the library moves, and at each Refresh (ADR-0044).
struct PageReads: Equatable {
    var revision: UInt64
    var reloads: Int
}
