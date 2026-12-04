// v0.0.10: Misty 1.2's Panel Material, song rows with the heart and the names as links (docs/ui.md,
// "Rows, glass and Misty 1.2").

import XCTest
@testable import Jellyfesh

final class PanelMaterialTests: XCTestCase {
    func testMenusAreSolidUnlessFrostedIsChosen() {
        XCTAssertEqual(PanelMaterial.shown(chosen: .solid, solidGlass: false), .solid)
        XCTAssertEqual(PanelMaterial.shown(chosen: .frosted, solidGlass: false), .frosted)
        XCTAssertEqual(PanelMaterial.solid.cloudOpacity, 1)
        XCTAssertEqual(PanelMaterial.frosted.cloudOpacity, 0.9, "a 90 % Cloud fill over the blur")
    }

    func testReducedTransparencyAndContrastKeepMenusSolid() {
        // Reduce Transparency, Increase Contrast, Low Power Mode and Reduce Motion and Transparency
        // all make glass solid, and the Panel Material with it.
        XCTAssertEqual(PanelMaterial.shown(chosen: .frosted, solidGlass: true), .solid)
        XCTAssertEqual(PanelMaterial.shown(chosen: .solid, solidGlass: true), .solid)
    }

    func testTheChoiceIsKeptUnderItsRawValue() {
        XCTAssertEqual(PanelMaterial(rawValue: "frosted"), .frosted)
        XCTAssertEqual(PanelMaterial(rawValue: "solid"), .solid)
        XCTAssertNil(PanelMaterial(rawValue: "clear"))
        XCTAssertEqual(Effects().panelMaterial, .solid, "solid by default")
    }
}

final class SongRowTests: XCTestCase {
    func testTheAlbumHasItsOwnColumnFrom720Points() {
        XCTAssertFalse(RowColumns.albumColumn(rowWidth: 719))
        XCTAssertTrue(RowColumns.albumColumn(rowWidth: 720))
        XCTAssertTrue(RowColumns.albumColumn(rowWidth: 1200))
    }

    func testTheTitleTakes1Point4PartsToTheAlbums1() {
        let split = RowColumns.split(492, spacing: 12)
        XCTAssertEqual(split.title, 280)
        XCTAssertEqual(split.album, 200)
        XCTAssertEqual(split.title + split.album, 480, "the gap between them is left out")
        let none = RowColumns.split(4, spacing: 12)
        XCTAssertEqual(none.title, 0)
        XCTAssertEqual(none.album, 0)
    }

    func testTheTrailingColumnsKeepFixedWidths() {
        XCTAssertEqual(RowColumns.heart, 32)
        XCTAssertEqual(RowColumns.length, 48)
        XCTAssertEqual(RowColumns.gap, 4)
        XCTAssertEqual(RowControl.moreSide, 28)
    }

    func testAnAlbumsOwnPageLeavesTheAlbumOut() {
        XCTAssertTrue(TrackRowStyle.full.showsAlbum)
        XCTAssertTrue(TrackRowStyle.ranked.showsAlbum, "a chart shows the album")
        XCTAssertFalse(TrackRowStyle.album.showsAlbum)
        XCTAssertFalse(TrackRowStyle.compact.showsAlbum)
        XCTAssertTrue(TrackRowStyle.album.numbered)
        XCTAssertTrue(TrackRowStyle.ranked.numbered)
        XCTAssertFalse(TrackRowStyle.full.numbered)
    }

    func testALibrarySongsNamesLinkWhenItKnowsThem() {
        let song = TrackItem(id: "t1", track: .library(id: 1), title: "Song", artist: "Artist", album: "Album")
        XCTAssertEqual(song.librarySongID, 1)
        XCTAssertTrue(song.hasAlbumPage)
        XCTAssertTrue(song.hasArtistPage)
        let nameless = TrackItem(id: "t2", track: .library(id: 2), title: "Song", artist: "", album: nil)
        XCTAssertFalse(nameless.hasAlbumPage, "a name without a page is plain text")
        XCTAssertFalse(nameless.hasArtistPage)
    }

