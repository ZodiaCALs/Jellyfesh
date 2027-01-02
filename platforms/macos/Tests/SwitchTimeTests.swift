// How soon a place, a page and Now Playing show, and what a switch costs (ADR-0045, ADR-0056: no switch may show its
// page later for the sake of a movement). On the test's window, over an invented library of some thousands of songs,
// with the movements running. The numbers go to the log, as the machines of CI are too uneven to hold anyone to them:
// compare them with those of another version on the same kind of machine. Like the pictures, only where CI asks.

import AppKit
import XCTest
@testable import Jellyfesh

/// The sample's songs and albums, again and again, as a large library has them: ten songs on each of the albums.
@MainActor
enum LargeLibrary {
    static func client(_ sample: SampleLibrary, albums: Int = 600, songs: Int = 6_000) -> FakeCoreClient {
        let client = sample.client(backdrop: .artwork)
        let some = sample.albumSummaries
        client.albumsResult = (0..<albums).map { index in
            var album = some[index % some.count]
            if index >= some.count {
                album.id = Int64(1_000 + index)
                album.title += " \(index)"
            }
            return album
        }
        let few = sample.songs
        client.songsResult = (0..<songs).map { index in
            var song = few[index % few.count]
            if index >= few.count {
                song.id = Int64(100_000 + index)
                song.title += " \(index)"
                song.albumID = Int64(1_000 + some.count + index / 10)
            }
            return song
        }
        client.songsByID = Dictionary(uniqueKeysWithValues: client.songsResult.map { ($0.id, $0) })
        return client
    }
}

/// What the main thread does after a change: when it has given the window server the frame with it, and how much
/// work there is until all has settled.
@MainActor
final class SwitchTimer {
    struct Time {
        /// From the change to the end of the first frame after it (ms).
        var first: Double
        /// From the change to the end of the longest stretch of work, whose frame has the new page (ms).
        var shown: Double
        /// The main thread's work in the second after it (ms).
        var work: Double
    }

    static func time(seconds: Double = 1, _ change: () -> Void) async -> Time {
        var stretches: [(start: Double, end: Double)] = []
        var start = CACurrentMediaTime()
        let began = start
        let activities = CFRunLoopActivity.beforeWaiting.rawValue | CFRunLoopActivity.afterWaiting.rawValue
        // After everything else that waits for the run loop's end, Core Animation's commit among it.
        let observer = CFRunLoopObserverCreateWithHandler(nil, activities, true, CFIndex.max) { _, activity in
            MainActor.assumeIsolated {
                let now = CACurrentMediaTime()
                if activity == .beforeWaiting {
                    stretches.append((start, now))
                } else {
                    start = now
                }
            }
        }
        let work = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
        CFRunLoopAddObserver(CFRunLoopGetMain(), observer, .commonModes)
        change()
        try? await Task.sleep(for: .seconds(seconds))
        let done = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
        CFRunLoopRemoveObserver(CFRunLoopGetMain(), observer, .commonModes)
        let longest = stretches.max { $0.end - $0.start < $1.end - $1.start }
        return Time(first: ((stretches.first?.end ?? began) - began) * 1_000, shown: ((longest?.end ?? began) - began) * 1_000,
                    work: Double(done - work) / 1_000_000)
    }
}

