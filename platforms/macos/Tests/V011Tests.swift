// v0.1.1 (ADR-0044): each page's Refresh, View › Refresh's page, a Shuffle gathering a source's
// whole list with its notice and Cancel, Play and Shuffle for a source's liked songs, and the
// conversions of the new core types.

import XCTest
import JellyfeshFFI
@testable import Jellyfesh

@MainActor
final class RefreshTests: XCTestCase {
    private let client = FakeCoreClient()
    private let toasts = ToastCenter()
    private lazy var store = RefreshStore(client: client, tracker: CommandTracker(), toasts: toasts)

    func testARefreshRunsUntilTheCoreSaysItEnded() {
        let id = store.refresh(.songs)
        XCTAssertNotEqual(id, 0)
        XCTAssertEqual(client.sent.last, .refresh(.songs))
        XCTAssertTrue(store.isRefreshing(.songs))
        // A second press while it runs sends nothing.
        XCTAssertEqual(store.refresh(.songs), 0)
        XCTAssertEqual(client.sent.count, 1)
        store.apply(refreshed: id, error: nil)
        XCTAssertFalse(store.isRefreshing(.songs))
        XCTAssertNil(toasts.message)
    }

    func testAPartThatFailedSaysWhy() {
        let id = store.refresh(.favourites)
        store.apply(refreshed: id, error: "Spotify did not answer.")
        XCTAssertFalse(store.isRefreshing(.favourites))
        XCTAssertEqual(toasts.message, "Spotify did not answer.")
    }

    func testEachPageRefreshesOnItsOwn() {
        _ = store.refresh(.album(id: 4))
        let other = store.refresh(.source(plugin: "p", node: "n", kind: .playlist))
        XCTAssertNotEqual(other, 0)
        XCTAssertTrue(store.isRefreshing(.album(id: 4)))
        store.apply(refreshed: other, error: nil)
        XCTAssertTrue(store.isRefreshing(.album(id: 4)))
    }

    func testViewRefreshRunsThePageShownLast() {
        var ran: [String] = []
        let home = UUID()
        let album = UUID()
        store.appeared(home, PageRefreshAction(target: .home(forYou: false)) { ran.append("home") })
        store.appeared(album, PageRefreshAction(target: .album(id: 1)) { ran.append("album") })
        XCTAssertEqual(store.shownPage?.target, .album(id: 1))
        store.refreshShownPage()
        // Back: the page under it is the one shown again.
        store.disappeared(album)
        store.refreshShownPage()
        XCTAssertEqual(ran, ["album", "home"])
        // A page whose Refresh has nothing to reload yet (Search with no words) is not offered.
        store.update(home, nil)
        XCTAssertNil(store.shownPage)
    }
}

@MainActor
final class GatheringTests: XCTestCase {
    private let client = FakeCoreClient()
    private let toasts = ToastCenter()
    private lazy var store = GatheringStore(client: client, toasts: toasts)

    private func update(_ loaded: UInt32, total: UInt32? = nil, done: Bool = false, capped: Bool = false,
                        request: CommandID = 7) -> CollectionLoadingProgress {
        CollectionLoadingProgress(request: request, loaded: loaded, total: total, limit: 5_000, done: done,
                                  capped: capped)
    }

    func testTheNoticeSaysHowFarTheShuffleGot() {
        store.apply(update(200))
        XCTAssertEqual(store.progress?.loaded, 200)
        XCTAssertEqual(GatheringText.loading(update(200)), "Loading Songs… 200")
        // Counts are written in the person's language (here English, with its thousands separator).
        XCTAssertEqual(GatheringText.loading(update(400, total: 1_200)), "Loading Songs… 400 of 1,200")
        // A list longer than a Shuffle takes counts to the limit.
        XCTAssertEqual(GatheringText.loading(update(400, total: 9_000)), "Loading Songs… 400 of 5,000")
        store.apply(update(450, done: true))
        XCTAssertNil(store.progress)
        XCTAssertNil(toasts.message)
    }

    func testCancelStopsTheGatheringAndTheQueueStays() {
        store.apply(update(200))
        store.cancel()
        XCTAssertEqual(client.sent, [.cancelCollectionLoading(request: 7)])
        XCTAssertNil(store.progress)
    }

    func testAListLongerThanAShuffleTakesSaysHowManyPlay() {
        store.apply(update(4_800))
        store.apply(update(5_000, done: true, capped: true))
        XCTAssertNil(store.progress)
        XCTAssertEqual(toasts.message, "Shuffling the first 5,000 songs.")
    }

    func testTheEndOfAnEarlierGatheringLeavesTheNewOneShown() {
        store.apply(update(200, request: 9))
        store.apply(update(0, done: true, request: 7))
        XCTAssertEqual(store.progress?.request, 9)
    }
}

@MainActor
final class PageRefreshAnswersTests: XCTestCase {
    private let client = FakeCoreClient()

    private func batch(_ request: CommandID, _ source: String, _ ids: [String], done: Bool = false) -> SearchBatch {
        SearchBatch(request: request, query: "tide", source: source,
                    items: ids.map { Fixture.result($0, source: source) }, error: nil, done: done)
    }

