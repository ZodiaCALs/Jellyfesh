// The player bar and the capsule take the rows' heart and links (docs/ui.md v0.0.10, "The player
// bar"): the heart of the song playing after the bar's two lines and in the capsule between the
// title and play, acting and reading as a row's heart; and in the bar's second line the artist and
// the album, opening their pages as More's Go to Artist and Go to Album do, Now Playing left closed.

import SwiftUI

/// The heart of the song playing. Its 32 pt stay while a song is loaded, empty for one that cannot
/// be a favourite (a remote session's, or a remote source's).
struct NowPlayingHeart: View {
    @Environment(PlaybackStore.self) private var playback
    @Environment(LibraryStore.self) private var library
    @Environment(SourcesStore.self) private var sources
    /// Whether the song playing is a favourite, as the core answered, for the song it was asked about.
    @State private var known: KnownFavorite?

    var body: some View {
        let track = playback.isRemote ? nil : playback.nowPlaying?.track
        Group {
            if let track, !sources.isRemote(track) {
                let favorite = known?.track == track ? known?.favorite : nil
                FavoriteHeart(favorite: favorite, title: playback.nowPlaying?.title ?? "",
                              toggle: toggle(track, favorite: favorite))
            } else {
                Color.clear
                    .frame(width: RowColumns.heart, height: RowColumns.heart)
            }
        }
        .task(id: Lookup(track: track, revision: library.favoritesRevision)) {
            guard let track else { return }
            let client = library.client
            if let favorite = try? await client.isFavorite(track) {
                known = KnownFavorite(track: track, favorite: favorite)
            }
        }
    }

    /// Add to Favourites or Remove from Favourites, once the mark is known.
    private func toggle(_ track: TrackReference, favorite: Bool?) -> (() -> Void)? {
        guard let favorite else { return nil }
        let library = self.library
        return { library.setFavorite(track, !favorite) }
    }

    private struct KnownFavorite {
        var track: TrackReference
        var favorite: Bool
    }

    private struct Lookup: Equatable {
        var track: TrackReference?
        var revision: UInt64
    }
}

/// The player bar's second line: the artist and the album, each opening its page in the library or
/// the song's source; a name without a page is text.
struct NowPlayingNames: View {
    var item: PlayingItem

    @Environment(PlaybackStore.self) private var playback
    @Environment(Router.self) private var router
    @Environment(LibraryStore.self) private var library

    var body: some View {
        let song = playback.nowPlaying.map { TrackItem(nowPlaying: $0) }
        let artist = item.artist?.nilIfEmpty
        HStack(spacing: 0) {
            if let artist {
                NameLink(text: artist, open: open(song, album: false))
                    .layoutPriority(1)
            }
            if let album = item.album?.nilIfEmpty {
                if artist != nil {
                    Text(verbatim: " · ")
                }
                NameLink(text: album, open: open(song, album: true))
            }
        }
        .lineLimit(1)
    }

    /// Go to Album or Go to Artist for the song playing, when it knows that page.
    private func open(_ song: TrackItem?, album: Bool) -> (() -> Void)? {
        guard let song else { return nil }
        let (router, library) = (self.router, self.library)
        if album {
            guard song.hasAlbumPage else { return nil }
            return { TrackPages.openAlbum(song, router: router, library: library) }
        }
        guard song.hasArtistPage else { return nil }
        return { TrackPages.openArtist(song, router: router, library: library) }
    }
}