@MainActor
final class SwitchTimeTests: XCTestCase {
    func testHowSoonASwitchShows() async throws {
        guard ScreenshotTests.outputFolder() != nil,
              ProcessInfo.processInfo.operatingSystemVersion.majorVersion < 26 else {
            throw XCTSkip("Only where CI takes pictures, in the test's own window")
        }
        let media = FileManager.default.temporaryDirectory.appendingPathComponent("SwitchTimes-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: media) }
        let sample = try SampleLibrary(media: media)
        let model = AppModel(client: LargeLibrary.client(sample))
        model.system.picture = PictureMode(still: false)
        model.start()
        await model.library.refresh(force: true)
        let stage = ShotWindow(model: model, size: CGSize(width: 1180, height: 760), reports: false)
        defer {
            stage.close()
            model.shutdown()
        }
        try await Task.sleep(for: .seconds(2))

        let router = model.router
        let album = Route.album(sample.albumSummaries[0])
        let steps: [(String, () -> Void)] = [
            ("home to albums", { router.show(.albums) }),
            ("albums to an album", { router.open(album) }),
            ("back to albums", { router.back() }),
            ("albums to songs", { router.show(.songs) }),
            ("songs to playlists", { router.show(.playlists) }),
            ("playlists to settings", { router.show(.settings) }),
            ("settings to its next section", { model.settingsTab = .playback }),
            ("settings to home", { router.show(.home); model.settingsTab = .appearance }),
            ("now playing opens", { router.showNowPlaying(true, panel: .lyrics) }),
            ("now playing closes", { router.showNowPlaying(false) }),
        ]
        var times: [[SwitchTimer.Time]] = Array(repeating: [], count: steps.count)
        print(MachineSpeed.line)
        for round in 0..<8 {
            for (index, step) in steps.enumerated() {
                let time = await SwitchTimer.time(step.1)
                // The first round builds what the others find ready.
                if round > 0 {
                    times[index].append(time)
                } else {
                    print(String(format: "first visit: %@: first frame %.1f, shown %.1f, work %.1f", step.0, time.first, time.shown,
                                 time.work))
                }
            }
            if round == 0 || round == 7 { print(String(format: "memory: %.0f MB after %d rounds", Memory.megabytes, round + 1)) }
        }
        func middle(_ values: [Double]) -> Double { values.sorted()[values.count / 2] }
        print("switch times, the middle of \(times[0].count) (ms): the first frame, the longest's end, and the main thread's work "
            + "in the second after")
        for (step, times) in zip(steps, times) {
            print(String(format: "switch time: %@: first frame %.1f, shown %.1f, work %.1f", step.0, middle(times.map(\.first)),
                         middle(times.map(\.shown)), middle(times.map(\.work))))
        }
        XCTAssertFalse(router.nowPlayingShown)
    }
}

/// What the lyrics cost while they are sung word by word on Now Playing (ADR-0059: drawing must stay cheap). To the log,
/// as the switches: compare them with another version's.
@MainActor
final class LyricsCostTests: XCTestCase {
    func testWhatTheLyricsCostWhileTheyAreSung() async throws {
        guard ScreenshotTests.outputFolder() != nil,
              ProcessInfo.processInfo.operatingSystemVersion.majorVersion < 26 else {
            throw XCTSkip("Only where CI takes pictures, in the test's own window")
        }
        let media = FileManager.default.temporaryDirectory.appendingPathComponent("LyricsCost-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: media) }
        let sample = try SampleLibrary(media: media)
        let client = sample.client(backdrop: .artwork)
        client.timeGoesOn = true
        let model = AppModel(client: client)
        model.system.picture = PictureMode(still: false)
        model.start()
        let stage = ShotWindow(model: model, size: CGSize(width: 1180, height: 760), reports: false)
        defer {
            stage.close()
            model.shutdown()
        }
        print(MachineSpeed.line)
        for panel in [NowPlayingPanel.info, .lyrics] {
            for level in [AnimationsOption.lively, .calm] {
                model.handle([sample.settings {
                    $0.animations = level
                    $0.showTranslation = true
                }])
                model.handle(sample.playing(SampleLibrary.sungLyrics, atMs: 1_000))
                var playback = Fixture.playback(generation: 90, positionUs: 1_000_000, monoNs: client.monotonicNowNs(),
                                                durationUs: 200_000_000)
                playback.version = 90
                model.handle([.playback(playback)])
                model.router.showNowPlaying(true, panel: panel)
                try await Task.sleep(for: .seconds(1.5))
                let before = Self.processorTime()
                try await Task.sleep(for: .seconds(8))
                let used = Self.processorTime() - before
                print(String(format: "lyrics cost: %@, %@: %.1f %% of a processor", "\(panel)", level.rawValue, used / 8 * 100))
                model.router.showNowPlaying(false)
                try await Task.sleep(for: .seconds(1))
            }
        }
    }

    /// The processor time this process has used, in seconds.
    private static func processorTime() -> Double {
        var usage = rusage()
        getrusage(RUSAGE_SELF, &usage)
        func seconds(_ time: timeval) -> Double { Double(time.tv_sec) + Double(time.tv_usec) / 1_000_000 }
        return seconds(usage.ru_utime) + seconds(usage.ru_stime)
    }
}
