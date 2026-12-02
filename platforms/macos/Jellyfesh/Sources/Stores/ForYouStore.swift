// For You (docs/ui.md "For You", ADR-0031): the core's `ForYou` slice, each ready source's
// recommendations and then Because You Played shelves. The page (and Home's For You section in the
// phone layout) asks for what is stale as it appears; Try Again asks for one source's shelf. The
// core keeps what it loaded and never polls.

import Foundation
import Observation

@MainActor
@Observable
final class ForYouStore {
    let client: CoreClient
    private let tracker: CommandTracker
    private let toasts: ToastCenter

    private(set) var state: ForYouState = .empty
    /// The core has answered at least once: until then the page shows placeholder shelves.
    private(set) var received = false

    init(client: CoreClient, tracker: CommandTracker, toasts: ToastCenter) {
        self.client = client
        self.tracker = tracker
        self.toasts = toasts
    }

    func apply(_ state: ForYouState) {
        self.state = state
        received = true
    }

    /// The page or Home's section appeared: the core loads what is stale.
    func appeared() {
        send(.refreshForYou(plugin: nil))
    }

    /// Try Again, for a source whose shelf failed.
    func retry(_ plugin: String) {
        send(.refreshForYou(plugin: plugin))
    }

    // MARK: What the page shows

    /// The sources' shelves the page shows: those with items, loading (a placeholder) or failed
    /// (why, with Try Again).
    var sourceShelves: [ForYouSourceShelf] {
        state.sources.filter { !$0.items.isEmpty || $0.loading || $0.error != nil }
    }

    /// Because You Played is being made and has no shelves yet: two placeholder shelves.
    var becausePlaceholders: Bool {
        state.because.isEmpty && state.becauseLoading
    }

    /// Nothing to show and nothing loading: "Nothing for You Yet".
    var isEmpty: Bool {
        received && sourceShelves.isEmpty && state.because.isEmpty && !state.becauseLoading
    }

    /// "Updated 5 minutes ago" for a source's kept shelf; nil while it loads or before it has.
    func updatedLine(_ shelf: ForYouSourceShelf, now: Date = Date()) -> String? {
        guard !shelf.loading, let ms = shelf.refreshedAtMs else { return nil }
        return SourceLibraryStore.updatedLine(refreshedAt: Date(timeIntervalSince1970: TimeInterval(ms) / 1000),
                                              now: now)
    }

    private func send(_ command: CoreCommand) {
        let id = client.send(command)
        tracker.watch(id) { [weak self] message in
            // A build without For You yet says so calmly.
            guard !isNotAvailableMessage(message) else { return }
            self?.toasts.show(message)
        }
    }
}
