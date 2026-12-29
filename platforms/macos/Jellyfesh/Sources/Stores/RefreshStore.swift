// A page's Refresh and a source's long list (v0.1.1, ADR-0044; v0.1.2, ADR-0053). Refresh asks the core to
// load a page again from the library and the sources, past its caches; the core answers with the page's
// usual events and then says the Refresh ended (`.refreshed`). A Shuffle of a source's list gathers every
// page first, and any list may wait for a busy service: while it does, "Loading Songs… {loaded}" with
// Cancel and what it waits for; one that ended early says how much of it is in the queue. When the list had
// more songs than a Shuffle takes, "Shuffling the first {n} songs.".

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

/// A source's long list on its way: how far it got while more pages are to come, with Cancel, and what it waits
/// for while its service is busy; or, when it ended early, how much of it is in the queue, with Load the Rest.
/// The core counts, waits and asks again; this keeps what it said last (docs/busy-sources.md).
@MainActor
@Observable
final class GatheringStore {
    private let client: CoreClient
    private let toasts: ToastCenter

    /// What the notice is about: a list on its way, or one that ended early (`done`, with why).
    private(set) var progress: CollectionLoadingProgress?
    /// Load the Rest was pressed: the core says next that the list is on its way again.
    private(set) var asked = false

    /// How long the notice of a list that ended early stays, in seconds.
    @ObservationIgnored private let stay: Double
    /// Tells VoiceOver.
    @ObservationIgnored private let announce: @MainActor (String) -> Void
    /// The pointer or the focus is on the notice.
    @ObservationIgnored private var held = false
    @ObservationIgnored private var closing: Task<Void, Never>?
    @ObservationIgnored private var said: Said?

    /// What VoiceOver heard last.
    private struct Said {
        var request: CommandID
        var done: Bool
        var reason: String?
    }

    init(client: CoreClient, toasts: ToastCenter, stay: Double = 10,
         announce: @escaping @MainActor (String) -> Void = { VoiceOver.say($0, politely: true) }) {
        self.client = client
        self.toasts = toasts
        self.stay = stay
        self.announce = announce
    }

    /// The list ended early, and the notice says so.
    var endedEarly: Bool { progress?.done == true }

    func apply(_ update: CollectionLoadingProgress) {
        guard update.done, update.notice == nil else {
            show(update)
            return
        }
        if progress?.request == update.request {
            show(nil)
        }
        if update.capped {
            toasts.show(GatheringText.capped(update.limit))
        }
    }

    /// Cancel: the songs that came stay.
    func cancel() {
        guard let progress, !progress.done else { return }
        client.send(.cancelCollectionLoading(request: progress.request))
        show(nil)
    }

    /// Load the Rest: any Refresh goes on with a list that was left, and the one of Songs asks for nothing else.
    /// The core answers at once with the same list on its way.
    func loadRest() {
        guard endedEarly, !asked else { return }
        asked = true
        client.send(.refresh(.songs))
    }

    /// The notice of a list that ended early is closed. The core asks for the rest all the same.
    func close() {
        if endedEarly { show(nil) }
    }

    /// The pointer or the focus came to the notice, or left it: it does not go by itself while either is there.
    func hold(_ holds: Bool) {
        guard holds != held else { return }
        held = holds
        closeLater()
    }

    private func show(_ update: CollectionLoadingProgress?) {
        progress = update
        asked = false
        say(update)
        closeLater()
    }

    private func closeLater() {
        closing?.cancel()
        closing = nil
        guard endedEarly, !held else { return }
        closing = Task { [weak self, stay] in
            try? await Task.sleep(for: .seconds(stay))
            guard !Task.isCancelled else { return }
            self?.close()
        }
    }

    /// VoiceOver hears the notice once for each change of its words, not at every count, and nothing when a list
    /// that waited goes on.
    private func say(_ update: CollectionLoadingProgress?) {
        guard let update else {
            said = nil
            return
        }
        let reason = GatheringText.reason(update)
        if let said, said.request == update.request, said.done == update.done, reason == nil || reason == said.reason {
            return
        }
        said = Said(request: update.request, done: update.done, reason: reason)
        // The count was heard when the list set out.
        let count = update.done || reason == nil ? GatheringText.count(update) : nil
        announce([count, reason].compactMap { $0 }.joined(separator: " "))
    }
}

/// What the notice of a long list says.
enum GatheringText {
    /// Its first line; nil before the first songs while the line under it says what the list waits for.
    static func count(_ progress: CollectionLoadingProgress) -> String? {
        if progress.loaded == 0, progress.notice != nil { return nil }
        return progress.done ? inQueue(progress) : loading(progress)
    }

    /// "Loading Songs… 400", or "Loading Songs… 400 of 1200" when the source says how many.
    static func loading(_ progress: CollectionLoadingProgress) -> String {
        if let all = whole(progress) {
            return String(localized: "Loading Songs… \(Int(progress.loaded)) of \(all)")
        }
        return String(localized: "Loading Songs… \(Int(progress.loaded))")
    }

    /// "340 of 1200 songs are in the queue.", of a list that ended early.
    static func inQueue(_ progress: CollectionLoadingProgress) -> String {
        if let all = whole(progress) {
            return String(localized: "\(Int(progress.loaded)) of \(all) songs are in the queue.")
        }
        return String(localized: "\(Int(progress.loaded)) songs are in the queue.")
    }

    /// How many songs the whole list has, as far as it takes them; nil when the source doesn't say, or says fewer
    /// than came.
    private static func whole(_ progress: CollectionLoadingProgress) -> Int? {
        guard let total = progress.total, total >= progress.loaded else { return nil }
        return Int(min(total, progress.limit))
    }

    /// The line under the count: what the list waits for or, when it ended early, how the rest comes.
    static func reason(_ progress: CollectionLoadingProgress) -> String? {
        switch progress.notice {
        case nil:
            return nil
        case .busy(let service)?:
            return progress.done ? withTheNextSong
                : String(localized: "\(service) is busy. The rest will load by itself.")
        case .unreachable(let service)?:
            return progress.done ? withTheNextSong
                : String(localized: "\(service) can’t be reached. The rest will load by itself.")
        case .failed(let service, let error)?:
            return "\(service): \(error)"
        }
    }

    private static var withTheNextSong: String {
        String(localized: "The rest will load when the next song starts.")
    }

    /// The list had more songs than a Shuffle takes.
    static func capped(_ limit: UInt32) -> String {
        String(localized: "Shuffling the first \(Int(limit)) songs.")
    }
}
