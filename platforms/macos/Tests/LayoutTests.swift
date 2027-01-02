// v0.0.8: one layout, Jellyfesh Web's (ADR-0023): the web's breakpoints, the sidebar panel and the
// phone tabs, and Settings and About as pages of the main window.

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

@MainActor
final class SettingsPageTests: XCTestCase {
    func testSettingsIsAPageOfTheMainWindow() {
        let model = AppModel(client: FakeCoreClient())
        model.router.select(.albums)
        model.router.showNowPlaying(true)
        model.openSettings(.about)
        XCTAssertEqual(model.router.selection, .settings)
        XCTAssertEqual(model.settingsTab, .about, "About Jellyfesh opens Settings › About")
        XCTAssertFalse(model.router.nowPlayingShown, "Now Playing closes over it")

        model.router.select(.home)
        model.openSettings()
        XCTAssertEqual(model.router.selection, .settings)
        XCTAssertEqual(model.settingsTab, .about, "Settings… opens the section shown last")
    }

    func testTheSectionsAreInTheSpecsOrder() {
        XCTAssertEqual(SettingsTab.allCases, [.appearance, .playback, .library, .downloads, .sources, .extensions, .about])
    }

    /// The commands that have a key now, each with the first of its keys, in the look's order (ADR-0052).
    func testAboutListsTheCommandsThatHaveAKey() {
        let shortcuts = AboutInfo.shortcuts(MacKeys.own)
        XCTAssertEqual(shortcuts.count, 26, "every command but the five without a key")
        XCTAssertEqual(shortcuts.prefix(4).map { "\($0.command.title) \($0.chord.sentence)" },
                       ["Play or Pause Space", "Stop ⌘.", "Next Song ⌘→", "Previous Song ⌘←"])
        XCTAssertEqual(shortcuts.first { $0.command == .skipForward }?.chord.sentence, "⇧→", "the first of its two")
        XCTAssertEqual(shortcuts.last?.command, .back)

        var recorded = MacKeys.own
        recorded[recorded.firstIndex { $0.command == .like }!].chords = [MacKeys.chord("Ctrl+Cmd+K")]
        XCTAssertEqual(AboutInfo.shortcuts(recorded).first { $0.command == .like }?.chord.sentence, "⌃⌘K",
                       "a recorded key shows at once")
    }
}

@MainActor
final class ShellLayoutTests: XCTestCase {
    func testTheWebsBreakpoints() {
        XCTAssertTrue(ShellLayout(width: 760).showsTabs, "up to 760 pt: the phone tabs")
        XCTAssertFalse(ShellLayout(width: 760).showsSidebar)
        XCTAssertTrue(ShellLayout(width: 761).showsSidebar, "from 761 pt: the sidebar panel")
        XCTAssertFalse(ShellLayout(width: 761).showsTabs)
        XCTAssertFalse(ShellLayout(width: 899).showsPlayerBar, "the capsule under 900 pt")
        XCTAssertTrue(ShellLayout(width: 900).showsPlayerBar, "the player bar from 900 pt of window")
        XCTAssertLessThan(ShellLayout.minimumWidth, ShellLayout.narrowMax, "narrow windows can be had")
    }

    func testThePagesFadeAboveWhatFloatsAtTheBottom() {
        XCTAssertEqual(ShellLayout.bottomZone(playerHeight: nil, tabs: false), 0)
        XCTAssertEqual(ShellLayout.bottomZone(playerHeight: 80, tabs: false), 96)
        XCTAssertEqual(ShellLayout.bottomZone(playerHeight: nil, tabs: true), 92, "the tabs and their margin")
        XCTAssertEqual(ShellLayout.bottomZone(playerHeight: 64, tabs: true), 172)
    }

    func testThePlayerFloatsOverEveryPageButNowPlaying() {
        XCTAssertTrue(ShellLayout.showsPlayer(hasTrack: true, nowPlayingShown: false))
        XCTAssertFalse(ShellLayout.showsPlayer(hasTrack: true, nowPlayingShown: true), "Now Playing has its own dock")
        XCTAssertFalse(ShellLayout.showsPlayer(hasTrack: false, nowPlayingShown: false))
    }

    /// The bar beside the panel in the narrowest window that shows it (900 pt).
    private static let narrowestBar = SeekGeometry.playerBarMinWidth - ShellLayout.sidebarWidth - ShellLayout.margin
        - 2 * LuminousGeometry.playerMargin

