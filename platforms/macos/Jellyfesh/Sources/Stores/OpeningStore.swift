// The opening animation over the main window (ADR-0047; OpeningCover draws it): once at a cold start, by the
// copy of the settings the last start left, and when Opening Animation is turned on. It holds nothing up:
// the app loads and answers under it, a click or a key ends it, and sheets that open by themselves wait for
// it.

import Foundation
import Observation

@MainActor
@Observable
final class OpeningStore {
    /// One playing of it.
    struct Run: Equatable, Identifiable {
        var id: Int
        /// The App Icon setting.
        var icon: String
        /// Under Reduce Motion the finished icon only fades in and out.
        var still: Bool
    }

    /// The cover lies over the window.
    private(set) var run: Run?
    /// A click or a key ended it: it is fading away.
    private(set) var skipping = false

    @ObservationIgnored private var runs = 0
    /// How long a run may take at most, in seconds: it goes then, whatever became of its window.
    @ObservationIgnored private let limit: Double

    init(limit: Double = 6) {
        self.limit = limit
    }

    /// A cold start. Never under XCTest, whose tests picture the app as it is (one that wants it plays it).
    func start(_ copy: OpeningCopy, reduceMotion: Bool, automated: Bool = WelcomeInfo.automated()) {
        guard copy.plays, !automated else { return }
        play(icon: copy.icon, still: reduceMotion || copy.reduceEffects)
    }

    /// Over the window as it is: Opening Animation was turned on.
    func play(icon: String, still: Bool) {
        runs += 1
        let run = Run(id: runs, icon: icon, still: still)
        self.run = run
        skipping = false
        Task { [weak self, limit] in
            try? await Task.sleep(for: .seconds(limit))
            self?.ended(run)
        }
    }

    /// A click on the cover, or any key.
    func skip() {
        if run != nil { skipping = true }
    }

    /// The cover has gone.
    func ended(_ run: Run) {
        guard self.run == run else { return }
        self.run = nil
        skipping = false
    }
}
