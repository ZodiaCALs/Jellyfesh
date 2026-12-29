// v0.1.2 (ADR-0053, docs/busy-sources.md): a source's long list that waits for its busy service or ends
// early: what its notice says, sends and tells VoiceOver, and that it is never one of the messages for errors.
// Then the two pages that hear of it later: a song's lyrics, and a source's own page.

import XCTest
import JellyfeshFFI
@testable import Jellyfesh

@MainActor
final class BusySourcesTests: XCTestCase {
    private let client = FakeCoreClient()
    private let toasts = ToastCenter()
    /// What VoiceOver was told.
    private var heard: [String] = []

    private static let busy = LoadingNotice.busy(service: "Example Source")
    private static let away = LoadingNotice.unreachable(service: "Example Source")
    private static let failed = LoadingNotice.failed(service: "Example Source", error: "you need to log in")

    private func makeStore(stay: Double = 10) -> GatheringStore {
        GatheringStore(client: client, toasts: toasts, stay: stay) { [unowned self] words in self.heard.append(words) }
    }

    private func update(_ loaded: UInt32, of total: UInt32? = 1_200, done: Bool = false,
                        because notice: LoadingNotice? = nil, request: CommandID = 36) -> CollectionLoadingProgress {
        CollectionLoadingProgress(request: request, loaded: loaded, total: total, limit: 10_000, done: done,
                                  capped: false, notice: notice)
    }

    // MARK: On its way

    func testABusyServiceIsNamedUnderTheCountAndCancelStays() throws {
        let store = makeStore()
        store.apply(update(340, because: Self.busy))
        let shown = try XCTUnwrap(store.progress)
        XCTAssertEqual(GatheringText.count(shown), "Loading Songs… 340 of 1,200")
        XCTAssertEqual(GatheringText.reason(shown), "Example Source is busy. The rest will load by itself.")
        XCTAssertFalse(store.endedEarly)
        store.cancel()
        XCTAssertEqual(client.sent, [.cancelCollectionLoading(request: 36)])
        XCTAssertNil(store.progress)
    }

    func testBeforeTheFirstSongsOnlyTheReasonShows() {
        let waiting = update(0, of: nil, because: Self.away)
        XCTAssertNil(GatheringText.count(waiting))
        XCTAssertEqual(GatheringText.reason(waiting), "Example Source can’t be reached. The rest will load by itself.")
        XCTAssertEqual(GatheringText.count(update(0, of: nil)), "Loading Songs… 0", "without a reason it counts")
        XCTAssertNil(GatheringText.reason(update(200)))
    }

    func testAnotherListTakesThePlaceOfTheOneShown() {
        let store = makeStore()
        store.apply(update(340, because: Self.busy))
        store.apply(update(200, request: 40))
        XCTAssertEqual(store.progress?.request, 40)
        store.apply(update(1_200, done: true))
        XCTAssertEqual(store.progress?.request, 40, "the end of a list that is not shown changes nothing")
        store.apply(update(340, done: true, because: Self.busy))
        XCTAssertEqual(store.progress?.request, 36, "unless it ended early")
    }

    // MARK: Ended early

    func testAListThatEndedEarlySaysWhatIsInTheQueue() throws {
        let store = makeStore()
        // Its second page failed: it was never shown to be loading.
        store.apply(update(340, done: true, because: Self.busy))
        XCTAssertTrue(store.endedEarly)
        let shown = try XCTUnwrap(store.progress)
        XCTAssertEqual(GatheringText.count(shown), "340 of 1,200 songs are in the queue.")
        XCTAssertEqual(GatheringText.reason(shown), "The rest will load when the next song starts.")
        XCTAssertEqual(GatheringText.reason(update(340, done: true, because: Self.away)),
                       "The rest will load when the next song starts.")
        XCTAssertEqual(GatheringText.reason(update(340, done: true, because: Self.failed)),
                       "Example Source: you need to log in", "in the source's words")
        XCTAssertEqual(GatheringText.count(update(340, of: nil, done: true, because: Self.failed)),
                       "340 songs are in the queue.")
        XCTAssertEqual(GatheringText.count(update(1, of: nil, done: true, because: Self.failed)),
                       "1 song is in the queue.")
        store.cancel()
        XCTAssertTrue(client.sent.isEmpty, "there is nothing to cancel")
        store.close()
        XCTAssertNil(store.progress)
        XCTAssertTrue(client.sent.isEmpty, "closing it changes nothing")
    }

    func testLoadTheRestIsSentOnceAndTheListIsOnItsWayAgain() {
        let store = makeStore()
        store.loadRest()
        XCTAssertTrue(client.sent.isEmpty)
        store.apply(update(340, done: true, because: Self.failed))
        store.loadRest()
        store.loadRest()
        XCTAssertEqual(client.sent, [.refresh(.songs)])
        XCTAssertTrue(store.asked)
        store.apply(update(340))
        XCTAssertFalse(store.endedEarly)
        XCTAssertFalse(store.asked)
        store.apply(update(1_200, done: true))
        XCTAssertNil(store.progress)
    }