    func testASourceSongsNamesOpenTheSourcesPages() {
        let track = TrackReference.source(SourceSong(plugin: "p", id: "s1", title: "Song", artist: "Artist", album: "Album",
                                                     durationMs: nil, artworkURL: nil, isrc: nil))
        var item = TrackItem(id: "r1", track: track, title: "Song", artist: "Artist", album: "Album")
        item.source = "p"
        XCTAssertFalse(item.hasAlbumPage, "no album id from the source")
        XCTAssertFalse(item.hasArtistPage)
        item.sourceAlbumID = "al-1"
        item.sourceArtistID = "ar-1"
        XCTAssertTrue(item.hasAlbumPage)
        XCTAssertTrue(item.hasArtistPage)
        XCTAssertNil(item.librarySongID)
    }
}

@MainActor
final class ReturnFocusTests: XCTestCase {
    func testGoingBackNotesThePageItClosed() {
        let router = Router()
        router.pathChanged(from: [], to: [.playlist(1)])
        XCTAssertNil(router.returnTarget, "opening a page focuses nothing")
        router.pathChanged(from: [.playlist(1), .playlist(2)], to: [.playlist(1)])
        XCTAssertEqual(router.returnTarget, .playlist(2))
        XCTAssertFalse(router.takeReturnTarget(.playlist(1)))
        XCTAssertTrue(router.takeReturnTarget(.playlist(2)))
        XCTAssertNil(router.returnTarget, "the focus is taken once")
    }

    func testBackToThePlacesOwnPageFocusesTheFirstPagesCard() {
        let router = Router()
        router.pathChanged(from: [.playlist(1), .playlist(2)], to: [])
        XCTAssertEqual(router.returnTarget, .playlist(1))
    }

    func testMovingToAnotherPlaceFocusesNothing() {
        let router = Router()
        router.open(.playlist(1))
        router.select(.albums)
        router.pathChanged(from: [.playlist(1)], to: [])
        XCTAssertNil(router.returnTarget)
    }
}

final class MasterAndHiResTests: XCTestCase {
    func testTheLevelsAreInTheirOrder() {
        XCTAssertEqual(StreamingQualityOption.allCases, [.auto, .master, .hiRes, .lossless, .high, .normal, .low])
    }

    func testSettingsListsMasterAndHiResOnlyWhereASourceOffersThem() {
        XCTAssertEqual(StreamingQualityOption.settingsLevels(offered: [.lossless, .high], chosen: .auto),
                       [.auto, .lossless, .high, .normal, .low])
        XCTAssertEqual(StreamingQualityOption.settingsLevels(offered: [.hiRes, .lossless], chosen: .auto),
                       [.auto, .hiRes, .lossless, .high, .normal, .low])
        XCTAssertEqual(StreamingQualityOption.settingsLevels(offered: [], chosen: .master),
                       [.auto, .master, .lossless, .high, .normal, .low], "the chosen level stays listed")
    }

    func testTheMenuListsWhatTheCoreOffers() {
        let menu = QualityMenuContent(playing: nil, offered: [.master, .hiRes, .lossless, .high], chosen: .master,
                                      note: nil)
        XCTAssertEqual(menu.levels, [.auto, .master, .hiRes, .lossless, .high])
        XCTAssertEqual(menu.badge, "Master")
    }
}

@MainActor
final class SourceAccountsTests: XCTestCase {
    private func source(_ accounts: [SourceAccount]) -> SourcePlugin {
        var plugin = Fixture.plugin(methods: [.qr])
        plugin.accounts = accounts
        plugin.account = accounts.first(where: \.active)?.name
        return plugin
    }

    func testTheActiveAccountIsTheOneTheCoreMarks() {
        let plugin = source([SourceAccount(id: "a1", name: "Ann", active: false),
                             SourceAccount(id: "a2", name: "Bo", active: true)])
        XCTAssertEqual(plugin.activeAccount?.id, "a2")
        XCTAssertEqual(plugin.account, "Bo")
        XCTAssertNil(Fixture.plugin().activeAccount)
    }

    func testAccountsAreSwitchedAddedAndSignedOutByTheCoresIds() {
        let client = FakeCoreClient()
        let store = SourcesStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        let plugin = source([SourceAccount(id: "a1", name: "Ann", active: true),
                             SourceAccount(id: "a2", name: "Bo", active: false)])
        store.switchAccount(plugin.id, to: "a2")
        XCTAssertEqual(client.sent.last, .switchAccount(plugin: plugin.id, account: "a2"))
        store.signOut(plugin)
        XCTAssertEqual(client.sent.last, .signOutAccount(plugin: plugin.id, account: "a1"), "the active account")
        store.addAccount(plugin, method: .qr)
        XCTAssertEqual(client.sent.last, .addAccount(plugin: plugin.id, method: .qr))
        XCTAssertEqual(store.signIn?.plugin, plugin.id, "its steps show in the sign-in sheet")
    }

