// What a long list costs while it scrolls (the owner: "Scrolling long lists"): Songs with thousands of rows read, a long
// playlist, and a source's liked songs, each moved a little every frame as after a flick. The numbers go to the log, as
// the switches' (SwitchTimeTests.swift): how long the main thread works for a frame, and how many frames it is too late
// for at 60 a second. Only where CI asks for pictures, in the test's own window.

import AppKit
import XCTest
@testable import Jellyfesh

/// Moves a list, and watches the main thread meanwhile.
@MainActor
final class ScrollMeter: NSObject {
    private let list: NSScrollView
    private let step: CGFloat
    private var left: Int
    private var stretches: [Double] = []
    private var began = 0.0
    private var done: CheckedContinuation<Void, Never>?

    /// What the main thread did from frame to frame, in milliseconds.
    struct Result {
        var frames: [Double]
        var processor: Double
        private var sorted: [Double] { frames.sorted() }
        private func at(_ part: Double) -> Double { sorted.isEmpty ? 0 : sorted[Int(Double(sorted.count - 1) * part)] }
        var line: String {
            String(format: "middle %.1f ms, 95 %% %.1f ms, longest %.1f ms; %d of %d over 16.7 ms; %.0f ms of work in all",
                   at(0.5), at(0.95), at(1), frames.filter { $0 > 16.7 }.count, frames.count, processor)
        }
    }

    private init(list: NSScrollView, step: CGFloat, frames: Int) {
        self.list = list
        self.step = step
        left = frames
    }

    /// The window's longest list, moved by `step` points a frame.
    static func scroll(_ window: NSWindow, step: CGFloat = 60, frames: Int = 240) async -> Result? {
        guard let content = window.contentView, let list = longest(in: content) else { return nil }
        let meter = ScrollMeter(list: list, step: step, frames: frames)
        return await meter.run(window)
    }

    static func longest(in view: NSView) -> NSScrollView? {
        func lists(_ view: NSView) -> [NSScrollView] {
            (view as? NSScrollView).map { [$0] } ?? view.subviews.flatMap(lists)
        }
        func length(_ list: NSScrollView) -> CGFloat { list.documentView?.frame.height ?? 0 }
        return lists(view).max { length($0) < length($1) }
    }

    private func run(_ window: NSWindow) async -> Result {
        // From when the run loop wakes to when it sleeps again, Core Animation's commit among it.
        let activities = CFRunLoopActivity.beforeWaiting.rawValue | CFRunLoopActivity.afterWaiting.rawValue
        let observer = CFRunLoopObserverCreateWithHandler(nil, activities, true, CFIndex.max) { [weak self] _, activity in
            MainActor.assumeIsolated {
                guard let self else { return }
                let now = CACurrentMediaTime()
                if activity == .afterWaiting {
                    self.began = now
                } else if self.began > 0 {
                    self.stretches.append((now - self.began) * 1_000)
                }
            }
        }
        let link = window.displayLink(target: self, selector: #selector(frame(_:)))
        let work = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
        CFRunLoopAddObserver(CFRunLoopGetMain(), observer, .commonModes)
        link.add(to: .main, forMode: .common)
        await withCheckedContinuation { done = $0 }
        link.invalidate()
        CFRunLoopRemoveObserver(CFRunLoopGetMain(), observer, .commonModes)
        // What did next to nothing was no frame.
        return Result(frames: stretches.filter { $0 > 0.2 },
                      processor: Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - work) / 1_000_000)
    }

    @objc private func frame(_ link: CADisplayLink) {
        guard left > 0 else {
            done?.resume()
            done = nil
            return
        }
        left -= 1
        let clip = list.contentView
        let end = (list.documentView?.frame.height ?? 0) - clip.bounds.height
        clip.scroll(to: CGPoint(x: 0, y: min(clip.bounds.minY + step, max(end, 0))))
        list.reflectScrolledClipView(clip)
    }
}