    func testANarrowBarFoldsTheVolumeThenTheMiniPlayerButtonThenLyricsAndQueue() {
        // Room for the title (docs/ui.md v0.0.10): under 1,100 pt the volume folds into its button,
        // under 800 pt the mini player button moves into More, under 760 pt Lyrics and Queue go.
        let narrowest = Self.narrowestBar
        XCTAssertFalse(PlayerBarLayout.showsVolumeLine(barWidth: narrowest), "a 900 pt window beside the panel")
        XCTAssertTrue(PlayerBarLayout.showsVolumeButton(barWidth: narrowest), "scrolling over it still works")
        XCTAssertFalse(PlayerBarLayout.showsMiniPlayerButton(barWidth: narrowest), "More has Open Mini Player")
        XCTAssertFalse(PlayerBarLayout.showsPaneButtons(barWidth: narrowest), "Now Playing still has them")
        XCTAssertFalse(PlayerBarLayout.showsPaneButtons(barWidth: 759))
        XCTAssertTrue(PlayerBarLayout.showsPaneButtons(barWidth: 760), "from 760 pt, as in v0.0.9")
        XCTAssertFalse(PlayerBarLayout.showsMiniPlayerButton(barWidth: 799))
        XCTAssertTrue(PlayerBarLayout.showsMiniPlayerButton(barWidth: 800))
        let defaultWindow = 1180 - ShellLayout.sidebarWidth - ShellLayout.margin - 2 * LuminousGeometry.playerMargin
        XCTAssertFalse(PlayerBarLayout.showsVolumeLine(barWidth: defaultWindow), "folded in the default window")
        XCTAssertTrue(PlayerBarLayout.showsMiniPlayerButton(barWidth: defaultWindow))
        XCTAssertFalse(PlayerBarLayout.showsVolumeLine(barWidth: 1099))
        XCTAssertTrue(PlayerBarLayout.showsVolumeLine(barWidth: 1100))
        XCTAssertFalse(PlayerBarLayout.showsVolumeButton(barWidth: 1100))
        XCTAssertLessThan(NowPlayingDock.compactBelow, SeekGeometry.playerBarMinWidth)
    }

    func testTheBarsColumnsKeepToTheirOwnWidthsAtEveryWidth() {
        // The artwork and lines with no room left for the lines: 6 pt, the 56 pt artwork, 12 pt,
        // 8 pt; then the heart's 4 and 32 pt (v0.0.10).
        let artworkAlone: CGFloat = 6 + 56 + 12 + 8
        XCTAssertEqual(PlayerBarLayout.heartColumn, 36)
        for barWidth in stride(from: Self.narrowestBar, through: 1280, by: 2) {
            let row = barWidth - PlayerBarLayout.leadingInset - PlayerBarLayout.trailingInset
            let tools = Self.widestTools(barWidth: barWidth)
            let columns = PlayerBarLayout.columns(width: row, tools: tools)
            XCTAssertEqual(columns.lines + columns.transport + tools + 2 * PlayerBarLayout.columnSpacing, row,
                           accuracy: 0.01, "nothing runs past the bar at \(barWidth) pt")
            XCTAssertGreaterThanOrEqual(columns.transport, PlayerBarLayout.transportWidths.lowerBound,
                                        "the five buttons fit at \(barWidth) pt")
            XCTAssertGreaterThanOrEqual(columns.lines, artworkAlone + PlayerBarLayout.heartColumn,
                                        "the artwork and the heart fit at \(barWidth) pt")
        }
    }

    func testTheLinesGrowToTheirComfortableWidthBeforeTheTransportGrows() {
        let wide = PlayerBarLayout.columns(width: 1256, tools: 400)
        XCTAssertEqual(wide.transport, 340, "the web's widest")
        XCTAssertEqual(wide.lines, 1256 - 400 - 32 - 340, "the lines take the rest")
        let middle = PlayerBarLayout.columns(width: 900, tools: 300)
        XCTAssertEqual(middle.lines, PlayerBarLayout.linesComfortableWidth + PlayerBarLayout.heartColumn,
                       "the lines first, with the heart beside them")
        XCTAssertEqual(middle.transport,
                       900 - 300 - 32 - PlayerBarLayout.linesComfortableWidth - PlayerBarLayout.heartColumn)
        // The owner's window (about 1000 pt with the sidebar): a 761 pt bar with Lyrics and Queue,
        // and a 1000 pt window's 720 pt bar. The title keeps its v0.0.9 room, about 14 characters,
        // beside the heart.
        XCTAssertTrue(PlayerBarLayout.showsPaneButtons(barWidth: 761))
        for barWidth: CGFloat in [720, 761] {
            let shown = PlayerBarLayout.columns(
                width: barWidth - PlayerBarLayout.leadingInset - PlayerBarLayout.trailingInset,
                tools: Self.tools(barWidth: barWidth, badge: Self.lossless))
            XCTAssertEqual(shown.transport, 220, "the transport waits at its narrowest")
            XCTAssertGreaterThanOrEqual(shown.lines - (6 + 56 + 12 + 8) - PlayerBarLayout.heartColumn, 100,
                                        "room for about 14 characters at \(barWidth) pt, heart included")
        }
        let narrow = PlayerBarLayout.columns(width: 700, tools: 300)
        XCTAssertEqual(narrow.transport, 220)
        XCTAssertEqual(narrow.lines, 700 - 300 - 32 - 220)
        let cramped = PlayerBarLayout.columns(width: 600, tools: 300)
        XCTAssertEqual(cramped.transport, 220, "never narrower than its buttons while they fit")
        XCTAssertEqual(cramped.lines, 600 - 300 - 32 - 220)
    }