    func testSignOutWithoutTheAccountListSignsOutTheSource() {
        let client = FakeCoreClient()
        let store = SourcesStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        var plugin = Fixture.plugin()
        plugin.account = "Ann"
        store.signOut(plugin)
        XCTAssertEqual(client.sent.last, .logout(plugin: plugin.id))
    }
}

@MainActor
final class CommunityDownloadsTests: XCTestCase {
    private func song(_ id: String, plugin: String = "org.example.community") -> SourceSong {
        SourceSong(plugin: plugin, id: id, title: id, artist: nil, album: nil, durationMs: nil, artworkURL: nil,
                   isrc: nil)
    }

    func testTheFirstDownloadFromACommunityPluginAsksFirst() {
        let client = FakeCoreClient()
        let store = DownloadsStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        store.warningService = { $0 == "org.example.community" ? "Example" : nil }
        store.download(.track(song("a")))
        store.download(.track(song("b")))
        XCTAssertTrue(client.sent.isEmpty, "nothing downloads before the warning is accepted")
        XCTAssertEqual(store.pendingWarning?.service, "Example")
        XCTAssertEqual(store.pendingWarning?.requests.count, 2)

        store.acceptWarning()
        XCTAssertEqual(client.sent, [.acknowledgeDownloads(plugin: "org.example.community"),
                                     .download(.track(song("a"))), .download(.track(song("b")))])
        XCTAssertNil(store.pendingWarning)
        store.download(.track(song("c")))
        XCTAssertEqual(client.sent.last, .download(.track(song("c"))), "asked once per plugin")
    }

    func testCancelDownloadsNothingAndOtherSourcesNeverAsk() {
        let client = FakeCoreClient()
        let store = DownloadsStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        store.warningService = { $0 == "org.example.community" ? "Example" : nil }
        store.download(.track(song("a")))
        store.dismissWarning()
        XCTAssertNil(store.pendingWarning)
        XCTAssertTrue(client.sent.isEmpty)
        store.download(.collection(plugin: "org.jellyfesh.jellyfin", id: "al", kind: .album))
        XCTAssertEqual(client.sent, [.download(.collection(plugin: "org.jellyfesh.jellyfin", id: "al", kind: .album))])
    }

    func testPreviewsAndProtectedFilesSayWhy() {
        XCTAssertEqual(DownloadsStore.problem(.preview(service: "Example")),
                       "Example only lets your account play a preview of this song.")
        XCTAssertEqual(DownloadsStore.problem(.protected(service: "Example")),
                       "Example sent a protected file, which Jellyfesh doesn't download.")
    }
}

final class SourceOfferTests: XCTestCase {
    func testOneLineForEachOfferInTheCoresOrder() {
        var plugin = Fixture.plugin()
        plugin.offers = [.search, .likedSongs, .qualityLevels, .remotePlayback]
        plugin.qualities = [.master, .hiRes, .lossless, .high]
        XCTAssertEqual(SourceOfferText.lines(for: plugin), [
            "Songs, albums, artists and playlists in Search",
            "Your liked songs",
            "Streaming up to Master",
            "Plays on Example's own apps and devices",
        ])
        XCTAssertEqual(SourceOfferText.title(service: "Example"), "What Example Gives Jellyfesh")
    }

    func testQualityLevelsWithoutALevelSaysNothing() {
        var plugin = Fixture.plugin()
        plugin.offers = [.qualityLevels, .downloads]
        XCTAssertEqual(SourceOfferText.lines(for: plugin), ["Downloads"])
    }
}

@MainActor
final class NowPlayingBackgroundTests: XCTestCase {
    private func theme() -> ThemeStore {
        let palette = ThemePalette(hue: 200, colors: [:])
        let store = ThemeStore()
        store.apply(ThemeState(uid: 1, hue: 200, fromArtwork: true, light: palette, dark: palette,
                               backdropLight: "backdrop-light", backdropDark: "backdrop-dark",
                               blurredCoverLight: "cover-light", blurredCoverDark: "cover-dark"))
        return store
    }

