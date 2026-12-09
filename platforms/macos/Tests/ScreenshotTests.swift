// Screenshots for CI (docs/testing.md, "Screenshots"). The main window's RootView is drawn with
// sample data in a window styled as the app's own (a hidden title bar over the field, the traffic
// lights where the system puts them), at the sizes and in the appearances that Now Playing and the
// corners are checked at, and each picture is written as a PNG whose name ends in "-sample-data":
// the library (two artists, six albums), the covers, the lyrics and the backdrops are invented
// here, never read from a person's library. The real main window of the test host is captured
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

        // The test host's own window first, as the app's Window scene made it: anything that goes
        // wrong with the test's window below can then be told apart from the app's.
        await shootRealWindow(sample: sample, folder: folder)

        // On macOS 26 (CI, Xcode 26.6) the test's own window, an NSHostingController's in a plain
        // NSWindow, widens pass after pass (NSHostingView sizing the window to its content) until
        // AppKit ends the test host with an Update Constraints exception, while the app's own
        // window, which its Window scene makes, keeps its size. Until that is understood, macOS 26
        // pictures the app's own window only.
        if ProcessInfo.processInfo.operatingSystemVersion.majorVersion >= 26 {
            note("")
            note("macOS 26: the test's own window is left out; the pictures are the app's own window")
            try finish(folder: folder, media: media)
            return
        }

        let client = sample.client(backdrop: .artwork)
        let model = AppModel(client: client)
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
            model.router.showNowPlaying(true, panel: panel, reduceMotion: true)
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
        model.router.showNowPlaying(false, reduceMotion: true)

        // The pages under the floating player: covers, rows, the playing row, cards and the bar.
        let pages: [(String, CGSize, Bool, SidebarItem, Route?)] = [
            ("home-light", CGSize(width: 1180, height: 760), false, .home, nil),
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

        try finish(folder: folder, media: media)
    }

    /// Writes diagnostics.txt and the README, and removes the sample media.
    private func finish(folder: URL, media: URL) throws {
        try log.joined(separator: "\n").appending("\n")
            .write(to: folder.appendingPathComponent("diagnostics.txt"), atomically: true, encoding: .utf8)
        try Self.readme.write(to: folder.appendingPathComponent("README.md"), atomically: true, encoding: .utf8)
        try FileManager.default.removeItem(at: media)
    }

    // MARK: Shots

    private func shoot(_ name: String, window: ShotWindow, size: CGSize, dark: Bool, folder: URL, probe: Bool) async {
        guard !grown else { return }
        window.window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        window.resize(to: size)
        await settle()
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
        let picture = save(window.window, as: folder.appendingPathComponent(file))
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

    private func shootRealWindow(sample: SampleLibrary, folder: URL) async {
        let real = AppModel.shared
        guard let window = real.system.mainWindow ?? NSApp.windows.first(where: {
            $0.isVisible && $0.contentView != nil && $0.title == "Jellyfesh"
        }) else {
            note("")
            note("== the test host's main window: not found among \(NSApp.windows.map { "\($0.title) \($0.frame)" })")
            return
        }
        let width = window.frame.width
        window.orderFrontRegardless()
        await settle()
        note("")
        note("== real-window.png: the test host's main window as the core left it (no sample data)")
        note(Self.describe(window))
        save(window, as: folder.appendingPathComponent("real-window.png"))

        // The sample song playing in the real window, under the player bar, then on its Now
        // Playing, then the window as it was.
        let saved = real.router.panel
        real.handle(sample.events(backdrop: real.settings.current.nowPlayingBackground))
        note("")
        note("== real-window-playing-sample-data.png: the same window with the sample song playing")
        await settle()
        note(Self.describe(window))
        save(window, as: folder.appendingPathComponent("real-window-playing-sample-data.png"))
        XCTAssertLessThan(window.frame.width, width + 1, "The player bar widened the app's window: \(window.frame)")
        real.router.showNowPlaying(true, panel: .lyrics, reduceMotion: true)
        await settle()
        note("")
        note("== real-window-now-playing-sample-data.png: the same window with the sample song on Now Playing")
        note(Self.describe(window))
        save(window, as: folder.appendingPathComponent("real-window-now-playing-sample-data.png"))
        XCTAssertLessThan(window.frame.width, width + 1, "Now Playing widened the app's window: \(window.frame)")
        real.router.showNowPlaying(false, reduceMotion: true)
        real.router.panel = saved
        real.handle([.nowPlaying(nil), .queue(.empty), .playback(CoreState.offline.playback)])
    }

    /// Lets SwiftUI lay out, load the pictures and finish its transitions.
    private func settle() async {
        try? await Task.sleep(nanoseconds: 2_200_000_000)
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
        model.router.showNowPlaying(true, panel: .lyrics, reduceMotion: true)
        measure("RootView, Now Playing", RootView())
        model.router.showNowPlaying(false, reduceMotion: true)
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
private final class ReportedFrames {
    var now: [String: CGRect] = [:]
}

/// A window styled as the app's main window (`.windowStyle(.hiddenTitleBar)`): titled, closable,
/// resizable, its content under a transparent title bar with the title hidden, holding RootView in
/// a hosting controller that bridges toolbars and titles to the window as a scene's does.
@MainActor
private final class ShotWindow {
    let window: NSWindow
    let frames = ReportedFrames()

    init(model: AppModel, size: CGSize) {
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
        let root = RootView()
            .stores(model)
            .onPreferenceChange(NowPlayingFrames.self) { reported in
                MainActor.assumeIsolated { frames.now = reported }
            }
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

/// The invented library the screenshots show: names, covers (gradients drawn here), lyrics and a
/// backdrop and Blurred Cover made from the cover's colours in place of the core's bake.
@MainActor
private final class SampleLibrary {
    struct Album {
        var id: Int64
        var title: String
        var artist: String
        var year: Int32
        var from: (CGFloat, CGFloat, CGFloat)
        var to: (CGFloat, CGFloat, CGFloat)
        var tracks: [String]
    }

    static let albums: [Album] = [
        Album(id: 1, title: "Slow Tide", artist: "Glass Harbour", year: 2025, from: (38, 132, 160), to: (22, 40, 92),
              tracks: ["Morning Harbour", "Rope and Mast", "Lanterns", "Still Water"]),
        Album(id: 2, title: "Paper Lanterns", artist: "Tidal Choir", year: 2024, from: (236, 132, 104),
              to: (104, 60, 152), tracks: ["Night Ferry", "海の灯", "Salt Road"]),
        Album(id: 3, title: "Harbour Lights", artist: "Glass Harbour", year: 2023, from: (120, 190, 140),
              to: (24, 70, 80), tracks: ["Every Rope and Mast", "Low Water"]),
        Album(id: 4, title: "Weathervane", artist: "Tidal Choir", year: 2022, from: (230, 200, 120),
              to: (150, 70, 60), tracks: ["North Quay", "Gull Circles"]),
        Album(id: 5, title: "Blue Hours", artist: "Glass Harbour", year: 2021, from: (110, 140, 230),
              to: (40, 30, 110), tracks: ["Sounding", "Abyssal Plain"]),
        Album(id: 6, title: "Cedar and Salt", artist: "Tidal Choir", year: 2020, from: (200, 120, 170),
              to: (60, 40, 90), tracks: ["Paper Boats", "Lighthouse Keeper"]),
    ]

    static let lyrics = [
        "Morning folds the harbour into light",
        "Every rope and mast remembers night",
        "Slow tide, carry me",
        "Lanterns drift where the water ends",
        "Gulls write circles over the pier",
        "Hold the evening a little longer",
        "Slow tide, carry me home",
        "The ferry hums its one low note",
    ]

    let albumSummaries: [AlbumSummary]
    let songs: [Song]
    private let covers: [Int64: String]
    private let backdrops: (light: String, dark: String, blurredLight: String, blurredDark: String)

    init(media: URL) throws {
        try FileManager.default.createDirectory(at: media, withIntermediateDirectories: true)
        var covers: [Int64: String] = [:]
        var summaries: [AlbumSummary] = []
        var songs: [Song] = []
        var nextSong: Int64 = 1
        for album in Self.albums {
            let cover = media.appendingPathComponent("cover-\(album.id).png")
            try WindowPicture.png(Self.gradient(size: 600, from: album.from, to: album.to, disc: true)).write(to: cover)
            covers[album.id] = cover.path
            summaries.append(AlbumSummary(id: album.id, title: album.title, albumArtist: album.artist, year: album.year,
                                          trackCount: UInt32(album.tracks.count), artworkHash: "cover-\(album.id)"))
            for (index, title) in album.tracks.enumerated() {
                songs.append(Song(id: nextSong, path: "/Music/\(album.artist)/\(album.title)/\(index + 1) \(title).flac",
                                  title: title, artist: album.artist, album: album.title, albumArtist: album.artist,
                                  albumID: album.id, trackNumber: UInt32(index + 1), year: album.year,
                                  durationMs: UInt64(180_000 + 17_000 * index), sampleRate: 44_100, channels: 2,
                                  bitDepth: 16, codec: "FLAC", artworkHash: "cover-\(album.id)"))
                nextSong += 1
            }
        }
        // In place of the core's bake (docs/design-tokens.md): the first cover's colours, toned into
        // the light and dark bands, without detail.
        let first = Self.albums[0]
        func toned(_ c: (CGFloat, CGFloat, CGFloat), toward t: CGFloat, amount: CGFloat) -> (CGFloat, CGFloat, CGFloat) {
            (c.0 + (t - c.0) * amount, c.1 + (t - c.1) * amount, c.2 + (t - c.2) * amount)
        }
        let paths = ["backdrop-light", "backdrop-dark", "blurred-light", "blurred-dark"].map {
            media.appendingPathComponent("\($0).png")
        }
        try WindowPicture.png(Self.gradient(size: 256, from: toned(first.from, toward: 240, amount: 0.78),
                                            to: toned(first.to, toward: 232, amount: 0.72), disc: false)).write(to: paths[0])
        try WindowPicture.png(Self.gradient(size: 256, from: toned(first.from, toward: 14, amount: 0.62),
                                            to: toned(first.to, toward: 10, amount: 0.5), disc: false)).write(to: paths[1])
        try WindowPicture.png(Self.gradient(size: 96, from: toned(first.from, toward: 245, amount: 0.55),
                                            to: toned(first.to, toward: 235, amount: 0.5), disc: true)).write(to: paths[2])
        try WindowPicture.png(Self.gradient(size: 96, from: toned(first.from, toward: 12, amount: 0.45),
                                            to: toned(first.to, toward: 8, amount: 0.35), disc: true)).write(to: paths[3])
        backdrops = (paths[0].path, paths[1].path, paths[2].path, paths[3].path)
        self.covers = covers
        albumSummaries = summaries
        self.songs = songs
    }

    /// The song on Now Playing: the first album's first song, a minute in, playing.
    private var current: Song { songs[0] }
    private let uid: UInt64 = 7

    func client(backdrop: BackdropOption) -> FakeCoreClient {
        let client = FakeCoreClient()
        client.state = state(backdrop: backdrop)
        client.albumsResult = albumSummaries
        client.artistsResult = [
            ArtistSummary(id: 1, name: "Glass Harbour", trackCount: UInt32(songs.filter { $0.artist == "Glass Harbour" }.count)),
            ArtistSummary(id: 2, name: "Tidal Choir", trackCount: UInt32(songs.filter { $0.artist == "Tidal Choir" }.count)),
        ]
        client.songsResult = songs
        client.songsByID = Dictionary(uniqueKeysWithValues: songs.map { ($0.id, $0) })
        client.favoriteSet = [songs[0].reference, songs[5].reference]
        client.rootsResult = ["/Music"]
        client.statsResult = LibraryStatistics(roots: 1, tracks: UInt64(songs.count), albums: UInt64(albumSummaries.count),
                                               artists: 2, artwork: UInt64(albumSummaries.count),
                                               totalDurationMs: songs.reduce(0) { $0 + ($1.durationMs ?? 0) },
                                               totalBytes: 412_000_000)
        client.playlistsResult = [
            PlaylistInfo(id: 1, name: "Evening Walk", entryCount: 3, durationMs: 624_000, updatedAtMs: 1_764_000_000_000,
                         artworkHash: "cover-2"),
            PlaylistInfo(id: 2, name: "Harbour Mornings", entryCount: 2, durationMs: 401_000,
                         updatedAtMs: 1_763_000_000_000, artworkHash: "cover-1"),
        ]
        client.thumbnailPaths = Dictionary(uniqueKeysWithValues: covers.map { ("cover-\($0.key)", $0.value) })
        let rows = songs.prefix(6).map { song in
            SongRow(track: song.reference, title: song.title, artist: song.artist, album: song.album,
                    durationMs: song.durationMs, artworkHash: song.artworkHash,
                    favorite: client.favoriteSet.contains(song.reference), missing: false)
        }
        client.recentlyPlayedResult = Array(rows)
        client.mostPlayedResult = Array(rows.reversed())
        client.favoritesResult = rows.filter(\.favorite)
        client.queueWindowResult = upNext
        return client
    }

    /// The Now Playing Backdrop setting, as the core would report it.
    func use(backdrop: BackdropOption, in model: AppModel) {
        model.handle([.settings(settings(backdrop: backdrop))])
    }

    /// The sample song's slices, for a model that already runs (the test host's own).
    func events(backdrop: BackdropOption) -> [CoreEvent] {
        let state = state(backdrop: backdrop)
        var events: [CoreEvent] = [.queue(state.queue), .playback(state.playback), .nowPlaying(state.nowPlaying)]
        if let lyrics = state.lyrics { events.append(.lyrics(lyrics)) }
        if let theme = state.theme { events.append(.theme(theme)) }
        return events
    }

    /// The song playing with a title and names long enough for two lines each (invented).
    var longNamesNowPlaying: NowPlayingInfo? {
        var info = state(backdrop: .artwork).nowPlaying
        info?.title = "Every Rope and Mast Remembers the Night the Harbour Lights Went Out"
        info?.artist = "Glass Harbour with the Tidal Choir and the Weathervane Strings"
        info?.album = "Slow Tide (Extended Harbour Edition, Remastered)"
        return info
    }

    private var upNext: [QueueEntry] {
        songs.dropFirst().prefix(8).enumerated().map { QueueEntry(uid: uid + 1 + UInt64($0.offset), track: $0.element.reference) }
    }

    private func settings(backdrop: BackdropOption) -> AppSettings {
        var settings = AppSettings.defaults
        settings.nowPlayingBackground = backdrop
        return settings
    }

    private func state(backdrop: BackdropOption) -> CoreState {
        let song = current
        var state = CoreState.offline
        let entry = QueueEntry(uid: uid, track: song.reference)
        state.queue = QueueState(version: 1, length: UInt32(1 + upNext.count), position: 0, current: entry, shuffle: false,
                                 repeatMode: .all, upNext: upNext)
        state.nowPlaying = NowPlayingInfo(
            uid: uid, track: song.reference, path: song.path, title: song.title, artist: song.artist, album: song.album,
            durationMs: song.durationMs, artwork: covers[song.albumID ?? 1].map { ArtworkLocation.file(path: $0) },
            format: StreamFormat(codec: "FLAC", sampleRate: 44_100, channels: 2,
                                 durationUs: Int64(song.durationMs ?? 0) * 1_000, gapless: true, bitsPerSample: 16),
            quality: AudioQuality(codec: "FLAC", sampleRateHz: 44_100, bitDepth: 16, channels: 2, lossless: true,
                                  label: .lossless),
            qualityNote: .filesPlayAsTheyAre
        )
        state.playback = PlaybackState(
            version: 1, status: .playing,
            anchor: Anchor(trackGeneration: 1, positionUs: 9_400_000, anchorMonoNs: 10_000_000_000, rate: 1,
                           durationUs: Int64(song.durationMs ?? 0) * 1_000),
            volume: 0.7, eq: EqualizerConfig(enabled: false, preampDb: 0, bands: []), replayGain: .off, preampDb: 0
        )
        let starts: [UInt32] = Self.lyrics.indices.map { UInt32($0) * 3_200 + 400 }
        let lines = Self.lyrics.enumerated().map { index, text in
            LyricsLine(id: UInt32(index), startMs: starts[index],
                       endMs: index + 1 < starts.count ? starts[index + 1] : nil,
                       text: text, words: [], background: [], direction: .leftToRight)
        }
        let timeline = LyricsTimeline(
            lineStarts: starts,
            lineEnds: Array(starts.dropFirst()) + [UInt32.max],
            segmentStarts: starts,
            segmentLines: starts.indices.map { UInt32($0) },
            wordOffsets: Array(repeating: 0, count: starts.count + 1),
            wordStarts: [],
            wordEnds: []
        )
        state.lyrics = LyricsState(uid: uid,
                                   document: LyricsDocument(language: "en", timing: .line, lines: lines, tracks: [],
                                                            format: "lrc"),
                                   timeline: timeline, origin: .sidecar(path: "/Music/sample.lrc"))
        state.theme = ThemeState(
            uid: uid, hue: FallbackTheme.hue, fromArtwork: false,
            light: ThemePalette(hue: FallbackTheme.hue, colors: FallbackTheme.light),
            dark: ThemePalette(hue: FallbackTheme.hue, colors: FallbackTheme.dark),
            backdropLight: backdrops.light, backdropDark: backdrops.dark,
            blurredCoverLight: backdrops.blurredLight, blurredCoverDark: backdrops.blurredDark
        )
        state.settings = settings(backdrop: backdrop)
        state.libraryRevision = 1
        return state
    }

    /// A square diagonal gradient between two colours (0–255), with a soft light disc when `disc`.
    static func gradient(size: Int, from: (CGFloat, CGFloat, CGFloat), to: (CGFloat, CGFloat, CGFloat),
                         disc: Bool) throws -> CGImage {
        let space = CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB()
        guard let context = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                                      space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw CocoaError(.fileWriteUnknown)
        }
        func color(_ c: (CGFloat, CGFloat, CGFloat), alpha: CGFloat = 1) -> CGColor {
            CGColor(colorSpace: space, components: [c.0 / 255, c.1 / 255, c.2 / 255, alpha]) ?? CGColor(gray: 0.5, alpha: 1)
        }
        let side = CGFloat(size)
        if let gradient = CGGradient(colorsSpace: space, colors: [color(from), color(to)] as CFArray, locations: [0, 1]) {
            context.drawLinearGradient(gradient, start: CGPoint(x: 0, y: side), end: CGPoint(x: side, y: 0), options: [])
        }
        if disc, let glow = CGGradient(colorsSpace: space,
                                       colors: [color((255, 255, 255), alpha: 0.35), color((255, 255, 255), alpha: 0)] as CFArray,
                                       locations: [0, 1]) {
            let center = CGPoint(x: side * 0.62, y: side * 0.62)
            context.drawRadialGradient(glow, startCenter: center, startRadius: 0, endCenter: center,
                                       endRadius: side * 0.3, options: [])
        }
        guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
        return image
    }
}
