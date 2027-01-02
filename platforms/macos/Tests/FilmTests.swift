// Films of the movements (ADR-0056; docs/ui.md, "Movement"), for CI: a picture at rest shows nothing of them. Each runs
// on a clock some times slower than life in the test's window with the sample library, and its frames go side by side
// into one picture, `strip-…-sample-data.png` beside the screenshots, each with the time it was taken at. Like the
// screenshots they are made only where CI asks for pictures, and on macOS 15: on macOS 26 a window of the test's own
// doesn't keep its size (ScreenshotTests.swift).

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

/// A movement to film.
@MainActor
struct Film {
    var name: String
    var level: AnimationsOption
    var dark = false
    var size = CGSize(width: 1000, height: 700)
    /// What of the window is pictured, from its top left; nil: all of it.
    var crop: CGRect?
    /// From one frame to the next, in milliseconds of the movement's own time.
    var every = 35.0
    var frames = 12
    var columns = 3
    /// Brings the window to where the movement starts.
    var setUp: (FilmStage) async -> Void
    var action: (FilmStage) async -> Void

    /// The same movement in both levels that move.
    static func both(_ name: String, dark: Bool = false, size: CGSize = CGSize(width: 1000, height: 700),
                     crop: CGRect? = nil, every: Double = 35, frames: Int = 12, columns: Int = 3,
                     setUp: @escaping (FilmStage) async -> Void = { _ in },
                     action: @escaping (FilmStage) async -> Void) -> [Film] {
        [AnimationsOption.lively, .calm].map { level in
            Film(name: "\(name)-\(level.rawValue)", level: level, dark: dark, size: size, crop: crop, every: every,
                 frames: frames, columns: columns, setUp: setUp, action: action)
        }
    }
}

/// The window a film is taken in, with a hand on its pointer's button.
@MainActor
final class FilmStage {
    /// How many times slower than life the films run.
    static let slowness = 8.0

    let sample: SampleLibrary
    let model: AppModel
    let window: ShotWindow

    init(sample: SampleLibrary) async {
        self.sample = sample
        model = AppModel(client: sample.client(backdrop: .artwork))
        model.system.picture = PictureMode(still: true)
        model.start()
        await model.library.refresh(force: true)
        window = ShotWindow(model: model, size: CGSize(width: 1000, height: 700))
        window.window.acceptsMouseMovedEvents = true
        window.window.makeKeyAndOrderFront(nil)
    }

    func close() {
        window.close()
        model.shutdown()
    }

    /// What the film's settings have beside how much moves.
    var settings: (inout AppSettings) -> Void = { _ in }

    /// Everything that is under way ends at once, and what comes now is filmed or not.
    func rolls(_ rolls: Bool, level: AnimationsOption) {
        model.system.picture = PictureMode(still: !rolls, slowness: Self.slowness)
        model.handle([sample.settings {
            settings(&$0)
            $0.animations = level
        }])
    }

    /// How many songs were sung: the app's clock never goes back within one.
    private var songs: UInt64 = 0

    /// The song at a moment of these lyrics, where it stands or goes on as slowly as everything here.
    func sings(_ lyrics: TimedLyrics, at ms: Int64, goesOn: Bool) {
        let client = model.client as? FakeCoreClient
        client?.timeGoesOn = true
        if !goesOn { songs += 1 }
        for event in sample.playing(lyrics, atMs: ms) {
            guard case .playback(var playback) = event else {
                // The same lyrics again are no change.
                if !goesOn { model.handle([event]) }
                continue
            }
            playback.anchor.trackGeneration += songs * 1_000_000
            playback.anchor.rate = goesOn ? Float(1 / Self.slowness) : 0
            playback.anchor.anchorMonoNs = model.client.monotonicNowNs()
            model.handle([.playback(playback)])
        }
    }

    private func event(_ type: NSEvent.EventType, at point: CGPoint) -> NSEvent? {
        let window = window.window
        let height = window.contentView?.bounds.height ?? 0
        return NSEvent.mouseEvent(with: type, location: NSPoint(x: point.x, y: height - point.y), modifierFlags: [],
                                  timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                                  context: nil, eventNumber: 0, clickCount: 1, pressure: type == .leftMouseDown ? 1 : 0)
    }

    /// The middle of what VoiceOver hears as `label`, from the window's top left; nil where nothing is called so.
    func place(of label: String) -> CGPoint? {
        let window = window.window
        func find(in element: Any, depth: Int) -> NSRect? {
            guard depth < 40, let element = element as? NSAccessibilityProtocol else { return nil }
            if element.accessibilityLabel() == label { return element.accessibilityFrame() }
            for child in element.accessibilityChildren() ?? [] {
                if let found = find(in: child, depth: depth + 1) { return found }
            }
            return nil
        }
        guard let content = window.contentView, let found = find(in: content, depth: 0), found.width > 0 else { return nil }
        let inWindow = window.convertFromScreen(found)
        return CGPoint(x: inWindow.midX, y: window.frame.height - inWindow.midY)
    }