@MainActor
final class ScrollCostTests: XCTestCase {
    func testWhatALongListCostsWhileItScrolls() async throws {
        guard ScreenshotTests.outputFolder() != nil,
              ProcessInfo.processInfo.operatingSystemVersion.majorVersion < 26 else {
            throw XCTSkip("Only where CI takes pictures, in the test's own window")
        }
        let media = FileManager.default.temporaryDirectory.appendingPathComponent("ScrollCost-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: media) }
        let sample = try SampleLibrary(media: media)
        let client = LargeLibrary.client(sample)
        client.playlistsResult[0].entryCount = 3_000
        client.playlistEntriesResult[1] = client.songsResult.prefix(3_000).enumerated().map { index, song in
            PlaylistRow(entryID: Int64(index + 1), position: UInt32(index),
                        row: SongRow(track: song.reference, title: song.title, artist: song.artist, album: song.album,
                                     durationMs: song.durationMs, artworkHash: song.artworkHash, favorite: false, missing: false))
        }
        let model = AppModel(client: client)
        model.system.picture = PictureMode(still: false)
        model.start()
        await model.library.refresh(force: true)
        let stage = ShotWindow(model: model, size: CGSize(width: 1180, height: 760), reports: false)
        defer {
            stage.close()
            model.shutdown()
        }
        try await Task.sleep(for: .seconds(2))

        print(MachineSpeed.line)
        model.router.show(.songs)
        try await measure("songs, from the top", stage)
        let songs = model.pages.songs.list
        for _ in 0..<20 where songs.items.count < 4_000 { await songs.loadMore() }
        try await measure("songs, \(songs.items.count) read", stage)
        try await click("songs, \(songs.items.count) read", stage)
        // A song that is played on the way changes the library.
        model.handle([.libraryChanged(revision: model.library.revision + 1)])
        try await measure("songs, one played on the way", stage, settles: 0)

        model.router.open(.playlist(1))
        try await measure("a playlist of 3000", stage)
        model.router.back()

        model.handle([.sources(PluginGuideSample.sources), .sourceLibrary(Self.likes(2_000, sample))])
        model.router.show(.favorites)
        try await measure("2000 liked songs of a source", stage)
    }

    private func measure(_ name: String, _ stage: ShotWindow, settles: Double = 2) async throws {
        try await Task.sleep(for: .seconds(settles))
        let result = await ScrollMeter.scroll(stage.window)
        print("scroll cost: \(name): \(result?.line ?? "no list"); \(Int(Memory.megabytes)) MB")
        XCTAssertNotNil(result, name)
        try await Task.sleep(for: .milliseconds(500))
    }

    /// A click on a song in sight: how soon the list shows it as selected, the middle of five.
    private func click(_ name: String, _ stage: ShotWindow) async throws {
        let list = try XCTUnwrap(stage.window.contentView.flatMap(ScrollMeter.longest), name)
        let table = try XCTUnwrap(list.documentView as? NSTableView, name)
        let first = table.rows(in: table.visibleRect).location + 2
        var times: [SwitchTimer.Time] = []
        for row in first..<first + 5 {
            times.append(await SwitchTimer.time { table.selectRowIndexes([row], byExtendingSelection: false) })
            XCTAssertEqual(table.selectedRowIndexes, [row], name)
        }
        let middle = times.sorted { $0.shown < $1.shown }[2]
        print(String(format: "a click: %@: shown %.1f ms, work %.1f ms", name, middle.shown, middle.work))
    }

    /// Songs that a source likes, all of them read.
    private static func likes(_ count: Int, _ sample: SampleLibrary) -> SourceLibraryState {
        let plugin = "org.jellyfesh.jellyfin"
        let entries = (0..<count).map { index -> SourceListEntry in
            let song = sample.songs[index % sample.songs.count]
            let track = TrackReference.source(SourceSong(plugin: plugin, id: "s\(index)", title: song.title, artist: song.artist))
            return SourceListEntry(item: SourceResult(source: plugin, kind: .track, itemID: "s\(index)",
                                                      title: "\(song.title) \(index)", subtitle: song.artist, album: song.album,
                                                      durationMs: song.durationMs, artwork: nil, playable: true,
                                                      unplayableReason: nil, track: track, alsoIn: [],
                                                      artworkHash: song.artworkHash),
                                   owned: true, songsListed: true)
        }
        let list = SourceList(part: .likedSongs, entries: entries, total: UInt32(count), next: nil, refreshedAtMs: nil,
                              loading: false, error: nil)
        return SourceLibraryState(version: 1, sources: [SourceLibraryInfo(plugin: plugin, name: "Jellyfin", attribution: nil,
                                                                          lists: [list])])
    }
}