    func testItGoesByItselfButNotUnderThePointer() async {
        let store = makeStore(stay: 0.05)
        store.apply(update(340, because: Self.busy))
        store.hold(true)
        store.apply(update(340, done: true, because: Self.busy))
        try? await Task.sleep(for: .milliseconds(200))
        XCTAssertNotNil(store.progress, "the pointer is on it")
        store.hold(false)
        await eventually { store.progress == nil }
        // One that is on its way stays, however long it waits.
        store.apply(update(340, because: Self.busy))
        try? await Task.sleep(for: .milliseconds(200))
        XCTAssertNotNil(store.progress)
    }

    func testNothingOfItIsAMessage() {
        let store = makeStore()
        store.apply(update(0, of: nil, because: Self.away))
        store.apply(update(340, because: Self.busy))
        store.apply(update(340, done: true, because: Self.failed))
        XCTAssertNil(toasts.message)
    }

    func testVoiceOverHearsEachChangeOfTheWordsOnce() {
        let store = makeStore()
        store.apply(update(200))
        store.apply(update(340))
        store.apply(update(340, because: Self.busy))
        store.apply(update(540, because: Self.busy))
        store.apply(update(740))
        store.apply(update(740, because: Self.busy))
        store.apply(update(740, done: true, because: Self.busy))
        store.loadRest()
        store.apply(update(740))
        store.apply(update(1_200, done: true))
        XCTAssertEqual(heard, [
            "Loading Songs… 200 of 1,200",
            "Example Source is busy. The rest will load by itself.",
            "740 of 1,200 songs are in the queue. The rest will load when the next song starts.",
            "Loading Songs… 740 of 1,200",
        ])
    }

    // MARK: The core

    func testTheCoresNoticesCross() {
        let notices: [(ListNotice?, LoadingNotice?)] = [
            (nil, nil),
            (.busy(service: "Example Source"), Self.busy),
            (.unreachable(service: "Example Source"), Self.away),
            (.failed(service: "Example Source", error: "you need to log in"), Self.failed),
        ]
        for (theirs, ours) in notices {
            let said = CollectionLoadingUpdate(request: 36, loaded: 340, total: 1_200, limit: 10_000, done: false,
                                               capped: false, notice: theirs)
            XCTAssertEqual(CoreEvent(Event.collectionLoading(update: said)),
                           .collectionLoading(update(340, because: ours)))
        }
    }

    // MARK: The words

    func testTheWordsAreThereInEveryLanguage() throws {
        let keys = ["%@ is busy. The rest will load by itself.", "%@ can’t be reached. The rest will load by itself.",
                    "%lld of %lld songs are in the queue.", "%lld songs are in the queue.",
                    "The rest will load when the next song starts.", "Load the Rest"]
        for language in ["ja", "zh-Hans", "zh-Hant"] {
            let path = try XCTUnwrap(Bundle.main.path(forResource: language, ofType: "lproj"), language)
            let words = try XCTUnwrap(Bundle(path: path))
            for key in keys {
                XCTAssertNotEqual(words.localizedString(forKey: key, value: "missing", table: nil), "missing",
                                  "\(language): \(key)")
            }
        }
        let japanese = try XCTUnwrap(Bundle.main.path(forResource: "ja", ofType: "lproj").flatMap(Bundle.init(path:)))
        XCTAssertEqual(String(format: japanese.localizedString(forKey: keys[2], value: nil, table: nil), 340, 1_200),
                       "1200 曲中 340 曲がキューにあります。", "the whole first")
    }

    // MARK: What comes later

    func testNobodySaysThatASongHasNoLyricsBeforeTheCore() {
        let lyrics = LyricsStore()
        XCTAssertFalse(lyrics.isKnown(for: 4))
        lyrics.apply(LyricsState(uid: 3, document: nil, timeline: nil, origin: nil))
        XCTAssertFalse(lyrics.isKnown(for: 4), "they are the last song's")
        XCTAssertTrue(lyrics.isKnown(for: 3), "this one has none")
        XCTAssertFalse(lyrics.isKnown(for: nil))
    }

    func testAPageOfABusySourceSaysSoAndIsAskedAgain() {
        let sources = SourcesStore(client: client, tracker: CommandTracker(), toasts: toasts)
        let page = BrowseModel(plugin: "p", node: "n")
        let busy = "Example Source is busy. Try again in a minute."
        func answer(_ items: [String], next: UInt32?, error: String?) {
            sources.apply(browse: BrowseBatch(request: client.lastCommandID, plugin: "p", node: "n",
                                              items: items.map { Fixture.result($0, source: "p") }, nextPage: next,
                                              error: error))
        }
        page.start(sources)
        answer([], next: nil, error: busy)
        XCTAssertEqual(page.error, busy)
        XCTAssertFalse(page.loaded)
        // Try Again.
        page.start(sources)
        XCTAssertNil(page.error)
        answer(["1"], next: 1, error: nil)
        // More of it, which does not come: the rows stay, and the reason shows over Load More.
        page.loadMore(sources)
        answer([], next: nil, error: busy)
        XCTAssertEqual(page.items.map(\.itemID), ["1"])
        XCTAssertEqual(page.error, busy)
        XCTAssertEqual(page.nextPage, 1)
        page.loadMore(sources)
        answer(["2"], next: nil, error: nil)
        XCTAssertEqual(page.items.map(\.itemID), ["1", "2"])
        XCTAssertNil(page.error)
    }
}
