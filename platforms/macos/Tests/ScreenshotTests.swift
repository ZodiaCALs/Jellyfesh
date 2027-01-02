// Screenshots for CI (docs/testing.md, "Screenshots"). The main window's RootView is drawn with
// sample data in a window styled as the app's own (a hidden title bar over the field, the traffic
// lights where the system puts them), at the sizes and in the appearances that Now Playing and the
// corners are checked at, then in each state of ScreenshotScenes.swift; each picture is written as a
// PNG whose name ends in "-sample-data":
// the library (two artists, six albums), the covers, the lyrics and the backdrops are invented
// here, never read from a person's library. The mini player's layouts are pictured side by side
// (MiniPlayerPictures.swift). The real main window of the test host is captured
// too, as the core left it (nothing playing), then with the same sample song on Now Playing.
// diagnostics.txt (also in the test's output) records both windows' title bars, toolbars and
// safe areas, and where Now Playing's Library button, views control, mini player button and dock
// landed in the test's window, as the views report it (NowPlayingFrames).
//
// Only with JF_SNAPSHOT_DIR set, the folder the pictures go to (CI passes
// TEST_RUNNER_JF_SNAPSHOT_DIR to xcodebuild, which hands it to the test host), or when
// /tmp/jellyfesh-snapshots exists; otherwise the test is skipped.
//
// The window server draws the pictures (CGWindowListCreateImage on this process's own windows,
// which needs no Screen Recording permission), so materials, Liquid Glass and shadows show as on
// screen; when it gives nothing, the view's own drawing (cacheDisplay) stands in, without the
// materials' blur. diagnostics.txt says which one each picture used.

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

@MainActor
final class ScreenshotTests: XCTestCase {
    private var log: [String] = []
    /// The test's window grew wider than it was asked to be: the pictures after it are left out.
    private var grown = false