    /// The quality badge at its widest and as "Lossless" draws it (about 90 pt), each with its 4 pt
    /// margin.
    private static let widestBadge: CGFloat = QualityBadge.widest + 4
    private static let lossless: CGFloat = 90 + 4

    /// The tools at their widest at a bar width: the widest badge while the engine plays (a remote
    /// session's badge is a level's name, so its device button keeps within this width).
    private static func widestTools(barWidth: CGFloat) -> CGFloat {
        tools(barWidth: barWidth, badge: widestBadge)
    }

    /// The tools at a bar width, as PlayerBarTools draws them 2 pt apart: the badge, Lyrics and
    /// Queue, the volume (its line, 150 pt and 4 pt each side, or its button), the mini player
    /// button and More, each button 40 pt.
    private static func tools(barWidth: CGFloat, badge: CGFloat) -> CGFloat {
        var widths: [CGFloat] = [badge]
        if PlayerBarLayout.showsPaneButtons(barWidth: barWidth) { widths += [40, 40] }
        if PlayerBarLayout.showsVolumeLine(barWidth: barWidth) {
            widths.append(150 + 8)
        } else if PlayerBarLayout.showsVolumeButton(barWidth: barWidth) {
            widths.append(40)
        }
        if PlayerBarLayout.showsMiniPlayerButton(barWidth: barWidth) { widths.append(40) }
        widths.append(40)
        return widths.reduce(0, +) + 2 * CGFloat(widths.count - 1)
    }

    func testScrollingOverTheVolumeButtonChangesTheVolume() {
        XCTAssertEqual(VolumeButton.scrollChange(deltaY: 1, precise: false), 0.05, accuracy: 0.0001, "a wheel's line")
        XCTAssertEqual(VolumeButton.scrollChange(deltaY: -10, precise: true), -0.05, accuracy: 0.0001)
        XCTAssertEqual(VolumeButton.symbol(volume: 0), "speaker.slash.fill")
        XCTAssertEqual(VolumeButton.symbol(volume: 0.5), "speaker.wave.2.fill")
        XCTAssertEqual(VolumeButton.symbol(volume: 1), "speaker.wave.3.fill")
    }

    func testTheWordmarkShowsTheChosenIcon() {
        XCTAssertEqual(AppIconChoice.wordmarkThumbnail(for: "automatic", dark: false), "IconThumb-ice")
        XCTAssertEqual(AppIconChoice.wordmarkThumbnail(for: "automatic", dark: true), "IconThumb-steel")
        XCTAssertEqual(AppIconChoice.wordmarkThumbnail(for: "navy-tide", dark: true), "IconThumb-navy-tide")
        XCTAssertEqual(AppIconChoice.wordmarkThumbnail(for: "no-such-icon", dark: false), "IconThumb-ice")
    }
}

/// A row of Settings (Views/Settings/SettingsCards.swift): its control beside its label as long as that keeps its room.
@MainActor
final class SettingsRowTests: XCTestCase {
    private final class Places {
        var control = CGRect.zero
    }

    /// Where a control stands in a row of a width.
    private func places(_ control: some View, in width: CGFloat) -> CGRect {
        let places = Places()
        let row = SettingsRow(title: Text(verbatim: "Name"), help: nil) {
            control.background {
                GeometryReader { place in
                    let _ = (places.control = place.frame(in: .global))
                    Color.clear
                }
            }
        }
        let host = NSHostingView(rootView: row.frame(width: width, height: 200, alignment: .top))
        host.frame = CGRect(x: 0, y: 0, width: width, height: 200)
        host.layoutSubtreeIfNeeded()
        return places.control
    }

