// Radio (docs/ui.md "Radio", ADR-0035): the core's `Radio` slice, as For You's card, the player
// bar, Now Playing's More and the queue show it. The core picks the songs and keeps the queue
// filled; the app sends Start Radio and Stop Radio, and words the core's refusals.

import Foundation
import Observation

@MainActor
@Observable
final class RadioStore {
    let client: CoreClient
    private let tracker: CommandTracker
    private let toasts: ToastCenter

    private(set) var state: RadioState = .off

    init(client: CoreClient, tracker: CommandTracker, toasts: ToastCenter) {
        self.client = client
        self.tracker = tracker
        self.toasts = toasts
    }

    func apply(_ state: RadioState) {
        guard state.version >= self.state.version else { return }
        self.state = state
    }

    /// The player bar, Now Playing's More and the queue say "Playing from Radio", with Stop Radio.
    var isPlaying: Bool { state.on }

    /// For You's card offers Start Radio: Radio is off and there is something to start from.
    var offersStart: Bool { !state.on && state.seeds > 0 }

    /// The line under the card's title.
    var line: String {
        if state.on { return String(localized: "Playing from Radio") }
        if state.seeds > 0 { return String(localized: "Songs like your favourites, from your library and your sources.") }
        return String(localized: "Like a few songs, then start Radio.")
    }

    /// Start Radio; when the core cannot, a toast says why in the app's words.
    func start() { send(.startRadio) }

    /// Stop Radio: its songs still to come leave the queue.
    func stop() { send(.stopRadio) }

    /// The core's refusals of Start Radio in the app's words; nil for any other message.
    static func refusal(_ message: String) -> String? {
        switch message {
        case "Like a few songs, then start Radio.":
            return String(localized: "Like a few songs, then start Radio.")
        case "You're offline, and none of your liked songs is on this device.":
            return String(localized: "You're offline, and none of your liked songs is on this device.")
        default:
            return nil
        }
    }

    private func send(_ command: CoreCommand) {
        let id = client.send(command)
        tracker.watch(id) { [weak self] message in
            self?.toasts.show(RadioStore.refusal(message) ?? message)
        }
    }
}