    func testSearchKeepsItsResultsUntilEachSourceAnswersTheRefresh() {
        let search = SearchStore(client: client, tracker: CommandTracker())
        search.search("tide")
        let first = client.lastCommandID
        search.apply(batch(first, "a", ["1"]))
        search.apply(batch(first, "b", ["2"], done: true))
        search.tab = .source("a")
        search.refreshing(2)
        XCTAssertTrue(search.isWaiting)
        XCTAssertEqual(search.sections.map(\.source), ["a", "b"])
        XCTAssertEqual(search.tab, .source("a"))
        // Answers to the search before it are dropped; the Refresh's replace their sections.
        search.apply(batch(first, "a", []))
        XCTAssertEqual(search.section(for: "a")?.items.count, 1)
        search.apply(batch(2, "a", ["3"], done: true))
        // b did not answer again: its section goes at the end.
        XCTAssertEqual(search.sections.map(\.source), ["a"])
        XCTAssertEqual(search.section(for: "a")?.items.map(\.itemID), ["3"])
        XCTAssertFalse(search.isWaiting)
    }

    func testABrowseRefreshReplacesTheRowsAndAFailedOneKeepsThem() {
        let sources = SourcesStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        let page = BrowseModel(plugin: "p", node: "n")
        page.start(sources)
        let first = client.lastCommandID
        sources.apply(browse: BrowseBatch(request: first, plugin: "p", node: "n",
                                          items: [Fixture.result("1", source: "p"), Fixture.result("2", source: "p")],
                                          nextPage: 1, error: nil))
        XCTAssertEqual(page.items.map(\.itemID), ["1", "2"])
        page.refreshing(20, sources)
        XCTAssertEqual(page.items.map(\.itemID), ["1", "2"], "the rows stay until the page comes")
        sources.apply(browse: BrowseBatch(request: 20, plugin: "p", node: "n",
                                          items: [Fixture.result("9", source: "p")], nextPage: nil, error: nil))
        XCTAssertEqual(page.items.map(\.itemID), ["9"])
        XCTAssertTrue(page.isComplete)
        page.refreshing(21, sources)
        sources.apply(browse: BrowseBatch(request: 21, plugin: "p", node: "n", items: [], nextPage: nil,
                                          error: "offline"))
        XCTAssertEqual(page.items.map(\.itemID), ["9"])
        XCTAssertNil(page.error)
    }

    func testDiscoverTakesTheRefreshsFreshPage() {
        let answers = CoreAnswers(client: client, tracker: CommandTracker())
        let page = DiscoverModel(source: "p")
        page.refreshing(30, answers)
        let shelf = DiscoverShelf(id: "s", title: "Shelf", layout: .row,
                                  items: [Fixture.result("1", source: "p")], more: nil)
        answers.apply(discover: DiscoverAnswer(request: 30, source: "p", shelves: [shelf], error: nil))
        XCTAssertEqual(page.shelves.map(\.id), ["s"])
        XCTAssertTrue(page.loaded)
    }

    func testLikedSongsPlayAndShuffleWholeUnlessRemote() {
        let entry = SourceListEntry(item: Fixture.result("x", source: "p"), owned: false, songsListed: true)
        let songs = SourceList(part: .likedSongs, entries: [entry], total: nil, next: nil, refreshedAtMs: nil,
                               loading: false, error: nil)
        XCTAssertTrue(SourceLibraryStore.playsWhole(songs, remote: false))
        XCTAssertFalse(SourceLibraryStore.playsWhole(songs, remote: true))
        var empty = songs
        empty.entries = []
        XCTAssertFalse(SourceLibraryStore.playsWhole(empty, remote: false))
        var playlists = songs
        playlists.part = .playlists
        XCTAssertFalse(SourceLibraryStore.playsWhole(playlists, remote: false))
    }

    func testTheNewCoreTypesCross() {
        XCTAssertEqual(CoreCommand.refresh(.source(plugin: "p", node: nil, kind: .album)).ffi,
                       .refresh(page: .source(plugin: "p", node: nil, itemKind: .album)))
        XCTAssertEqual(CoreCommand.refresh(.search(query: "tide", area: .all)).ffi,
                       .refresh(page: .search(query: "tide", scope: .all)))
        XCTAssertEqual(CoreCommand.refresh(.home(forYou: true)).ffi, .refresh(page: .home(forYou: true)))
        XCTAssertEqual(CoreCommand.cancelCollectionLoading(request: 5).ffi, .cancelCollectionLoading(request: 5))
        XCTAssertEqual(CoreCommand.playCollection(.likedSongs(plugin: "p"), start: 0, shuffle: true).ffi,
                       .playCollection(collection: .likedSongs(plugin: "p"), start: 0, shuffle: true))
        XCTAssertEqual(CoreEvent(Event.refreshed(request: 3, error: "x")), .refreshed(request: 3, error: "x"))
        let update = CollectionLoadingUpdate(request: 1, loaded: 200, total: 450, limit: 5_000, done: false,
                                             capped: false)
        XCTAssertEqual(CoreEvent(Event.collectionLoading(update: update)),
                       .collectionLoading(CollectionLoadingProgress(request: 1, loaded: 200, total: 450, limit: 5_000,
                                                                    done: false, capped: false)))
    }
}