    func testScreenshots() async throws {
        guard let folder = Self.outputFolder() else {
            throw XCTSkip("Screenshots only with JF_SNAPSHOT_DIR (or /tmp/jellyfesh-snapshots)")
        }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let media = folder.appendingPathComponent(".media", isDirectory: true)
        let sample = try SampleLibrary(media: media)
        note("Jellyfesh screenshots, sample data (an invented library; nothing here is a person's music)")
        note("macOS \(ProcessInfo.processInfo.operatingSystemVersionString)")
        for screen in NSScreen.screens {
            note("screen \(screen.frame) visible \(screen.visibleFrame) scale \(screen.backingScaleFactor)")
        }
        let system = NSWorkspace.shared
        note("the system asks for less motion: \(system.accessibilityDisplayShouldReduceMotion), less transparency: "
            + "\(system.accessibilityDisplayShouldReduceTransparency)")

        // The test host's own window first, as the app's Window scene made it: anything that goes
        // wrong with the test's window below can then be told apart from the app's.
        let ownWindowOnly = ProcessInfo.processInfo.operatingSystemVersion.majorVersion >= 26
        await shootRealWindow(sample: sample, folder: folder, scenes: ownWindowOnly)

        // On macOS 26 (CI, Xcode 26.6) the test's own window, an NSHostingController's in a plain
        // NSWindow, widens pass after pass (NSHostingView sizing the window to its content) until
        // AppKit ends the test host with an Update Constraints exception, while the app's own
        // window, which its Window scene makes, keeps its size. Until that is understood, macOS 26
        // pictures the app's own window only.
        if ownWindowOnly {
            note("")
            note("macOS 26: the test's own window is left out; the pictures are the app's own window")
            await shootMiniPlayers(sample: sample, folder: folder)
            await shootShortcutKeys(folder: folder)
            await shootPluginGuide(folder: folder)
            await shootSignInDevice(folder: folder)
            await shootAccounts(folder: folder)
            await shootOpening(folder: folder)
            await shootBusySources(folder: folder)
            try finish(folder: folder, media: media)
            return
        }

        let client = sample.client(backdrop: .artwork)
        // A language of its own to choose, and not the one this Mac's Jellyfesh is in.
        let languages = "org.jellyfesh.ScreenshotTests"
        defer { UserDefaults.standard.removePersistentDomain(forName: languages) }
        let model = AppModel(client: client, language: LanguageStore(language: AppLanguage(
            defaults: UserDefaults(suiteName: languages) ?? .standard, domain: languages,
            systemLanguages: { ["en-GB"] }, inUse: "en")))
        // The words of a lyric fill, as they do for most people; every change is at its end.
        model.system.picture = PictureMode()
        model.start()
        await model.library.refresh(force: true)
        measureParts(model: model)
        let stage = ShotWindow(model: model, size: CGSize(width: 1180, height: 760))
        defer {
            stage.close()
            model.shutdown()
        }

        // Now Playing: every pane, both appearances, the three backdrops, short and narrow windows.
        let nowPlaying: [(String, CGSize, Bool, BackdropOption, NowPlayingPanel)] = [
            ("now-playing-lyrics-light", CGSize(width: 1180, height: 760), false, .artwork, .lyrics),
            ("now-playing-lyrics-dark", CGSize(width: 1180, height: 760), true, .artwork, .lyrics),
            ("now-playing-queue-light", CGSize(width: 1180, height: 760), false, .artwork, .queue),
            ("now-playing-info-dark", CGSize(width: 1180, height: 760), true, .artwork, .info),
            ("now-playing-misty-light", CGSize(width: 1180, height: 760), false, .misty, .lyrics),
            ("now-playing-misty-dark", CGSize(width: 1180, height: 760), true, .misty, .lyrics),
            ("now-playing-blurred-cover-dark", CGSize(width: 1180, height: 760), true, .blurredCover, .lyrics),
            ("now-playing-wide-light", CGSize(width: 1440, height: 900), false, .artwork, .lyrics),
            ("now-playing-short-light", CGSize(width: 1180, height: 600), false, .artwork, .lyrics),
            ("now-playing-smallest-light", CGSize(width: 600, height: 600), false, .artwork, .lyrics),
            ("now-playing-narrow-light", CGSize(width: 700, height: 760), false, .artwork, .queue),
        ]
        for (name, size, dark, backdrop, panel) in nowPlaying {
            sample.use(backdrop: backdrop, in: model)
            model.router.path = []
            model.router.showNowPlaying(true, panel: panel)
            await shoot(name, window: stage, size: size, dark: dark, folder: folder, probe: true)
        }
        // A title and names long enough to take two lines each, in a short window.
        sample.use(backdrop: .artwork, in: model)
        model.router.panel = .lyrics
        model.handle([.nowPlaying(sample.longNamesNowPlaying)])
        await shoot("now-playing-long-names-light", window: stage, size: CGSize(width: 1180, height: 640), dark: false,
                    folder: folder, probe: true)
        // The same in the shortest window with a look's largest type (×1.3), where the stage has
        // the least room between the bar and the dock.
        var largeType = LookState.luminous
        largeType.version = 1
        largeType.textScale = 1.3
        largeType.customized = true
        model.handle([.look(largeType)])
        await shoot("now-playing-large-type-light", window: stage, size: CGSize(width: 1180, height: 600), dark: false,
                    folder: folder, probe: true)
        model.handle([.look(.luminous)])
        model.handle(sample.events(backdrop: .artwork))
        model.router.showNowPlaying(false)

        // The pages under the floating player: covers, rows, the playing row, cards and the bar.
        let pages: [(String, CGSize, Bool, SidebarItem, Route?)] = [
            ("home-light", CGSize(width: 1180, height: 760), false, .home, nil),
            ("home-dark", CGSize(width: 1180, height: 760), true, .home, nil),
            ("albums-light", CGSize(width: 1180, height: 760), false, .albums, nil),
            ("albums-dark", CGSize(width: 1180, height: 760), true, .albums, nil),
            ("album-light", CGSize(width: 1180, height: 760), false, .albums, .album(sample.albumSummaries[0])),
            ("album-dark", CGSize(width: 1180, height: 760), true, .albums, .album(sample.albumSummaries[0])),
            ("songs-dark", CGSize(width: 1180, height: 760), true, .songs, nil),
            ("playlists-light", CGSize(width: 1180, height: 760), false, .playlists, nil),
            ("settings-light", CGSize(width: 1180, height: 760), false, .settings, nil),
            ("albums-capsule-light", CGSize(width: 860, height: 760), false, .albums, nil),
            ("albums-phone-dark", CGSize(width: 700, height: 760), true, .albums, nil),
            ("home-phone-light", CGSize(width: 700, height: 760), false, .home, nil),
        ]
        for (name, size, dark, place, route) in pages {
            model.router.path = []
            model.router.select(place)
            if let route { model.router.open(route) }
            await shoot(name, window: stage, size: size, dark: dark, folder: folder, probe: false)
        }

        // The rest, each from the library's Home and back (ScreenshotScenes.swift).
        let ownButtons = Self.buttonsMiddle(of: stage.window)
        for scene in ScreenshotScene.all {
            putBack(model, sample: sample, props: stage.props)
            // The page of the scene before goes, with how far it was scrolled and what was open in it.
            try? await Task.sleep(for: .milliseconds(200))
            scene.setUp(model, sample, stage.props)
            await shoot(scene.name, window: stage, size: scene.size, dark: scene.dark, scrolled: scene.scrolled,
                        then: scene.then, looksAt: scene.looksAt, folder: folder, probe: false)
            checkButtons(of: stage.window, model: model, system: ownButtons, scene: scene.name)
        }

        await shootMiniPlayers(sample: sample, folder: folder)
        await shootShortcutKeys(folder: folder)
        await shootPluginGuide(folder: folder)
        await shootSignInDevice(folder: folder)
        await shootAccounts(folder: folder)
        await shootOpening(folder: folder)
        await shootBusySources(folder: folder)
        try finish(folder: folder, media: media)
    }

    /// The notices of a source's long list (BusySourcePictures.swift).
    private func shootBusySources(folder: URL) async {
        for sheet in BusySourceSheet.all {
            let model = AppModel(client: FakeCoreClient())
            model.start()
            await shoot(BusySourceSheetView(sheet: sheet, stores: sheet.stores()).stores(model), as: sheet.name,
                        size: BusySourceSheet.size, dark: sheet.dark, folder: folder)
            model.shutdown()
        }
    }

    /// Customize's Shortcut Keys (ShortcutKeyPictures.swift).
    private func shootShortcutKeys(folder: URL) async {
        for sheet in ShortcutKeySheet.all {
            let client = FakeCoreClient()
            client.state.sources.plugins = [CustomizeSample.plugin]
            let model = AppModel(client: client)
            model.start()
            sheet.setUp(model.recorder, client)
            await shoot(ShortcutKeySheetView(dark: sheet.dark).stores(model), as: sheet.name,
                        size: CGSize(width: 680, height: 560), dark: sheet.dark, folder: folder)
            model.shutdown()
        }
    }

