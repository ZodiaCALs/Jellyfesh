// Long lists (docs/core-api.md, "Long lists"; docs/macos.md, "Long lists"): what a list reads again when the library changes,
// how often it asks about hearts, and what its rows are made of. What scrolling costs is in ScrollCostTests.swift.

import SwiftUI
import XCTest
@testable import Jellyfesh

@MainActor
final class LongListTests: XCTestCase {
    private func revisions(all: UInt64, songs: UInt64, playlists: UInt64 = 1, favorites: UInt64 = 1,
                           plays: UInt64 = 1) -> LibraryRevisions {
        LibraryRevisions(all: all, songs: songs, playlists: playlists, favorites: favorites, plays: plays)
    }

    func testASongThatWasPlayedMovesThePlaysAlone() async {
        let client = FakeCoreClient()
        client.rootsResult = ["/Music"]
        client.revisions = revisions(all: 4, songs: 4)
        let library = LibraryStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        library.apply(revision: 4)
        await eventually { library.roots == ["/Music"] }

        client.rootsResult = ["/Music", "/More"]
        client.revisions = revisions(all: 5, songs: 4, plays: 5)
        library.apply(revision: 5)
        XCTAssertEqual(library.revision, 5)
        XCTAssertEqual(library.songsRevision, 4)
        XCTAssertEqual(library.playsRevision, 5)
        try? await Task.sleep(for: .milliseconds(60))
        XCTAssertEqual(library.roots, ["/Music"], "nothing is read for it")

        client.revisions = revisions(all: 6, songs: 6, plays: 5)
        library.apply(revision: 6)
        await eventually { library.roots == ["/Music", "/More"] }
    }

    func testAnAppWithoutThePartsTakesEveryChangeForAll() {
        let library = LibraryStore(client: FakeCoreClient(), tracker: CommandTracker(), toasts: ToastCenter())
        library.apply(revision: 7)
        XCTAssertEqual([library.songsRevision, library.playlistsRevision, library.favoritesRevision, library.playsRevision],
                       [7, 7, 7, 7])
    }

    func testAPagesHeartsAreOneQuestion() async {
        let client = FakeCoreClient()
        client.songsResult = (1...450).map { Fixture.song(Int64($0)) }
        client.favoriteSet = [.library(id: 2), .library(id: 201)]
        let songs = SongsModel(client: client)
        await songs.load(revision: 3, favorites: 1)
        XCTAssertEqual(client.favoriteQuestions, [200], "with the first page")
        XCTAssertEqual(songs.list.items.filter { $0.favorite == true }.map(\.place), [1])
        await songs.list.loadMore()
        XCTAssertEqual(client.favoriteQuestions, [200, 200], "and with the next, about its own songs")
        XCTAssertEqual(songs.list.items.map(\.place), Array(0..<400))
        XCTAssertEqual(songs.list.items.filter { $0.favorite == true }.map(\.place), [1, 200])

        // Nothing it shows has changed.
        await songs.load(revision: 3, favorites: 1)
        XCTAssertEqual(client.favoriteQuestions.count, 2)
        // A heart was given: one question for all that was read, and the songs stay.
        client.favoriteSet.insert(.library(id: 400))
        await songs.load(revision: 3, favorites: 2)
        XCTAssertEqual(client.favoriteQuestions.dropFirst(2), [400])
        XCTAssertEqual(songs.list.items.filter { $0.favorite == true }.map(\.place), [1, 200, 399])
        XCTAssertEqual(songs.list.loadedRevision, 3)
    }

    func testAChangeThatChangesNothingIsNotHeardOf() async {
        let client = FakeCoreClient()
        client.songsResult = (1...5).map { Fixture.song(Int64($0)) }
        let songs = SongsModel(client: client)
        await songs.list.load(revision: 1)
        let heard = Heard()
        withObservationTracking { _ = songs.list.items } onChange: { heard.once = true }
        songs.list.revise { _ in false }
        XCTAssertFalse(heard.once, "the list is not drawn again")
        songs.list.revise { item in
            item.favorite = true
            return true
        }
        XCTAssertTrue(heard.once)
    }

    private final class Heard: @unchecked Sendable {
        var once = false
    }