    func testEachBackgroundDrawsItsOwnBake() {
        let store = theme()
        XCTAssertEqual(NowPlayingBackdrop.path(for: .artwork, theme: store, dark: false), "backdrop-light")
        XCTAssertEqual(NowPlayingBackdrop.path(for: .blurredCover, theme: store, dark: false), "cover-light")
        XCTAssertEqual(NowPlayingBackdrop.path(for: .blurredCover, theme: store, dark: true), "cover-dark")
        XCTAssertNil(NowPlayingBackdrop.path(for: .misty, theme: store, dark: true), "the Misty field")
        XCTAssertEqual(BackdropOption.allCases, [.artwork, .blurredCover, .misty])
    }

    func testWithoutACoverTheBlurredCoverShowsTheField() {
        XCTAssertNil(NowPlayingBackdrop.path(for: .blurredCover, theme: ThemeStore(), dark: false))
    }

    func testAFrostedChoiceKeptOnThisMacMovesToTheCoreOnce() {
        XCTAssertEqual(PanelMaterial.moved(stored: "frosted", inCore: .solid), .frosted)
        XCTAssertNil(PanelMaterial.moved(stored: "frosted", inCore: .frosted), "the core has it already")
        XCTAssertNil(PanelMaterial.moved(stored: "solid", inCore: .solid))
        XCTAssertNil(PanelMaterial.moved(stored: nil, inCore: .solid))
        XCTAssertEqual(AppSettings.defaults.panelMaterial, .solid)
        XCTAssertEqual(AppSettings.defaults.nowPlayingBackground, .artwork)
    }
}

@MainActor
final class SourceAlbumsAndArtistsTests: XCTestCase {
    private func list(_ part: SourceListPart, _ ids: [String], kind: ResultKind) -> SourceList {
        SourceList(part: part, entries: ids.map { SourceListEntry(item: Fixture.result($0, source: "p", kind: kind),
                                                                  owned: false, songsListed: true) },
                   total: nil, next: nil, refreshedAtMs: 1_000, loading: false, error: nil)
    }

    func testAlbumsAndArtistsShowEachSourcesOwnList() {
        let store = SourceLibraryStore(client: FakeCoreClient(), tracker: CommandTracker(), toasts: ToastCenter())
        store.apply(SourceLibraryState(version: 1, sources: [
            SourceLibraryInfo(plugin: "p", name: "Jellyfin", attribution: nil, lists: [
                list(.likedSongs, ["s1"], kind: .track), list(.likedAlbums, ["al1"], kind: .album),
                list(.likedArtists, [], kind: .artist),
            ]),
            SourceLibraryInfo(plugin: "q", name: "Subsonic", attribution: nil, lists: [
                list(.likedArtists, ["ar1"], kind: .artist),
            ]),
        ]))
        XCTAssertEqual(store.sections(.likedAlbums).map(\.plugin), ["p"])
        XCTAssertEqual(store.sections(.likedAlbums).first?.lists.map(\.part), [.likedAlbums], "that list alone")
        XCTAssertEqual(store.sections(.likedArtists).map(\.plugin), ["q"], "an empty list is left out")
    }

    func testAlbumsAndArtistsRefreshTheListsWhenTheyOpen() {
        let client = FakeCoreClient()
        let store = SourceLibraryStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        store.pageOpened(.albums)
        XCTAssertEqual(client.sent.last, .refreshSourceLibrary(plugin: nil))
        store.pageOpened(.artists)
        XCTAssertEqual(client.sent.count, 2, "each page asks once")
    }
}

@MainActor
final class ForYouTests: XCTestCase {
    private func shelf(_ plugin: String, items: Int = 0, loading: Bool = false, error: String? = nil) -> ForYouSourceShelf {
        ForYouSourceShelf(plugin: plugin, name: plugin, attribution: nil,
                          items: (0..<items).map { Fixture.result("\(plugin)\($0)", source: plugin, kind: .album) },
                          refreshedAtMs: 1_000, loading: loading, error: error)
    }

    func testThePageAsksForWhatIsStaleAndTryAgainForOneSource() {
        let client = FakeCoreClient()
        let store = ForYouStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        store.appeared()
        XCTAssertEqual(client.sent.last, .refreshForYou(plugin: nil))
        store.retry("p")
        XCTAssertEqual(client.sent.last, .refreshForYou(plugin: "p"))
    }