    /// The plugin guide's pages (PluginGuidePictures.swift).
    private func shootPluginGuide(folder: URL) async {
        for shot in PluginGuideShot.all {
            let client = FakeCoreClient()
            client.state.sources = shot.sources
            let model = AppModel(client: client)
            model.start()
            model.pluginGuide.show()
            model.pluginGuide.turn(by: shot.page, of: PluginGuidePage.pages(installs: !shot.store).count)
            await shoot(PluginGuideShotView(shot: shot).stores(model), as: shot.name, size: PluginGuideSheet.size,
                        dark: shot.dark, folder: folder)
            model.shutdown()
        }
    }

    /// Sign In This Device, the Pro sheet and Enter Code (SignInDevicePictures.swift).
    private func shootSignInDevice(folder: URL) async {
        for shot in SignInDeviceShot.all {
            let client = FakeCoreClient()
            client.state.pro = shot.state
            let model = AppModel(client: client)
            model.start()
            await shoot(SignInDeviceShotView(shot: shot).stores(model), as: shot.name, size: nil, dark: shot.dark,
                        folder: folder)
            model.shutdown()
        }
    }

    /// Jellyfesh Pro accounts (AccountPictures.swift).
    private func shootAccounts(folder: URL) async {
        for shot in AccountShot.all {
            let client = FakeCoreClient()
            client.state.pro = shot.state
            let model = AppModel(client: client)
            model.start()
            await shoot(AccountShotView(shot: shot).stores(model), as: shot.name, size: nil, dark: shot.dark, folder: folder)
            model.shutdown()
        }
    }

    /// The opening animation (OpeningPictures.swift).
    private func shootOpening(folder: URL) async {
        for shot in OpeningShot.all {
            await shoot(OpeningShotView(shot: shot), as: shot.name, size: shot.size, dark: shot.dark, folder: folder)
        }
    }