    func testHomeReadsOnlyWhatChanged() async {
        let client = FakeCoreClient()
        let row = { (title: String) in
            SongRow(track: .library(id: 1), title: title, artist: nil, album: nil, durationMs: nil, artworkHash: nil,
                    favorite: false, missing: false)
        }
        client.recentlyPlayedResult = [row("first")]
        client.favoritesResult = [row("heart")]
        let home = HomeModel(client: client)
        await home.load(at: HomeModel.Revisions(songs: 1, plays: 1, favorites: 1))
        XCTAssertTrue(home.loaded)
        client.recentlyPlayedResult = [row("second")]
        client.favoritesResult = [row("another")]
        await home.load(at: HomeModel.Revisions(songs: 1, plays: 2, favorites: 1))
        XCTAssertEqual(home.recentlyPlayed.map(\.title), ["second"])
        XCTAssertEqual(home.favorites.map(\.title), ["heart"], "no heart was given")
        await home.load(at: HomeModel.Revisions(songs: 1, plays: 2, favorites: 3))
        XCTAssertEqual(home.favorites.map(\.title), ["another"])
    }

    func testALikedSongPlaysItsListFromThere() throws {
        func entry(_ id: String, playable: Bool = true) -> SourceListEntry {
            var item = Fixture.result(id, source: "p", kind: .track)
            item.playable = playable
            item.track = .source(SourceSong(plugin: "p", id: id, title: id))
            return SourceListEntry(item: item, owned: true, songsListed: true)
        }
        let store = SourceLibraryStore(client: FakeCoreClient(), tracker: CommandTracker(), toasts: ToastCenter())
        let list = SourceList(part: .likedSongs, entries: [entry("a"), entry("b", playable: false), entry("c")], total: 3,
                              next: nil, refreshedAtMs: 1, loading: false, error: nil)
        store.apply(SourceLibraryState(version: 1, sources: [SourceLibraryInfo(plugin: "p", name: "Jellyfin", attribution: nil,
                                                                               lists: [list])]))
        let rows = store.likedSongRows
        XCTAssertEqual(rows.map(\.place), [0, 1, 2])
        let queue = try XCTUnwrap(store.queue(from: rows[2]))
        XCTAssertEqual(queue.tracks.count, 2, "without the one that can't play here")
        XCTAssertEqual(queue.start, 1)
        XCTAssertNil(store.queue(from: TrackItem(song: Fixture.song(1))), "the library's own songs are Favourites'")
    }

    func testARowIsTheSameWhileItsSongIs() {
        let item = TrackItem(song: Fixture.song(1), favorite: false, place: 4)
        XCTAssertEqual(TrackRowView(item: item, play: {}), TrackRowView(item: item, play: { _ = 1 }))
        XCTAssertNotEqual(TrackRowView(item: item), TrackRowView(item: item, isCurrent: true))
        XCTAssertNotEqual(TrackRowView(item: item), TrackRowView(item: item.at(5)), "it plays from another place")
    }

    /// A list that counts the rows it makes.
    private struct CountedSongs: View {
        final class Made { var rows = 0 }
        var items: [TrackItem]
        var selection: ListSelection
        var made: Made

        var body: some View {
            SongList(selection) {
                ForEach(items) { item in
                    let _ = (made.rows += 1)
                    Text(item.title).tag(item.id)
                }
            }
        }
    }

    func testAClickDoesNotMakeTheRowsAgain() async throws {
        let items = (0..<400).map { TrackItem(song: Fixture.song(Int64($0 + 1)), place: $0) }
        let (selection, made) = (ListSelection(), CountedSongs.Made())
        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 400, height: 300), styleMask: [.titled],
                              backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        defer { window.close() }
        let host = NSHostingView(rootView: CountedSongs(items: items, selection: selection, made: made))
        window.contentView = host
        window.orderFrontRegardless()
        let listed = await soon { host.all(NSTableView.self).first?.numberOfRows == 400 }
        XCTAssertTrue(listed)
        let table = try XCTUnwrap(host.all(NSTableView.self).first)
        try await Task.sleep(for: .milliseconds(300))
        let before = made.rows
        XCTAssertGreaterThan(before, 0)
        table.selectRowIndexes([3], byExtendingSelection: false)
        let selected = await soon { selection.ids == [items[3].id] }
        XCTAssertTrue(selected)
        try await Task.sleep(for: .milliseconds(300))
        XCTAssertLessThan(made.rows - before, 40, "only what is in sight")
    }
}