    func testShelvesPlaceholdersAndTheEmptyPage() {
        let store = ForYouStore(client: FakeCoreClient(), tracker: CommandTracker(), toasts: ToastCenter())
        XCTAssertFalse(store.isEmpty, "placeholders until the core answers")
        store.apply(ForYouState(version: 1, sources: [shelf("a", items: 3), shelf("b"), shelf("c", loading: true),
                                                      shelf("d", error: "Offline")],
                                because: [], becauseLoading: true, becauseRefreshedAtMs: nil))
        XCTAssertEqual(store.sourceShelves.map(\.plugin), ["a", "c", "d"], "a source with nothing is left out")
        XCTAssertTrue(store.becausePlaceholders)
        XCTAssertFalse(store.isEmpty)
        store.apply(ForYouState(version: 2, sources: [shelf("b")], because: [], becauseLoading: false,
                                becauseRefreshedAtMs: 2_000))
        XCTAssertTrue(store.isEmpty, "Nothing for You Yet")
        XCTAssertEqual(ForYouText.because("Glass Harbour"), "Because You Played Glass Harbour")
    }

    func testForYouFollowsHomeAndIsHomesOnPhones() {
        let router = Router()
        router.select(.forYou)
        XCTAssertEqual(router.tab, .home, "a section of Home in the phone layout")
        XCTAssertFalse(SidebarItem.forYou.isLibraryPlace)
    }
}

@MainActor
final class CSVPlaylistImportTests: XCTestCase {
    private func progress(_ request: CommandID, done: UInt32, finished: Bool = false) -> PlaylistImportProgress {
        PlaylistImportProgress(request: request, name: "Road Trip", total: 10, done: done, found: done,
                               searching: !finished, finished: finished, playlist: finished ? 4 : nil,
                               missing: finished ? [MissingImportSong(title: "Lost", artist: "Nobody")] : [])
    }

    func testTheImportStartedHereShowsItsProgressThenItsResult() {
        let client = FakeCoreClient()
        let store = LibraryStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        store.importPlaylist("/tmp/road-trip.csv")
        XCTAssertEqual(client.sent.last, .importPlaylist(path: "/tmp/road-trip.csv"))
        let request = client.lastCommandID
        store.apply(importProgress: progress(999, done: 1))
        XCTAssertNil(store.playlistImport, "another import is not this window's")
        store.apply(importProgress: progress(request, done: 3))
        XCTAssertEqual(store.playlistImport?.done, 3)

        store.cancelPlaylistImport()
        XCTAssertEqual(client.sent.last, .cancelPlaylistImport(request: request), "keeps what was found")
        store.apply(importProgress: progress(request, done: 9, finished: true))
        XCTAssertEqual(store.playlistImport?.missing.map(\.title), ["Lost"])
        store.dismissPlaylistImport()
        XCTAssertNil(store.playlistImport)
    }
}

@MainActor
final class AiSortingTests: XCTestCase {
    private func group(_ key: String, name: String? = nil, songs: Int = 2) -> SortedGroup {
        SortedGroup(key: key, name: name, songs: (0..<songs).map {
            SortedSong(position: UInt32($0), track: .library(id: Int64($0)), entry: Int64($0), guessed: false)
        })
    }

    private func state(phase: GroupingPhase, collection: CollectionReference = .playlist(id: 7),
                       canSort: Bool = true) -> AiSortingState {
        AiSortingState(version: 1, available: true, plugin: "org.jellyfesh.ai-sorting", engine: nil,
                       needs: [.mood: .model(id: "granite", name: "Granite", bytes: 70_000_000)], models: [],
                       grouping: SongGrouping(id: 1, collection: collection, by: .language, phase: phase,
                                              canSortPlaylist: canSort, canMakePlaylists: true,
                                              groups: [group("yue"), group("zxx")]))
    }

    func testSortIsOfferedForJellyfeshAndSourcePlaylists() {
        let store = AiSortingStore(client: FakeCoreClient(), tracker: CommandTracker(), toasts: ToastCenter())
        XCTAssertFalse(store.offers(.playlist(id: 1)), "not while AI Sorting is off")
        store.apply(state(phase: .done))
        XCTAssertTrue(store.offers(.playlist(id: 1)))
        XCTAssertTrue(store.offers(.source(plugin: "p", id: "x", kind: .playlist)))
        XCTAssertFalse(store.offers(.source(plugin: "p", id: "x", kind: .album)))
        XCTAssertFalse(store.offers(.album(id: 1)))
        XCTAssertEqual(store.need(.mood), .model(id: "granite", name: "Granite", bytes: 70_000_000))
        XCTAssertEqual(store.need(.singer), .nothing)
    }