    /// A view by itself, in a window of its size (nil: the size it takes).
    private func shoot(_ content: some View, as name: String, size: CGSize?, dark: Bool, folder: URL) async {
        let view = NSHostingView(rootView: content)
        let size = size ?? view.fittingSize
        view.sizingOptions = []
        let window = NSWindow(contentRect: CGRect(origin: CGPoint(x: 20, y: 80), size: size), styleMask: [.borderless],
                              backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        window.contentView = view
        window.orderFrontRegardless()
        await settle(window, seconds: 1.2)
        note("")
        note("== \(name)-sample-data.png")
        await drawAgain(window)
        save(window, as: folder.appendingPathComponent("\(name)-sample-data.png"))
        window.close()
    }

    /// The mini player: its layouts side by side (MiniPlayerPictures.swift), then the real window in three
    /// of them, whose outline and shadow are the window server's.
    private func shootMiniPlayers(sample: SampleLibrary, folder: URL) async {
        let client = sample.client(backdrop: .artwork)
        let model = AppModel(client: client)
        model.system.picture = PictureMode()
        model.start()
        defer { model.shutdown() }
        for sheet in MiniPlayerSheet.all {
            model.handle([sample.look { look in
                look.customized = sheet.largeType
                look.textScale = sheet.largeType ? 1.3 : 1
            }] + sample.events(backdrop: .artwork) + sample.playing(SampleLibrary.sungLyrics, atMs: 7_050))
            if sheet.nothingPlays {
                model.handle([.nowPlaying(nil), .queue(.empty), .playback(CoreState.offline.playback)])
            }
            await shoot(MiniPlayerSheetView(sheet).stores(model), as: sheet.name, size: sheet.size, dark: sheet.dark,
                        folder: folder)
        }

        model.handle(sample.events(backdrop: .artwork) + sample.playing(SampleLibrary.sungLyrics, atMs: 7_050))
        let player = model.miniPlayer
        let host = MiniPlayerWindow(player: player, content: { AnyView(MiniPlayerView().stores(model)) },
                                    tab: { AnyView(MiniPlayerTab().stores(model)) }, menu: { NSMenu() },
                                    movement: { Moves() }, placeName: nil)
        player.attach(host)
        let windows: [(String, MiniPlayerLayoutOption, MiniPlayerShapeOption, CGSize)] = [
            ("mini-window-card", .card, .rounded, CGSize(width: 340, height: 122)),
            ("mini-window-circle", .cover, .capsule, CGSize(width: 224, height: 224)),
            ("mini-window-bar", .bar, .capsule, CGSize(width: 400, height: 52)),
        ]
        for (name, layout, shape, size) in windows {
            var window = MiniWindowSpec.standard
            window.layout = layout
            window.shape = shape
            player.follow(MiniWindowGeometry.sized(window, to: size))
            player.open()
            guard let panel = host.panel else { break }
            await settle(panel, seconds: 0.8)
            note("")
            note("== \(name)-sample-data.png: the real window at \(panel.frame)")
            save(panel, as: folder.appendingPathComponent("\(name)-sample-data.png"))
        }
        player.close()
        host.panel?.close()
    }

    /// The library's Home with the sample song playing, everything as the app starts.
    private func putBack(_ model: AppModel, sample: SampleLibrary, props: SceneProps?, sources: SourcesState = .empty,
                         pro: ProState = .inactive) {
        if let props {
            props.pointedLyric = nil
            props.locale = Locale(identifier: "en")
            model.language.choose(.system)
            model.language.reveals = false
        }
        if model.pluginGuide.shown { model.pluginGuide.close(settings: model.settings) }
        model.router.infoRequest = nil
        // The notice of a long list goes with the list.
        if let list = model.gathering.progress?.request {
            model.gathering.apply(CollectionLoadingProgress(request: list, loaded: 0, total: nil, limit: 0, done: true,
                                                            capped: false))
        }
        model.router.showNowPlaying(false)
        model.search.text = ""
        model.search.clear()
        model.settingsTab = .appearance
        model.router.path = []
        model.router.select(.home)
        model.handle([sample.settings { _ in }, sample.look { _ in }, .sources(sources), .pro(pro)]
                     + sample.events(backdrop: .artwork))
    }

    /// Writes diagnostics.txt and the README, and removes the sample media.
    private func finish(folder: URL, media: URL) throws {
        try log.joined(separator: "\n").appending("\n")
            .write(to: folder.appendingPathComponent("diagnostics.txt"), atomically: true, encoding: .utf8)
        try Self.readme.write(to: folder.appendingPathComponent("README.md"), atomically: true, encoding: .utf8)
        try FileManager.default.removeItem(at: media)
    }

    // MARK: Shots

    private func shoot(_ name: String, window: ShotWindow, size: CGSize, dark: Bool, scrolled: CGFloat = 0,
                       then: (@MainActor (SceneProps) -> Void)? = nil, looksAt: CGPoint? = nil, folder: URL,
                       probe: Bool) async {
        guard !grown else { return }
        window.window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        window.resize(to: size)
        await settle(window.window)
        await scroll(window.window, to: scrolled)
        if let then {
            then(window.props)
            try? await Task.sleep(for: .milliseconds(500))
        }
        let file = "\(name)-sample-data.png"
        note("")
        note("== \(file) (\(Int(size.width))×\(Int(size.height)) pt, \(dark ? "dark" : "light"))")
        // The window keeps the width it was given (the screen may make it shorter). A part of
        // RootView whose least width follows the window's would widen it pass after pass.
        if window.window.frame.width > size.width + 1 {
            grown = true
            note(Self.describe(window.window))
            save(window.window, as: folder.appendingPathComponent(file))
            XCTFail("\(file): the window grew to \(window.window.frame) from \(size); the rest is left out")
            return
        }
        if probe {
            note(Self.describe(window.window))
        }
        // A sheet is a window of its own: a scene that opens one is a picture of it.
        let shown = window.window.attachedSheet ?? window.window
        await drawAgain(shown)
        let picture = save(shown, as: folder.appendingPathComponent(file))
        if let looksAt { noteLayers(at: looksAt, of: shown) }
        // Now Playing and the pages under it take the window's size; wider pages are noted.
        for name in ["now playing", "shell"] {
            if let frame = window.frames.now[name] {
                let wider = frame.width > window.window.frame.width + 0.5
                note(String(format: "%@: x %.0f, %.0f×%.0f%@", name, frame.minX, frame.width, frame.height,
                            wider ? " (wider than the window)" : ""))
            }
        }
        if probe {
            // Library, the views control, the mini player button and the dock are in the window,
            // clear of its title bar and traffic lights, whatever the backdrop, the window's size
            // and the song.
            let problems = probeNowPlaying(window.frames.now, in: window.window, picture: picture)
            XCTAssert(problems.isEmpty, "\(file): \(problems.joined(separator: "; "))")
        }
    }

    /// Scrolls the page: the window's tallest list, when it is asked to be scrolled.
    private func scroll(_ window: NSWindow, to offset: CGFloat) async {
        guard offset > 0, let content = window.contentView else { return }
        func lists(in view: NSView) -> [NSScrollView] {
            view.subviews.flatMap { ($0 as? NSScrollView).map { [$0] } ?? lists(in: $0) }
        }
        func length(_ list: NSScrollView) -> CGFloat {
            (list.documentView?.frame.height ?? 0) - list.contentView.bounds.height
        }
        guard let page = lists(in: content).max(by: { length($0) < length($1) }) else {
            note("nothing to scroll")
            return
        }
        page.contentView.scroll(to: CGPoint(x: 0, y: min(offset, max(length(page), 0))))
        page.reflectScrolledClipView(page.contentView)
        try? await Task.sleep(nanoseconds: 700_000_000)
    }

    /// `scenes`: the states of ScreenshotScenes.swift that this window can show too (macOS 26, where
    /// it is the only one pictured).
    private func shootRealWindow(sample: SampleLibrary, folder: URL, scenes: Bool) async {
        let real = AppModel.shared
        guard let window = real.system.mainWindow ?? NSApp.windows.first(where: {
            $0.isVisible && $0.contentView != nil && $0.title == "Jellyfesh"
        }) else {
            note("")
            note("== the test host's main window: not found among \(NSApp.windows.map { "\($0.title) \($0.frame)" })")
            return
        }
        let width = window.frame.width
        real.system.picture = PictureMode()
        defer { real.system.picture = nil }
        window.orderFrontRegardless()
        await settle(window)
        note("")
        note("== real-window.png: the test host's main window as the core left it (no sample data)")
        note(Self.describe(window))
        save(window, as: folder.appendingPathComponent("real-window.png"))

        // The opening animation over it, in time, then as a click leaves it.
        real.opening.play(icon: real.settings.current.appIcon, still: false)
        try? await Task.sleep(for: .milliseconds(900))
        note("")
        note("== opening-real-window.png: the opening animation over it, about 900 ms after it was asked for")
        save(window, as: folder.appendingPathComponent("opening-real-window.png"))
        real.opening.skip()
        try? await Task.sleep(for: .milliseconds(800))
        XCTAssertNil(real.opening.run, "a click ends it")

        // The sample song playing in the real window, under the player bar, then on its Now
        // Playing, then the window as it was.
        let saved = real.router.panel
        real.handle(sample.events(backdrop: real.settings.current.nowPlayingBackground))
        note("")
        note("== real-window-playing-sample-data.png: the same window with the sample song playing")
        await settle(window)
        note(Self.describe(window))
        save(window, as: folder.appendingPathComponent("real-window-playing-sample-data.png"))
        XCTAssertLessThan(window.frame.width, width + 1, "The player bar widened the app's window: \(window.frame)")
        real.router.showNowPlaying(true, panel: .lyrics)
        await settle(window)
        note("")
        note("== real-window-now-playing-sample-data.png: the same window with the sample song on Now Playing")
        note(Self.describe(window))
        save(window, as: folder.appendingPathComponent("real-window-now-playing-sample-data.png"))
        XCTAssertLessThan(window.frame.width, width + 1, "Now Playing widened the app's window: \(window.frame)")
        real.router.showNowPlaying(false)
        real.router.panel = saved
        if scenes {
            let settings = real.settings.current
            let look = real.look.state
            let (sources, pro) = (real.sources.sources, real.pro.state)
            let frame = window.frame
            let ownButtons = Self.buttonsMiddle(of: window)
            let props = SceneProps()
            for scene in ScreenshotScene.all where scene.inOwnWindow {
                putBack(real, sample: sample, props: nil, sources: sources, pro: pro)
                try? await Task.sleep(for: .milliseconds(200))
                // By the app's appearance, as Settings changes it: the scene's window kept the first
                // appearance it was given itself.
                NSApplication.shared.appearance = NSAppearance(named: scene.dark ? .darkAqua : .aqua)
                window.setContentSize(scene.size)
                scene.setUp(real, sample, props)
                await settle(window)
                // What the app's own core said meanwhile (nothing plays there) is not the scene's.
                scene.setUp(real, sample, props)
                await settle(window, seconds: 0.8)
                await scroll(window, to: scene.scrolled)
                note("")
                note("== \(scene.name)-sample-data.png: the app's own window (its library is empty)")
                note(Self.describe(window))
                let shown = window.attachedSheet ?? window
                await drawAgain(shown)
                save(shown, as: folder.appendingPathComponent("\(scene.name)-sample-data.png"))
                if let place = scene.looksAt { noteLayers(at: place, of: shown) }
                checkButtons(of: window, model: real, system: ownButtons, scene: scene.name)
            }
            putBack(real, sample: sample, props: nil, sources: sources, pro: pro)
            NSApplication.shared.appearance = nil
            window.setFrame(frame, display: true)
            real.handle([.settings(settings), .look(look)])
        }
        real.handle([.nowPlaying(nil), .queue(.empty), .playback(CoreState.offline.playback)])
    }

    /// Lets SwiftUI lay out, load the pictures and finish its transitions. A layout asked for here may
    /// bring changes of its own (a width measured, which chooses another layout), so there are two.
    private func settle(_ window: NSWindow, seconds: Double = 1.9) async {
        let frames = FrameCounter()
        let link = window.displayLink(target: frames, selector: #selector(FrameCounter.frame(_:)))
        link.add(to: .main, forMode: .common)
        defer { link.invalidate() }
        try? await Task.sleep(for: .seconds(seconds))
        for _ in 0..<2 {
            window.contentView?.layoutSubtreeIfNeeded()
            window.displayIfNeeded()
            // As after every event in the app, of which a test has none.
            NSApplication.shared.updateWindows()
            try? await Task.sleep(for: .milliseconds(150))
        }
        if frames.count < 10 || !window.occlusionState.contains(.visible) {
            note("the window server drew \(frames.count) frames, window visible: "
                + "\(window.occlusionState.contains(.visible))")
        }
    }

    /// The virtual displays of GitHub's machines sometimes leave a layer undrawn (a word, a capsule's round
    /// ends) though the app has it there: taken off the window and put back, every layer goes to the window
    /// server again. What changes by that was missing before, and is noted.
    private func drawAgain(_ window: NSWindow) async {
        let before = WindowPicture.capture(window)?.0
        window.contentView?.isHidden = true
        try? await Task.sleep(for: .milliseconds(60))
        window.contentView?.isHidden = false
        try? await Task.sleep(for: .milliseconds(250))
        guard let before, let after = WindowPicture.capture(window)?.0 else { return }
        let missing = WindowPicture.difference(before, after)
        if !missing.isEmpty {
            note("drawn only the second time: \(missing.pixels) pixels within \(missing.box)")
        }
    }

    /// How far from the window's top the middles of its three buttons are.
    private static func buttonsMiddle(of window: NSWindow) -> CGFloat? {
        guard let button = TitleBarButtons(window)?.buttons.first else { return nil }
        return window.frame.height - button.convert(button.bounds, to: nil).midY
    }

    /// The window's buttons stand in the top bar while it shows, and at the system's places otherwise: over Now
    /// Playing they would lie on Library.
    private func checkButtons(of window: NSWindow, model: AppModel, system: CGFloat?, scene: String) {
        guard let system, let middle = Self.buttonsMiddle(of: window) else {
            XCTFail("\(scene): a window without its buttons")
            return
        }
        let inBar = model.router.places == .topBar && !model.router.nowPlayingShown
        let expected = inBar ? ShellLayout.margin + ShellLayout.topBarHeight / 2 : system
        func rooms(in view: NSView) -> [Bool] {
            view.subviews.flatMap { child in
                (child as? WindowButtonsRoom.RoomView).map { [$0.holds] } ?? rooms(in: child)
            }
        }
        XCTAssertEqual(middle, expected, accuracy: 1, "\(scene): the window's buttons, "
            + "\(String(describing: TitleBarButtons(window)?.places)), held: \(window.contentView.map(rooms) ?? [])")
    }

    /// What the app has at a place of the window, beside what the picture shows there.
    private func noteLayers(at place: CGPoint, of window: NSWindow) {
        note("the app's layers at \(place), from the back to the front:")
        for line in WindowLayers.at(place, of: window) { note("  " + line) }
    }

    @discardableResult
    private func save(_ window: NSWindow, as url: URL) -> CGImage? {
        window.contentView?.layoutSubtreeIfNeeded()
        window.displayIfNeeded()
        guard let picture = WindowPicture.capture(window) else {
            note("no picture could be taken of \(url.lastPathComponent)")
            return nil
        }
        let (image, how) = picture
        do {
            try WindowPicture.png(image).write(to: url)
            note("picture \(image.width)×\(image.height) px, drawn by \(how)")
        } catch {
            note("could not write \(url.lastPathComponent): \(error)")
        }
        return image
    }

    // MARK: Diagnostics

    /// The sizes SwiftUI gives RootView and its parts outside any window: the least (proposed
    /// zero, what `.windowResizability(.contentMinSize)` makes the window's least size) and at
    /// 1180 × 760 pt. Liquid Glass (FloatingGlass on macOS 26) is measured with and without.
    private func measureParts(model: AppModel) {
        note("")
        note("== the parts' sizes (least, then at 1180 × 760 pt)")
        func measure<V: View>(_ name: String, _ view: V) {
            let host = NSHostingController(rootView: view.stores(model))
            let least = host.sizeThatFits(in: .zero)
            let fitted = host.sizeThatFits(in: CGSize(width: 1180, height: 760))
            note(String(format: "%@: least %.0f × %.0f, at 1180 × 760 %.0f × %.0f", name, least.width, least.height,
                        fitted.width, fitted.height))
        }
        let solid = Effects(solidGlass: true)
        measure("FloatingGlass", FloatingGlass(cornerRadius: 24) { Text(verbatim: "Glass").padding(12) })
        measure("FloatingGlass, solid", FloatingGlass(cornerRadius: 24) { Text(verbatim: "Glass").padding(12) }
            .environment(\.effects, solid))
        measure("PlayerBar", PlayerBar())
        measure("PlayerBar, solid", PlayerBar().environment(\.effects, solid))
        measure("CapsulePlayer", CapsulePlayer())
        measure("AppShell", AppShell())
        measure("NowPlayingBar", NowPlayingBar())
        measure("NowPlayingDock", NowPlayingDock(compact: false))
        measure("NowPlayingDock, solid", NowPlayingDock(compact: false).environment(\.effects, solid))
        measure("LyricsPanel", LyricsPanel())
        measure("NowPlayingView", NowPlayingView())
        measure("RootView, the library", RootView())
        model.router.showNowPlaying(true, panel: .lyrics)
        measure("RootView, Now Playing", RootView())
        model.router.showNowPlaying(false)
    }

    /// A line of diagnostics.txt, also in the test's output (the CI log).
    private func note(_ line: String) {
        log.append(line)
        print("[screenshots] \(line)")
    }

    /// Where Now Playing's way back, views control, mini player button and dock landed in the
    /// window (points from its top left), as the views reported them (NowPlayingFrames), and whether
    /// each is inside the window, clear of the title bar and the traffic lights, and drawn: the
    /// picture has light and dark pixels in its frame (its text and edges), not one flat colour.
    @discardableResult
    private func probeNowPlaying(_ frames: [String: CGRect], in window: NSWindow, picture: CGImage?) -> [String] {
        let lights = Self.trafficLights(in: window)
        let titleBar = window.frame.height - window.contentLayoutRect.height
        let bounds = CGRect(origin: .zero, size: window.frame.size)
        var problems: [String] = []
        for name in ["Library", "views", "mini player", "dock"] {
            guard let frame = frames[name] else {
                note("\(name): not reported (not on screen)")
                problems.append("\(name) is not on screen")
                continue
            }
            var found: [String] = []
            if !bounds.contains(frame.insetBy(dx: 0.5, dy: 0.5)) { found.append("outside the window") }
            if frame.minY < titleBar { found.append("under the title bar") }
            if lights.intersects(frame) { found.append("under the traffic lights") }
            problems += found.map { "\(name) is \($0)" }
            // Only noted: a flat picture there may also be the window server's (CI has no GPU).
            var drawn = ""
            if let picture, let contrast = WindowPicture.contrast(in: frame.insetBy(dx: 3, dy: 3), of: picture,
                                                                  windowWidth: window.frame.width) {
                drawn = String(format: ", contrast %.2f", contrast)
                if contrast < 0.15 { found.append("looks empty in the picture") }
            }
            note(String(format: "%@: x %.0f, y %.0f from the top, %.0f×%.0f%@%@", name, frame.minX, frame.minY,
                        frame.width, frame.height, drawn, found.isEmpty ? "" : " (\(found.joined(separator: ", ")))"))
        }
        return problems
    }

    /// The traffic lights, in points from the window's top left.
    private static func trafficLights(in window: NSWindow) -> CGRect {
        [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton].compactMap { type -> CGRect? in
            guard let button = window.standardWindowButton(type), let superview = button.superview else { return nil }
            let frame = superview.convert(button.frame, to: nil)
            return CGRect(x: frame.minX, y: window.frame.height - frame.maxY, width: frame.width, height: frame.height)
        }.reduce(CGRect.null) { $0.union($1) }
    }

    static func describe(_ window: NSWindow) -> String {
        var lines: [String] = []
        lines.append("window frame \(window.frame), content view \(window.contentView?.frame ?? .zero)")
        lines.append("content layout rect \(window.contentLayoutRect); title bar \(window.frame.height - window.contentLayoutRect.height) pt")
        lines.append("least content size \(window.contentMinSize), least frame \(window.minSize)")
        lines.append("style mask 0x\(String(window.styleMask.rawValue, radix: 16)), full-size content \(window.styleMask.contains(.fullSizeContentView)), transparent title bar \(window.titlebarAppearsTransparent), title visibility \(window.titleVisibility.rawValue)")
        if let toolbar = window.toolbar {
            lines.append("toolbar \(toolbar.identifier): \(toolbar.items.count) items, visible \(toolbar.isVisible), style \(window.toolbarStyle.rawValue)")
        } else {
            lines.append("no toolbar")
        }
        if let view = window.contentView {
            let insets = view.safeAreaInsets
            lines.append("safe area insets top \(insets.top), left \(insets.left), bottom \(insets.bottom), right \(insets.right)")
        }
        let buttons: [(String, NSWindow.ButtonType)] = [("close", .closeButton), ("minimise", .miniaturizeButton), ("zoom", .zoomButton)]
        for (name, type) in buttons {
            if let button = window.standardWindowButton(type), let superview = button.superview {
                let frame = superview.convert(button.frame, to: nil)
                lines.append(String(format: "%@ button: x %.0f, y %.0f from the top, %.0f×%.0f", name, frame.minX,
                                    window.frame.height - frame.maxY, frame.width, frame.height))
            }
        }
        return lines.joined(separator: "\n")
    }

    static let readme = """
        # macOS screenshots (sample data)

        Made by platforms/macos/Tests/ScreenshotTests.swift in CI. Every picture whose name ends in
        "-sample-data" shows an invented library: the artists, albums, songs, lyrics, covers and
        backdrops were made up for the test, and no core played them. real-window.png is the test
        host's own window as its core left it. diagnostics.txt has the windows' measurements.

        """

    static func outputFolder() -> URL? {
        if let path = ProcessInfo.processInfo.environment["JF_SNAPSHOT_DIR"], !path.isEmpty {
            return URL(fileURLWithPath: path, isDirectory: true)
        }
        var isFolder: ObjCBool = false
        let fallback = "/tmp/jellyfesh-snapshots"
        if FileManager.default.fileExists(atPath: fallback, isDirectory: &isFolder), isFolder.boolValue {
            return URL(fileURLWithPath: fallback, isDirectory: true)
        }
        return nil
    }
}

/// Where Now Playing's controls are, as the window's views last reported them (NowPlayingFrames).
@MainActor
final class ReportedFrames {
    var now: [String: CGRect] = [:]
}

/// Counts the frames a display link gives.
private final class FrameCounter: NSObject {
    private(set) var count = 0

    @objc func frame(_ link: CADisplayLink) {
        count += 1
    }
}

/// The main window's view, with what a scene asks for besides.
private struct SceneRoot: View {
    var props: SceneProps
    var frames: ReportedFrames?

    var body: some View {
        if let frames {
            root.onPreferenceChange(NowPlayingFrames.self) { reported in
                MainActor.assumeIsolated { frames.now = reported }
            }
        } else {
            root
        }
    }

    private var root: some View {
        RootView()
            .environment(\.pointedLyric, props.pointedLyric)
            .environment(\.pointedCover, props.pointedCover)
            .environment(\.locale, props.locale)
    }
}

/// A window styled as the app's main window (`.windowStyle(.hiddenTitleBar)`): titled, closable,
/// resizable, its content under a transparent title bar with the title hidden, holding RootView in
/// a hosting controller that bridges toolbars and titles to the window as a scene's does.
@MainActor
final class ShotWindow {
    let window: NSWindow
    let frames = ReportedFrames()
    let props = SceneProps()

    /// `reports`: where the parts of Now Playing are is asked for (`frames`), which the app itself never does and which
    /// takes its time: not where that is measured.
    init(model: AppModel, size: CGSize, reports: Bool = true) {
        window = NSWindow(
            contentRect: CGRect(origin: CGPoint(x: 40, y: 40), size: size),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        window.title = "Jellyfesh"
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.isReleasedWhenClosed = false
        let frames = self.frames
        let root = SceneRoot(props: props, frames: reports ? frames : nil)
            .stores(model)
        let host = NSHostingController(rootView: root)
        // The window's least size is RootView's, set here rather than followed from the content
        // (sizingOptions .minSize): on macOS 26, built with Xcode 26, following it set off a loop
        // of layout passes that widened this window past 11,000 pt until AppKit stopped the app
        // (an Update Constraints exception). The app's own window is pictured first, as its scene
        // sizes it.
        host.sizingOptions = []
        host.sceneBridgingOptions = .all
        window.contentViewController = host
        window.contentMinSize = CGSize(width: ShellLayout.minimumWidth, height: ShellLayout.minimumHeight)
        resize(to: size)
        window.orderFrontRegardless()
    }

    func resize(to size: CGSize) {
        window.setContentSize(size)
        if let screen = window.screen ?? NSScreen.main {
            // The top left corner below the menu bar, as a new window opens.
            let visible = screen.visibleFrame
            window.setFrameTopLeftPoint(CGPoint(x: visible.minX + 20, y: visible.maxY - 20))
        }
    }

    func close() {
        window.orderOut(nil)
        window.close()
    }
}

/// Pictures of this process's windows.
@MainActor
enum WindowPicture {
    private typealias CreateImage = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?

    /// CGWindowListCreateImage, looked up at run time: deprecated in favour of ScreenCaptureKit,
    /// which asks for Screen Recording permission even for an app's own windows.
    private static let createImage: CreateImage? = {
        guard let symbol = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImage") else {
            return nil
        }
        return unsafeBitCast(symbol, to: CreateImage.self)
    }()

    /// The window as the window server composites it, else as its views draw themselves.
    static func capture(_ window: NSWindow) -> (CGImage, String)? {
        // kCGWindowListOptionIncludingWindow; kCGWindowImageBoundsIgnoreFraming | kCGWindowImageBestResolution.
        if let create = createImage,
           let image = create(.null, 1 << 3, UInt32(window.windowNumber), (1 << 0) | (1 << 3))?.takeRetainedValue(),
           image.width > 1, image.height > 1, !looksBlank(image) {
            return (image, "the window server")
        }
        guard let view = window.contentView?.superview ?? window.contentView,
              let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return nil }
        view.cacheDisplay(in: view.bounds, to: rep)
        guard let image = rep.cgImage else { return nil }
        return (image, "cacheDisplay (no materials' blur)")
    }

    /// How bright a window is at a point from its top left, 0 to 255.
    static func brightness(at point: CGPoint, of window: NSWindow) -> Int? {
        guard let image = capture(window)?.0, let pixels = bytes(of: image) else { return nil }
        let scale = CGFloat(image.width) / window.frame.width
        let (x, y) = (Int(point.x * scale), Int(point.y * scale))
        guard x < image.width, y < image.height else { return nil }
        let index = (y * image.width + x) * 4
        return (Int(pixels[index]) + Int(pixels[index + 1]) + Int(pixels[index + 2])) / 3
    }

    /// Where two pictures of the same size are not the same, by more than a shade.
    struct Difference {
        var pixels = 0
        var box = CGRect.null
        var isEmpty: Bool { pixels < 30 }
    }

    static func difference(_ first: CGImage, _ second: CGImage) -> Difference {
        var difference = Difference()
        guard first.width == second.width, first.height == second.height, let a = bytes(of: first),
              let b = bytes(of: second) else { return difference }
        let width = first.width
        var (left, top, right, bottom) = (width, first.height, -1, -1)
        for index in stride(from: 0, to: a.count, by: 4) {
            let red = abs(Int(a[index]) - Int(b[index]))
            let green = abs(Int(a[index + 1]) - Int(b[index + 1]))
            let blue = abs(Int(a[index + 2]) - Int(b[index + 2]))
            guard max(red, green, blue) > 24 else { continue }
            let pixel = index / 4
            difference.pixels += 1
            left = min(left, pixel % width)
            right = max(right, pixel % width)
            top = min(top, pixel / width)
            bottom = max(bottom, pixel / width)
        }
        if right >= 0 { difference.box = CGRect(x: left, y: top, width: right - left + 1, height: bottom - top + 1) }
        return difference
    }

    /// Red, green, blue and alpha, from the top left.
    private static func bytes(of image: CGImage) -> [UInt8]? {
        var pixels = [UInt8](repeating: 0, count: image.width * image.height * 4)
        let drawn = pixels.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(data: buffer.baseAddress, width: image.width, height: image.height,
                                          bitsPerComponent: 8, bytesPerRow: image.width * 4,
                                          space: CGColorSpaceCreateDeviceRGB(),
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
            return true
        }
        return drawn ? pixels : nil
    }

    /// Every pixel the same: the window server gave an empty picture.
    static func looksBlank(_ image: CGImage) -> Bool {
        let side = 24
        var pixels = [UInt8](repeating: 0, count: side * side * 4)
        return pixels.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(data: buffer.baseAddress, width: side, height: side, bitsPerComponent: 8,
                                          bytesPerRow: side * 4, space: CGColorSpaceCreateDeviceRGB(),
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: side, height: side))
            let bytes = buffer.bindMemory(to: UInt8.self)
            var low = [Int](repeating: 255, count: 4)
            var high = [Int](repeating: 0, count: 4)
            for index in 0..<(side * side) {
                for channel in 0..<4 {
                    let value = Int(bytes[index * 4 + channel])
                    low[channel] = min(low[channel], value)
                    high[channel] = max(high[channel], value)
                }
            }
            return zip(low, high).allSatisfy { $1 - $0 < 3 }
        }
    }

    /// The spread between the dark and the light pixels (the 2nd and 98th percentiles of
    /// luminance, 0 to 1) in a rect of the picture given in window points from its top left: text
    /// and edges make it large, one flat colour (nothing drawn there, or something drawn over it)
    /// small. Nil when the rect is outside the picture.
    static func contrast(in rect: CGRect, of image: CGImage, windowWidth: CGFloat) -> Double? {
        guard windowWidth > 0, !rect.isNull, !rect.isEmpty else { return nil }
        let scale = CGFloat(image.width) / windowWidth
        let pixels = CGRect(x: rect.minX * scale, y: rect.minY * scale, width: rect.width * scale,
                            height: rect.height * scale).integral
            .intersection(CGRect(x: 0, y: 0, width: image.width, height: image.height))
        guard !pixels.isEmpty, let crop = image.cropping(to: pixels) else { return nil }
        let (width, height) = (crop.width, crop.height)
        var bytes = [UInt8](repeating: 0, count: width * height * 4)
        let drawn = bytes.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                                          bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            context.draw(crop, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard drawn else { return nil }
        var luminance = [Double](repeating: 0, count: width * height)
        for index in 0..<(width * height) {
            let (red, green, blue) = (Double(bytes[index * 4]), Double(bytes[index * 4 + 1]), Double(bytes[index * 4 + 2]))
            luminance[index] = (0.2126 * red + 0.7152 * green + 0.0722 * blue) / 255
        }
        luminance.sort()
        let count = luminance.count
        return luminance[min(count - 1, count * 98 / 100)] - luminance[count * 2 / 100]
    }

    static func png(_ image: CGImage) throws -> Data {
        guard let data = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]) else {
            throw CocoaError(.fileWriteUnknown)
        }
        return data
    }
}
