// The Download sheet (ADR-0041): Download asks first while Ask Each Time is on, the sheet starts from
// Settings › Downloads, Don't Ask Again holds Use These Settings Next Time, and Download sends the
// choices for each song.

import XCTest
@testable import Jellyfesh

@MainActor
final class DownloadSheetTests: XCTestCase {
    private func song(_ id: String) -> SourceSong {
        SourceSong(plugin: "org.jellyfesh.jellyfin", id: id, title: "Song \(id)", artist: nil, album: nil,
                   durationMs: nil, artworkURL: nil, isrc: nil)
    }

    private func store(_ options: DownloadOptions) -> (DownloadsStore, FakeCoreClient) {
        let client = FakeCoreClient()
        let store = DownloadsStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        store.currentOptions = { options }
        return (store, client)
    }

    func testDownloadAsksFirstWhileAskEachTimeIsOnWhichItIsByDefault() throws {
        XCTAssertTrue(DownloadOptions.defaults.askEachTime)
        var options = DownloadOptions.defaults
        options.quality = .high
        options.saveLrcFiles = true
        let (asking, client) = store(options)
        let album = DownloadRequest.collection(plugin: "org.jellyfesh.jellyfin", id: "al-1", kind: .album)
        asking.start([album], name: "Slow Tide")
        XCTAssertTrue(client.sent.isEmpty, "nothing downloads before the sheet's Download")
        let sheet = try XCTUnwrap(asking.sheet)
        XCTAssertEqual(sheet.name, "Slow Tide")
        XCTAssertEqual(sheet.requests, [album])
        XCTAssertEqual(sheet.choices, DownloadChoiceSet(options))
        XCTAssertNil(sheet.choices.folder, "the settings' folder")
        XCTAssertEqual(sheet.choices.quality, .high)

        options.askEachTime = false
        let (quiet, quietClient) = store(options)
        quiet.start([album], name: "Slow Tide")
        XCTAssertNil(quiet.sheet)
        XCTAssertEqual(quietClient.sent, [.download(album)])
    }

    func testTheTagsAreGreyedWhileTheyChangeNothing() {
        var choices = DownloadChoiceSet(.defaults)
        XCTAssertFalse(choices.tagsApply, "an original without Add Missing Tags")
        choices.addMissingTags = true
        XCTAssertTrue(choices.tagsApply)
        choices.addMissingTags = false
        choices.quality = .normal
        XCTAssertTrue(choices.tagsApply, "a converted file takes the tags")
    }

    func testDontAskAgainHoldsUseTheseSettingsNextTime() {
        var choices = DownloadChoiceSet(.defaults)
        XCTAssertFalse(choices.keepsForNextTime)
        XCTAssertTrue(choices.nextTimeIsFree)
        choices.dontAskAgain = true
        XCTAssertTrue(choices.keepsForNextTime)
        XCTAssertFalse(choices.nextTimeIsFree)
        XCTAssertTrue(choices.sent.useNextTime)
        choices.dontAskAgain = false
        XCTAssertFalse(choices.keepsForNextTime, "as the person left it")
    }

    func testDownloadSendsTheChoicesForEachSongAndClosesTheSheet() throws {
        let (downloads, client) = store(.defaults)
        downloads.start([.track(song("1")), .track(song("2"))], name: "2 songs")
        var choices = try XCTUnwrap(downloads.sheet).choices
        choices.saveCoverImage = true
        choices.folder = "/Volumes/Music/Gifts"
        downloads.confirm(choices, folder: nil)
        XCTAssertNil(downloads.sheet)
        XCTAssertEqual(client.sent, [
            .download(.track(song("1")), choices: choices),
            .download(.track(song("2")), choices: choices),
        ])
        // Cancel sends nothing.
        downloads.start([.track(song("3"))], name: "Song 3")
        downloads.closeSheet()
        XCTAssertNil(downloads.sheet)
        XCTAssertEqual(client.sent.count, 2)
    }
}