    func testTheControlGoesUnderALabelThatHasNoRoom() {
        let fixed = Color.clear.frame(width: 200, height: 30)
        let beside = places(fixed, in: 600)
        XCTAssertEqual(beside.maxX, 600, accuracy: 0.5, "at the row's end")
        XCTAssertEqual(beside.midY, 30, accuracy: 0.5, "in its middle")
        XCTAssertEqual(places(fixed, in: 372).maxX, 372, accuracy: 0.5, "160 pt are left for the label")
        let under = places(fixed, in: 371)
        XCTAssertEqual(under.minX, 0, accuracy: 0.5)
        XCTAssertGreaterThan(under.minY, beside.minY)
    }

    func testAControlKeepsItsWidthAndOneThatStretchesTakesHalf() {
        // A font's long name takes more than half of the row, and is not cut.
        let name = Text(verbatim: "A font with a name of its own").font(.system(size: 15))
        let own = places(name.fixedSize(), in: 900).width
        XCTAssertGreaterThan(own, 160)
        XCTAssertEqual(places(name.lineLimit(1), in: own + 180).width, own, accuracy: 0.5)
        XCTAssertEqual(places(Color.clear.frame(minWidth: 100, maxWidth: .infinity).frame(height: 30), in: 600).width, 294,
                       accuracy: 0.5)
    }
}

/// A page's place is not the page's to say (Design/FillsItsPlace.swift): with a long page in it each question was dear.
@MainActor
final class FillsItsPlaceTests: XCTestCase {
    /// Counts how often it is asked for its size, in something as large as it is told.
    private struct Asked: Layout {
        final class Count { var asked = 0; var placed = CGRect.zero }
        var count: Count
        var size: CGSize

        func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
            count.asked += 1
            return size
        }

        func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {}
    }

    private func lays(_ anchor: UnitPoint) -> Asked.Count {
        let count = Asked.Count()
        // As the window has its pages: in stacks beside the places and under what floats over them.
        let window = HStack(spacing: 0) {
            Color.clear.frame(width: 100)
            VStack(spacing: 0) {
                ZStack {
                    Asked(count: count, size: CGSize(width: 60, height: 40)) { Color.clear }
                        .background {
                            GeometryReader { place in
                                let _ = (count.placed = place.frame(in: .global))
                                Color.clear
                            }
                        }
                        .fillsItsPlace(anchor)
                }
            }
        }
        let host = NSHostingView(rootView: window)
        host.frame = CGRect(x: 0, y: 0, width: 500, height: 300)
        host.layoutSubtreeIfNeeded()
        return count
    }

    func testWhatIsInItIsAskedForItsPlaceAlone() {
        let count = lays(.center)
        XCTAssertGreaterThan(count.asked, 0)
        XCTAssertLessThanOrEqual(count.asked, 2, "not by every stack around it")
        XCTAssertEqual(count.placed, CGRect(x: 270, y: 130, width: 60, height: 40), "in its middle")
        XCTAssertEqual(lays(.top).placed.origin, CGPoint(x: 270, y: 0))
    }
}

@MainActor
final class NavigationTests: XCTestCase {
    func testTheLibraryTabReturnsToTheLibrarysPlaceShownLast() {
        let router = Router()
        XCTAssertEqual(router.tab, .home)
        router.selectTab(.library)
        XCTAssertEqual(router.selection, .albums, "Albums first")
        router.select(.favorites)
        XCTAssertEqual(router.tab, .library)
        router.selectTab(.search)
        XCTAssertEqual(router.tab, .search)
        router.selectTab(.library)
        XCTAssertEqual(router.selection, .favorites)
        router.selectTab(.settings)
        XCTAssertEqual(router.selection, .settings)
    }

    func testAPlaylistMadeHereOpensOnPlaylists() {
        let router = Router()
        router.select(.songs)
        router.openPlaylist(7)
        XCTAssertEqual(router.selection, .playlists)
        XCTAssertEqual(router.path, [.playlist(7)])
        router.openPlaylist(8)
        XCTAssertEqual(router.path, [.playlist(8)], "one playlist page at a time")
    }

    func testEveryPlaceHasItsWordsAndGlyph() {
        XCTAssertEqual(SidebarItem.libraryPlaces, [.albums, .artists, .songs, .playlists, .favorites, .downloads])
        XCTAssertFalse(SidebarItem.home.isLibraryPlace)
        XCTAssertTrue(SidebarItem.downloads.isLibraryPlace)
        for item in SidebarItem.allCases {
            XCTAssertFalse(item.symbol.isEmpty)
        }
    }
}