    /// The pointer comes to the card of the second album of Albums, or leaves it. Only the system's own pointer makes a
    /// view hear of it, which a test hasn't.
    func points(atTheCard: Bool) {
        window.props.pointedCover = atTheCard ? .album(sample.albumSummaries[1]) : nil
    }

    func press(at place: CGPoint) {
        if let event = event(.leftMouseDown, at: place) { window.window.sendEvent(event) }
    }

    func release(at place: CGPoint) {
        if let event = event(.leftMouseUp, at: place) { window.window.sendEvent(event) }
    }

    func click(at place: CGPoint) {
        press(at: place)
        release(at: place)
    }
}

@MainActor
final class FilmTests: XCTestCase {
    private var log: [String] = []

    func testFilms() async throws {
        guard let folder = ScreenshotTests.outputFolder(),
              ProcessInfo.processInfo.operatingSystemVersion.majorVersion < 26 else {
            throw XCTSkip("Only where CI takes pictures, in the test's own window")
        }
        let media = FileManager.default.temporaryDirectory.appendingPathComponent("Films-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: media) }
        let stage = await FilmStage(sample: try SampleLibrary(media: media))
        defer { stage.close() }
        for film in Self.films {
            await take(film, on: stage, folder: folder)
        }
        print(log.joined(separator: "\n"))
    }

    private func take(_ film: Film, on stage: FilmStage, folder: URL) async {
        let window = stage.window.window
        window.appearance = NSAppearance(named: film.dark ? .darkAqua : .aqua)
        stage.window.resize(to: film.size)
        stage.settings = { _ in }
        stage.points(atTheCard: false)
        stage.rolls(false, level: film.level)
        // The window hears of it before it is put back.
        try? await Task.sleep(for: .milliseconds(150))
        (stage.model.client as? FakeCoreClient)?.timeGoesOn = false
        stage.model.handle(stage.sample.events(backdrop: .artwork))
        stage.model.router.showNowPlaying(false)
        stage.model.router.select(.home)
        await film.setUp(stage)
        stage.rolls(false, level: film.level)
        try? await Task.sleep(for: .milliseconds(900))
        stage.rolls(true, level: film.level)
        try? await Task.sleep(for: .milliseconds(250))

        var frames: [(ms: Double, image: CGImage)] = []
        let began = CACurrentMediaTime()
        if let before = WindowPicture.capture(window)?.0 { frames.append((-1, before)) }
        let start = CACurrentMediaTime()
        await film.action(stage)
        for index in 1..<film.frames {
            let due = start + Double(index) * film.every / 1_000 * FilmStage.slowness
            let wait = due - CACurrentMediaTime()
            if wait > 0 { try? await Task.sleep(for: .seconds(wait)) }
            let ms = (CACurrentMediaTime() - start) * 1_000 / FilmStage.slowness
            if let image = WindowPicture.capture(window)?.0 { frames.append((ms, image)) }
        }
        let (cards, router) = (stage.model.router.covers, stage.model.router)
        log.append("film \(film.name): \(frames.count) frames in \(Int((CACurrentMediaTime() - began) * 1_000)) ms; "
            + "a cover flies \(cards.flight != nil), to Now Playing \(router.stage.flight != nil)")
        let sheet = FilmSheet.draw(frames, windowWidth: window.frame.width, crop: film.crop, columns: film.columns)
        guard let sheet, let data = try? WindowPicture.png(sheet) else {
            XCTFail("no picture of \(film.name)")
            return
        }
        try? data.write(to: folder.appendingPathComponent("strip-\(film.name)-sample-data.png"))
        // What was under way goes on to its end before the next.
        stage.settings = { _ in }
        stage.rolls(false, level: film.level)
        try? await Task.sleep(for: .milliseconds(300))
    }

    // MARK: What is filmed

    /// The second album of the grid, and where its page has its cover.
    private static let card = CGPoint(x: 560, y: 250)

    static let films: [Film] = places + pages + stage + small + Film.lyrics

    private static let places: [Film] =
        Film.both("place-down") { $0.model.router.show(.albums) }
        + Film.both("place-up", setUp: { $0.model.router.select(.settings) }) { $0.model.router.show(.songs) }
        + Film.both("section", setUp: { $0.model.router.select(.settings) }) { $0.model.settingsTab = .sources }
        + Film.both("top-bar", setUp: { stage in
            stage.settings = { $0.navigation = .topBar }
        }, action: { $0.model.router.show(.playlists) })

    private static let pages: [Film] =
        Film.both("album-opens", every: 45, setUp: { stage in
            stage.model.router.select(.albums)
            stage.points(atTheCard: true)
        }, action: { $0.click(at: card) })
        + Film.both("album-closes", every: 45, setUp: { stage in
            stage.model.router.select(.albums)
            stage.points(atTheCard: true)
            try? await Task.sleep(for: .milliseconds(900))
            stage.rolls(true, level: .lively)
            try? await Task.sleep(for: .milliseconds(250))
            stage.click(at: card)
            try? await Task.sleep(for: .seconds(6))
        }, action: { $0.model.router.back() })

    private static let stage: [Film] =
        // Not its first time, which takes the window longer to draw than all of the film.
        Film.both("now-playing-opens", every: 40, setUp: { stage in
            stage.model.router.showNowPlaying(true, panel: .lyrics)
            try? await Task.sleep(for: .milliseconds(900))
            stage.model.router.showNowPlaying(false)
        }, action: { $0.model.router.showNowPlaying(true, panel: .lyrics) })
        // Opened with its movement, or the artwork would have nowhere to go back to.
        + Film.both("now-playing-closes", every: 40, setUp: { stage in
            stage.rolls(true, level: .lively)
            try? await Task.sleep(for: .milliseconds(250))
            stage.model.router.showNowPlaying(true, panel: .lyrics)
            try? await Task.sleep(for: .seconds(6))
        }, action: { $0.model.router.showNowPlaying(false) })
        + Film.both("next-song", every: 40, setUp: { $0.model.router.showNowPlaying(true, panel: .lyrics) }) { stage in
            stage.model.playback.next()
            stage.model.handle(stage.sample.nextSong())
        }
        + Film.both("pane", setUp: { $0.model.router.showNowPlaying(true, panel: .lyrics) }) {
            $0.model.router.panel = .info
        }
        + Film.both("player-next-song", crop: CGRect(x: 240, y: 580, width: 500, height: 120)) { stage in
            stage.model.playback.next()
            stage.model.handle(stage.sample.nextSong())
        }
        + Film.both("player-comes", every: 40, setUp: { $0.model.handle([.nowPlaying(nil)]) }) {
            $0.model.handle($0.sample.events(backdrop: .artwork))
        }

    private static let small: [Film] =
        Film.both("heart", crop: CGRect(x: 260, y: 590, width: 400, height: 100), every: 30, setUp: { stage in
            (stage.model.client as? FakeCoreClient)?.favoriteSet = []
            stage.model.handle([.libraryChanged(revision: stage.model.library.revision + 1)])
        }, action: { stage in
            let heart = stage.place(of: "Add Morning Harbour to Favourites")
            print("film: the heart is at \(String(describing: heart))")
            stage.click(at: heart ?? CGPoint(x: 537, y: 631))
        })
        + Film.both("cover-pointed-at", crop: CGRect(x: 430, y: 120, width: 300, height: 330), every: 30, setUp: {
            $0.model.router.select(.albums)
        }, action: { $0.points(atTheCard: true) })
        + Film.both("notice", crop: CGRect(x: 200, y: 0, width: 800, height: 200)) {
            $0.model.toasts.show("The player has stopped.")
        }
        // Light to dark, as Settings › Appearance changes it.
        + [Film(name: "appearance-lively", level: .lively, every: 70, setUp: { stage in
            stage.model.toasts.dismiss()
            stage.window.window.appearance = nil
            stage.settings = { $0.appearance = .light }
            stage.model.router.select(.settings)
            stage.model.settingsTab = .appearance
        }, action: { stage in
            stage.settings = { $0.appearance = .dark }
            stage.rolls(true, level: .lively)
        })]
}

/// Frames side by side, each with its time.
enum FilmSheet {
    private static let gap: CGFloat = 6
    private static let words: CGFloat = 20

