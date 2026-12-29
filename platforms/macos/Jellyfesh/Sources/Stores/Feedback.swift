// Command failures and messages for the person.

import AppKit
import Observation

/// Routes `.commandFailed` to whoever sent the command. Commands are fire-and-forget (the core
/// sends nothing on success), so only the latest few are remembered.
@MainActor
final class CommandTracker {
    private var handlers: [CommandID: (String) -> Void] = [:]
    private var order: [CommandID] = []
    private let capacity = 128

    /// `onFailure` hears the command's failure; a second watcher of the same command (a page's
    /// Refresh and the page itself, ADR-0044) hears it after the first.
    func watch(_ id: CommandID, onFailure: @escaping (String) -> Void) {
        guard id != 0 else {
            onFailure(String(localized: "The player has stopped."))
            return
        }
        if let earlier = handlers[id] {
            handlers[id] = { message in
                earlier(message)
                onFailure(message)
            }
            return
        }
        handlers[id] = onFailure
        order.append(id)
        if order.count > capacity {
            handlers[order.removeFirst()] = nil
        }
    }

    /// Hands a failure to its sender; false when nobody watched the command.
    func fail(_ id: CommandID, message: String) -> Bool {
        guard let handler = handlers.removeValue(forKey: id) else { return false }
        order.removeAll { $0 == id }
        handler(message)
        return true
    }
}

/// What VoiceOver says without being on it: at once, or `politely`, when it has said the rest.
enum VoiceOver {
    @MainActor
    static func say(_ text: String, politely: Bool = false) {
        let priority: NSAccessibilityPriorityLevel = politely ? .medium : .high
        NSAccessibility.post(
            element: NSApplication.shared,
            notification: .announcementRequested,
            userInfo: [.announcement: text, .priority: priority.rawValue]
        )
    }
}

/// One short message at a time, shown at the top of the window and read out by VoiceOver.
@MainActor
@Observable
final class ToastCenter {
    private(set) var message: String?
    /// The message says what worked, not what went wrong.
    private(set) var good = false
    @ObservationIgnored private var hideTask: Task<Void, Never>?

    func show(_ text: String, good: Bool = false) {
        message = text
        self.good = good
        VoiceOver.say(text)
        hideTask?.cancel()
        hideTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(5))
            guard !Task.isCancelled else { return }
            self?.message = nil
        }
    }

    func dismiss() {
        hideTask?.cancel()
        message = nil
    }
}
