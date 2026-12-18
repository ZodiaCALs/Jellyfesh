// A page's Refresh and a Shuffle's whole list (v0.1.1, ADR-0044). Refresh asks the core to load a
// page again from the library and the sources, past its caches; the core answers with the page's
// usual events and then says the Refresh ended (`.refreshed`). A Shuffle of a source's list
// gathers every page first: while it does, "Loading Songs… {loaded}" with Cancel; when the list
// had more songs than a Shuffle takes, "Shuffling the first {n} songs.".

import Foundation
import Observation

/// What a page's header button and View › Refresh (⌘R) run: the page's Refresh.
struct PageRefreshAction {
    var target: RefreshTarget
    var perform: () -> Void
}

/// The Refresh in flight for each page, and the pages shown that can refresh.
@MainActor
@Observable
final class RefreshStore {
    private let client: CoreClient
    private let tracker: CommandTracker
    private let toasts: ToastCenter

    /// The Refresh in flight for each page, until the core says it ended.
    private(set) var running: [RefreshTarget: CommandID] = [:]
    /// The pages shown that can refresh, the one shown last at the end.
    private var shown: [ShownPage] = []

    private struct ShownPage {
        let token: UUID
        var action: PageRefreshAction
    }

    init(client: CoreClient, tracker: CommandTracker, toasts: ToastCenter) {
        self.client = client
        self.tracker = tracker
        self.toasts = toasts
    }

    func isRefreshing(_ target: RefreshTarget) -> Bool {
        running[target] != nil
    }

    /// Sends the page's Refresh unless one runs; the id it went out with, 0 when none did.
    @discardableResult
    func refresh(_ target: RefreshTarget) -> CommandID {
        guard running[target] == nil else { return 0 }
        let id = client.send(.refresh(target))
        guard id != 0 else {
            toasts.show(String(localized: "The player has stopped."))
            return 0
        }
        running[target] = id
        tracker.watch(id) { [weak self] message in
            self?.ended(id, error: message)
        }
        return id
    }

    /// The core says a Refresh ended; a part that could not be reloaded says why.
    func apply(refreshed request: CommandID, error: String?) {
        ended(request, error: error)
    }

    private func ended(_ request: CommandID, error: String?) {
        guard let target = running.first(where: { $0.value == request })?.key else { return }
        running[target] = nil
        if let error, !error.isEmpty {
            toasts.show(error)
        }
    }

    // MARK: The page shown

    /// The page that View › Refresh (⌘R) refreshes: the one shown last.
    var shownPage: PageRefreshAction? {
        shown.last?.action
    }

    /// Refreshes the page shown (View › Refresh, ⌘R).
    func refreshShownPage() {
        shownPage?.perform()
    }

    /// A page appeared: it is the one shown now (nil: it has nothing to refresh yet).
    func appeared(_ token: UUID, _ action: PageRefreshAction?) {
        shown.removeAll { $0.token == token }
        if let action {
            shown.append(ShownPage(token: token, action: action))
        }
    }

    /// What a page shown refreshes changed (the search's words): it keeps its place.
    func update(_ token: UUID, _ action: PageRefreshAction?) {
        guard let index = shown.firstIndex(where: { $0.token == token }) else {
            appeared(token, action)
            return
        }
        if let action {
            shown[index].action = action
        } else {
            shown.remove(at: index)
        }
    }

    /// A page went away.
    func disappeared(_ token: UUID) {
        shown.removeAll { $0.token == token }
    }
}

/// A Shuffle gathering a source's whole list: how far it got while more pages are to come, with
/// Cancel; then, when the list had more songs than a Shuffle takes, how many play.
@MainActor
@Observable
final class GatheringStore {
    private let client: CoreClient
    private let toasts: ToastCenter

    /// The gathering under way, while the core says more pages are to come.
    private(set) var progress: CollectionLoadingProgress?

    init(client: CoreClient, toasts: ToastCenter) {
        self.client = client
        self.toasts = toasts
    }

    func apply(_ update: CollectionLoadingProgress) {
        guard update.done else {
            progress = update
            return
        }
        if progress?.request == update.request {
            progress = nil
        }
        if update.capped {
            toasts.show(GatheringText.capped(update.limit))
        }
    }

    /// Cancel: the queue stays as it was.
    func cancel() {
        guard let request = progress?.request else { return }
        client.send(.cancelCollectionLoading(request: request))
        progress = nil
    }
}

/// What the gathering's notice says.
enum GatheringText {
    /// "Loading Songs… 400", or "Loading Songs… 400 of 1200" when the source says how many.
    static func loading(_ progress: CollectionLoadingProgress) -> String {
        if let total = progress.total, total >= progress.loaded {
            return String(localized: "Loading Songs… \(Int(progress.loaded)) of \(Int(min(total, progress.limit)))")
        }
        return String(localized: "Loading Songs… \(Int(progress.loaded))")
    }

    /// The list had more songs than a Shuffle takes.
    static func capped(_ limit: UInt32) -> String {
        String(localized: "Shuffling the first \(Int(limit)) songs.")
    }
}
