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
    private(set) var docked = false
    /// The person has been with the window where it is: the pointer or the keyboard was in it, or they moved it
    /// there. Until then it stays, so that a window they did not put at an edge themselves is seen there first.
    private(set) var met = false
    /// The pointer is on the window; on its tab while the window is hidden.
    var pointed = false {
        didSet { meet(pointed) }
    }
    /// The window's menu is open.
    var menuOpen = false {
        didSet { meet(menuOpen) }
    }
    /// The window has the keyboard's focus.
    var focused = false {
        didSet { meet(focused) }
    }
    /// The person moves the window or drags its edge.
    var dragged = false {
        didSet { meet(dragged) }
    }
    private(set) var hidden = false

    /// What happens next if nothing changes.
    var due: Due? {
        if hidden {
            // With its edge gone (a display, or Pro), at another one, or with the keyboard in it, it shows at once.
            if !docked || !met || focused { return Due(step: .show, afterMs: 0) }
            return pointed ? Due(step: .show, afterMs: Tokens.MiniWindow.showDelayMs) : nil
        }
        guard docked, met, !pointed, !menuOpen, !focused, !dragged else { return nil }
        return Due(step: .hide, afterMs: Tokens.MiniWindow.hideDelayMs)
    }

    /// The window is at an edge it can hide at now, or at none. `anew`: it came there without the person: it opened
    /// there, its display is gone, or its new size pushed it.
    mutating func put(docked: Bool, anew: Bool) {
        // Hidden, it is only its tab that the pointer can be on.
        if anew { met = !hidden && (pointed || menuOpen || focused || dragged) }
        self.docked = docked
    }

    private mutating func meet(_ with: Bool) {
        if with { met = true }
    }

    mutating func take(_ step: Step) {
        hidden = step == .hide
        // The pointer was on the other of the two, the window or its tab.
        pointed = false
    }
}
