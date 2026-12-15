// v0.1.0: Radio (docs/ui.md "Radio", ADR-0035): the slice as For You's card, the player bar, More
// and the queue show it, the commands, the core's refusals in the app's words, the FFI's events in
// a batch, and AI Sorting's Not Sorted group.

import XCTest
@testable import Jellyfesh

@MainActor
final class RadioTests: XCTestCase {
    // The tracker and the toasts belong to the main actor: made here, not as default arguments.
    private func store(_ client: FakeCoreClient? = nil, tracker: CommandTracker? = nil,
                       toasts: ToastCenter? = nil) -> RadioStore {
        RadioStore(client: client ?? FakeCoreClient(), tracker: tracker ?? CommandTracker(),
                   toasts: toasts ?? ToastCenter())
    }

    func testTheCardAsksForLikedSongsThenStartsAndStops() {
        let radio = store()
        XCTAssertFalse(radio.isPlaying)
        XCTAssertFalse(radio.offersStart, "nothing to start from")
        XCTAssertEqual(radio.line, "Like a few songs, then start Radio.")
        radio.apply(RadioState(version: 1, on: false, seeds: 3, finding: false))
        XCTAssertTrue(radio.offersStart)
        XCTAssertEqual(radio.line, "Songs like your favourites, from your library and your sources.")
        radio.apply(RadioState(version: 2, on: true, seeds: 3, finding: true))
        XCTAssertTrue(radio.isPlaying)
        XCTAssertFalse(radio.offersStart)
        XCTAssertEqual(radio.line, "Playing from Radio")
        radio.apply(RadioState(version: 1, on: false, seeds: 3, finding: false))
        XCTAssertTrue(radio.isPlaying, "an older slice never replaces a newer one")
    }

    func testExploreIsBalancedUntilChosenAndGoesToTheCore() {
        // v0.1.1 (ADR-0040): Settings › Playback › Radio › Explore, from Familiar to Adventurous.
        XCTAssertEqual(RadioExploreOption.allCases, [.familiar, .balanced, .adventurous])
        XCTAssertEqual(AppSettings.defaults.radioExplore, .balanced, "the core's default")
        let client = FakeCoreClient()
        let settings = SettingsStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        settings.apply(.defaults)
        settings.setRadioExplore(.balanced)
        XCTAssertTrue(client.sent.isEmpty, "already chosen")
        settings.setRadioExplore(.adventurous)
        guard case .setSettings(let sent)? = client.sent.last else {
            return XCTFail("expected SetSettings")
        }
        XCTAssertEqual(sent.radioExplore, .adventurous)
    }

    func testStartAndStopSendTheirCommands() {
        let client = FakeCoreClient()
        let radio = store(client)
        radio.start()
        XCTAssertEqual(client.sent.last, .startRadio)
        radio.stop()
        XCTAssertEqual(client.sent.last, .stopRadio)
    }

    func testTheCoresRefusalsReadInTheAppsWords() {
        let client = FakeCoreClient()
        let tracker = CommandTracker()
        let toasts = ToastCenter()
        let radio = store(client, tracker: tracker, toasts: toasts)
        radio.start()
        XCTAssertTrue(tracker.fail(client.lastCommandID, message: "Like a few songs, then start Radio."))
        XCTAssertEqual(toasts.message, "Like a few songs, then start Radio.")
        XCTAssertEqual(RadioStore.refusal("You're offline, and none of your liked songs is on this device."),
                       "You're offline, and none of your liked songs is on this device.")
        XCTAssertNil(RadioStore.refusal("the queue is empty"))
    }

    func testOnlyTheLastRadioSliceOfABatchCounts() {
        let first = CoreEvent.radio(RadioState(version: 1, on: true, seeds: 1, finding: true))
        let last = CoreEvent.radio(RadioState(version: 2, on: true, seeds: 1, finding: false))
        XCTAssertEqual(EventBatch.coalesced([first, .error("x"), last]), [.error("x"), last])
    }

    func testSongsKeptOutOfAiAreNotSortedAndSayWhy() {
        let group = SortedGroup(key: "not-sorted", name: "Spotify", songs: [])
        for by in SortingGroupBy.allCases {
            XCTAssertEqual(AiSortingText.name(of: group, by: by), "Not Sorted")
        }
        XCTAssertEqual(AiSortingText.reason(of: group), "Spotify doesn't allow its songs to be used with AI.")
        XCTAssertNil(AiSortingText.reason(of: SortedGroup(key: "ja", name: nil, songs: [])))
    }
}