    func testTheSheetGroupsSortsAndMakesPlaylists() {
        let client = FakeCoreClient()
        let store = AiSortingStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        store.apply(state(phase: .running(progress: 0.4)))
        store.open(.playlist(id: 7), name: "Road Trip")
        store.group(by: .language)
        XCTAssertEqual(client.sent.last, .groupSongs(.playlist(id: 7), by: .language))
        XCTAssertNotNil(store.grouping, "the core's grouping is this playlist's")

        store.apply(state(phase: .done))
        store.sortPlaylist()
        XCTAssertEqual(client.sent.last, .sortPlaylistByGroups(id: 7))
        store.makePlaylists()
        guard case .makeGroupPlaylists(let names)? = client.sent.last else { return XCTFail("no playlists asked for") }
        XCTAssertEqual(names.map(\.group), ["yue", "zxx"])
        XCTAssertEqual(names.last?.name, "Road Trip – Instrumental")
    }

    func testClosingStopsAGroupingStillRunning() {
        let client = FakeCoreClient()
        let store = AiSortingStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        store.apply(state(phase: .running(progress: 0.1)))
        store.open(.playlist(id: 7), name: "Road Trip")
        store.close()
        XCTAssertEqual(client.sent.last, .cancelGrouping)
        XCTAssertNil(store.request)
    }

    func testASourcePlaylistCannotBeSortedInPlace() {
        let client = FakeCoreClient()
        let store = AiSortingStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        let source = CollectionReference.source(plugin: "p", id: "x", kind: .playlist)
        store.apply(state(phase: .done, collection: source, canSort: false))
        store.open(source, name: "Mix")
        store.sortPlaylist()
        XCTAssertTrue(client.sent.isEmpty)
    }

    func testGroupsAreNamedInTheAppsWords() {
        let english = Locale(identifier: "en")
        XCTAssertEqual(AiSortingText.name(of: group("yue"), by: .language, locale: english), "Cantonese")
        XCTAssertEqual(AiSortingText.name(of: group("zxx"), by: .language, locale: english), "Instrumental")
        XCTAssertEqual(AiSortingText.name(of: group("und"), by: .language, locale: english), "Unknown Language")
        XCTAssertEqual(AiSortingText.name(of: group("", name: nil), by: .singer), "Unknown Singer")
        XCTAssertEqual(AiSortingText.name(of: group("s1", name: "Faye Wong"), by: .singer), "Faye Wong")
        XCTAssertEqual(AiSortingText.name(of: group("rnb"), by: .style), "R&B & Soul")
        XCTAssertEqual(AiSortingText.name(of: group("tag:city pop", name: "City Pop"), by: .style), "City Pop")
        XCTAssertEqual(AiSortingText.name(of: group("und"), by: .style), "Unknown Style")
        XCTAssertEqual(AiSortingText.name(of: group("no-lyrics"), by: .mood), "No Lyrics")
        XCTAssertEqual(AiSortingText.name(of: group("calm"), by: .mood), "Calm")
        XCTAssertEqual(AiSortingText.title("Road Trip"), "Sort “Road Trip”")
        XCTAssertEqual(AiSortingText.playlistName("Road Trip", group: "Calm"), "Road Trip – Calm")
    }
}

@MainActor
final class LibraryArtworkHashTests: XCTestCase {
    func testALibraryItemsHashComesBeforeItsPicture() {
        var item = Fixture.result("1", source: "library", kind: .album)
        item.artwork = .url("https://example.com/cover.jpg")
        XCTAssertEqual(item.artworkSource, .url("https://example.com/cover.jpg"), "as before without a hash")
        item.artworkHash = "abc123"
        XCTAssertEqual(item.artworkSource, .hash("abc123"), "the library's thumbnail first")
        var bare = Fixture.result("2", source: "p", kind: .track)
        bare.artwork = nil
        XCTAssertNil(bare.artworkSource)
    }

    func testSearchDrawsTheHashTheCoreGives() {
        let search = SearchStore(client: FakeCoreClient(), tracker: CommandTracker())
        var song = Fixture.result("7", source: "p", kind: .track)
        song.artwork = .url("https://example.com/source.jpg")
        XCTAssertEqual(search.artwork(for: song), .url("https://example.com/source.jpg"))
        song.artworkHash = "feed"
        XCTAssertEqual(search.artwork(for: song), .hash("feed"), "a library song in merged search")
    }
}