    static func draw(_ frames: [(ms: Double, image: CGImage)], windowWidth: CGFloat, crop: CGRect?,
                     columns: Int) -> CGImage? {
        guard let first = frames.first?.image else { return nil }
        let scale = CGFloat(first.width) / windowWidth
        let part = crop.map { CGRect(x: $0.minX * scale, y: $0.minY * scale, width: $0.width * scale, height: $0.height * scale) }
            ?? CGRect(x: 0, y: 0, width: first.width, height: first.height)
        let width = 1_200 / CGFloat(columns) - gap
        let height = (width * part.height / part.width).rounded()
        let rows = (frames.count + columns - 1) / columns
        let size = CGSize(width: 1_200, height: CGFloat(rows) * (height + words + gap))
        guard let context = CGContext(data: nil, width: Int(size.width), height: Int(size.height), bitsPerComponent: 8,
                                      bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        context.interpolationQuality = .high
        context.setFillColor(CGColor(gray: 0.5, alpha: 1))
        context.fill(CGRect(origin: .zero, size: size))
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
        for (index, frame) in frames.enumerated() {
            let x = CGFloat(index % columns) * (width + gap)
            let top = size.height - CGFloat(index / columns) * (height + words + gap)
            let label = frame.ms < 0 ? "before" : "\(Int(frame.ms.rounded())) ms"
            NSAttributedString(string: label, attributes: [.font: NSFont.systemFont(ofSize: 14, weight: .semibold),
                                                           .foregroundColor: NSColor.white])
                .draw(at: NSPoint(x: x + 4, y: top - words + 2))
            if let cropped = frame.image.cropping(to: part) {
                context.draw(cropped, in: CGRect(x: x, y: top - words - height, width: width, height: height))
            }
        }
        NSGraphicsContext.restoreGraphicsState()
        return context.makeImage()
    }
}
