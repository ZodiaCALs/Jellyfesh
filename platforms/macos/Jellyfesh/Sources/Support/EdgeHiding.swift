// When the mini player, kept at an edge of the screen, slides out of sight and when it comes back
// (Hide at the Screen's Edge, ADR-0049 §2). The rule alone, without a clock: the window
// (Platform/MiniPlayerWindow.swift) says what happens to it and asks what is due, and after how long.

struct EdgeHiding: Equatable {
    enum Step: Equatable {
        case hide, show
    }

    /// A step, and how long everything has to stay as it is before it is taken.
    struct Due: Equatable {
        var step: Step
        var afterMs: Int
    }

    /// The window is kept at an edge it can hide at.
    var docked = false
    /// The pointer is on the window; on its tab while the window is hidden.
    var pointed = false
    /// The window's menu is open.
    var menuOpen = false
    /// The window has the keyboard's focus.
    var focused = false
    /// The person moves the window or drags its edge.
    var dragged = false
    private(set) var hidden = false

    /// What happens next if nothing changes.
    var due: Due? {
        if hidden {
            // With its edge gone (a display, or Pro) or the keyboard in it, it shows at once.
            if !docked || focused { return Due(step: .show, afterMs: 0) }
            return pointed ? Due(step: .show, afterMs: Tokens.MiniWindow.showDelayMs) : nil
        }
        guard docked, !pointed, !menuOpen, !focused, !dragged else { return nil }
        return Due(step: .hide, afterMs: Tokens.MiniWindow.hideDelayMs)
    }

    mutating func take(_ step: Step) {
        hidden = step == .hide
        // The pointer was on the other of the two, the window or its tab.
        pointed = false
    }
}
