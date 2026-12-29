// The mini player (ADR-0026 §4, ADR-0049; docs/ui.md "The player bar and the mini player"): a small
// window above other windows with the cover, the title and the artist, previous, play and next, the
// song's progress and the lyrics bar's line. The bar's mini player button and View › Open Mini
// Player (⌥⌘M; ⌘M minimises) open it, and its own button closes it. Its layout, shape and size, Keep on
// Top (on by default), Open When the Window Is Closed (off), Show Lyrics Line (on) and Hide at the
// Screen's Edge are settings, in Settings › Appearance › Mini Player and in its own menu; what they come
// to is one window with every length resolved by the core (`LookState.miniWindow`), which is what is
// shown. The window is AppKit's (Platform/MiniPlayerWindow.swift), behind `MiniPlayerHost` so tests use
// a stand-in.

import Foundation
import Observation

/// Where the mini player shows: the floating panel, or a stand-in in tests.
@MainActor
protocol MiniPlayerHost: AnyObject {
    /// Brings the window up, making it the first time, without making Jellyfesh the active app.
    func show()
    /// Takes the window off the screen.
    func hide()
    /// Above other apps' windows (Keep on Top), or among them as a normal window.
    func setKeepOnTop(_ keepOnTop: Bool)
    /// The window has another layout, shape or size, or hides at the screen's edge or no longer.
    func setWindow(_ window: MiniWindowSpec)
    /// The pointer came to the window or its tab, or left it.
    func pointerChanged()
    /// The tab was clicked: the window comes back.
    func comeBack()
    /// Opens the window's menu (VoiceOver's).
    func showMenu()
}

@MainActor
@Observable
final class MiniPlayerStore {
    /// The window is up.
    private(set) var shown = false
    /// Settings › Appearance › Mini Player, as the core keeps them (these defaults until it says).
    private(set) var keepOnTop = true
    private(set) var opensWhenWindowCloses = false
    /// The window as it is drawn: the core's, or while its edge is dragged the one at that size.
    private(set) var window = MiniWindowSpec.standard
    /// The pointer is on the window.
    private(set) var pointed = false
    /// The pointer is on the tab that stays at the screen's edge.
    private(set) var tabPointed = false
    /// The window has the keyboard's focus.
    private(set) var focused = false
    /// Its edge is dragged.
    private(set) var resizing = false

    /// Keeps the size the person dragged the window to (Size: Custom).
    @ObservationIgnored var keepSize: ((CGSize) -> Void)?
    /// Brings Jellyfesh's window up.
    @ObservationIgnored var openApp: (() -> Void)?
    @ObservationIgnored private var host: MiniPlayerHost?

    /// Close, and in the Cover layout the lines and the buttons, show.
    var controlsShown: Bool { pointed || focused || resizing }

    /// The window to show the mini player in. Until one is attached the store only keeps the state.
    func attach(_ host: MiniPlayerHost) {
        self.host = host
        host.setKeepOnTop(keepOnTop)
        if shown {
            host.show()
        }
    }

    /// Opens the mini player (the bar's button, View › Open Mini Player).
    func open() {
        guard !shown else { return }
        shown = true
        host?.show()
    }

    /// Closes it (its own button, View › Close Mini Player).
    func close() {
        guard shown else { return }
        shown = false
        pointed = false
        tabPointed = false
        focused = false
        host?.hide()
    }

    func toggle() {
        if shown { close() } else { open() }
    }

    /// Follows the Mini Player settings that are the window's own.
    func apply(keepOnTop: Bool, opensWhenWindowCloses: Bool) {
        if keepOnTop != self.keepOnTop {
            self.keepOnTop = keepOnTop
            host?.setKeepOnTop(keepOnTop)
        }
        self.opensWhenWindowCloses = opensWhenWindowCloses
    }

    /// Follows the window the core works out from the rest of them. Not while the person drags its edge:
    /// what they let go at is kept, and comes back from the core.
    func follow(_ window: MiniWindowSpec) {
        guard !resizing, window != self.window else { return }
        self.window = window
        host?.setWindow(window)
    }

    /// The main window closed: Open When the Window Is Closed opens the mini player while music
    /// plays.
    func mainWindowClosed(playing: Bool) {
        if opensWhenWindowCloses && playing {
            open()
        }
    }

    // MARK: What the window hears

    func point(_ inside: Bool) {
        guard inside != pointed else { return }
        pointed = inside
        host?.pointerChanged()
    }

    func pointTab(_ inside: Bool) {
        guard inside != tabPointed else { return }
        tabPointed = inside
        host?.pointerChanged()
    }

    func focus(_ focused: Bool) {
        if focused != self.focused { self.focused = focused }
    }

    /// The tab was clicked, or VoiceOver pressed it.
    func comeBack() {
        host?.comeBack()
    }

    func showMenu() {
        host?.showMenu()
    }

    /// Its edge is dragged to `size`: the window at the nearest size its layout can have.
    func drag(to size: CGSize) -> MiniWindowSpec {
        resizing = true
        let dragged = MiniWindowGeometry.sized(window, to: size)
        if dragged != window { window = dragged }
        return dragged
    }

    /// The person let go of the edge.
    func endDrag() {
        guard resizing else { return }
        resizing = false
        keepSize?(window.size)
    }
}
