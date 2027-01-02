// Albums: a lazy grid, sorted by the core in the order the person picks, a page at a time; then
// each signed-in source's liked albums, read-only, as Favourites shows its likes (docs/ui.md,
// "Albums and Artists").

import SwiftUI

struct AlbumsView: View {
    @Environment(AppModel.self) private var model
    @Environment(LibraryStore.self) private var library
    @Environment(SourceLibraryStore.self) private var sourceLibrary
    @Environment(\.look) private var look

    private var albums: AlbumsModel { model.pages.albums }

    /// Luminous: large covers, four to a row in a wide window; spaced by the look's density.
    private var columns: [GridItem] {
        [GridItem(.adaptive(minimum: 190, maximum: 260), spacing: look.spacing(28), alignment: .top)]
    }

    var body: some View {
        let list = albums.list
        let liked = sourceLibrary.sections(.likedAlbums)
        let empty = list.items.isEmpty && (list.loadedRevision != nil || list.error != nil)
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s5) {
                PageHeader(title: String(localized: "Albums"), subtitle: subtitle) {
                    if !list.items.isEmpty {
                        sortMenu
                    }
                }
                LazyVGrid(columns: columns, alignment: .leading, spacing: look.spacing(Tokens.Space.s7)) {
                    ForEach(Array(list.items.enumerated()), id: \.element.id) { index, album in
                        AlbumCard(album: album)
                            .comesIn(index, covers: true)
                            .onAppear { list.rowAppeared(index: index) }
                    }
                }
                // No albums in the library, above the sources' liked albums.
                if empty && !liked.isEmpty {
                    emptyState(error: list.error)
                }
                ForEach(liked) { source in
                    SourceLibrarySection(source: source)
                }
            }
            .pagePadding()
        }
        .clearScrollTrack()
        .overlay {
            if empty && liked.isEmpty {
                emptyState(error: list.error)
            }
        }
        .onAppear {
            sourceLibrary.pageOpened(.albums)
        }
        .pageTitle(Text("Albums"))
        // Refresh (ADR-0044): the albums read again, and the sources' liked albums asked for again.
        .pageRefresh(.albums, reload: {
            Task { await list.reload(revision: library.songsRevision) }
        })
        .reads(at: library.songsRevision) { await list.load(revision: library.songsRevision) }
    }

    private func emptyState(error: String?) -> some View {
        EmptyState(title: "No Albums Yet", symbol: "square.stack",
                   message: "Add a music folder to see your albums here.", error: error) {
            AddMusicFolderButton()
        }
    }

    /// Sort, at the end of the title as on the web: the orders and Descending.
    private var sortMenu: some View {
        PillMenu {
            Picker("Sort By", selection: Binding(
                get: { albums.order },
                set: { order in Task { @MainActor in await albums.choose(order, revision: library.songsRevision) } }
            )) {
                Text("Title").tag(AlbumOrder.title)
                Text("Artist").tag(AlbumOrder.artist)
                Text("Year").tag(AlbumOrder.year)
                Text("Recently Added").tag(AlbumOrder.added)
            }
            .pickerStyle(.inline)
            Toggle("Descending", isOn: Binding(
                get: { albums.descending },
                set: { value in Task { @MainActor in await albums.setOrder(albums.order, descending: value, revision: library.songsRevision) } }
            ))
        } words: {
            Label("Sort", systemImage: "arrow.up.arrow.down")
        }
        .help(Text("Sort Albums"))
    }

    private var subtitle: String? {
        guard let count = library.stats?.albums, count > 0 else { return nil }
        return CountText.albums(Int(count))
    }
}
