// The window's title bar in the Top Bar layout (ADR-0050). The bar takes the title bar's place at
// the window's top, so the window's three buttons stand at its start, centred on its height, and
// the rest of it moves the window and answers a double click as a title bar does. AppKit has no way
// to say where the buttons go: their strip (the title bar's view, which holds them) is made as deep
// as the bar and the buttons are moved in it, again each time AppKit lays the strip out; the system's
// places come back in the other layouts, under Now Playing and in full screen, where the strip has a
// window of its own.

import AppKit
import SwiftUI

/// The three buttons of a window and the strip they stand in.
@MainActor
struct TitleBarButtons {
    /// Where AppKit has them: how deep the strip is, and the buttons in it.
    struct Places: Equatable {
        var depth: CGFloat
        var buttons: [CGPoint]
    }

    /// The strip along the window's top, over the content, and the view in it that holds the buttons.
    let strip: NSView
    let bar: NSView
    let buttons: [NSButton]

    /// Nil for a window without them.
    init?(_ window: NSWindow) {
        let buttons = [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton]
            .compactMap { window.standardWindowButton($0) }
        guard buttons.count == 3, let bar = buttons[0].superview, let strip = bar.superview,
              strip.superview != nil else { return nil }
        self.strip = strip
        self.bar = bar
        self.buttons = buttons
    }

    /// From the first button's start to the last one's end.
    var width: CGFloat {
        buttons[2].frame.maxX - buttons[0].frame.minX
    }

    /// Where they are now.
    var places: Places {
        Places(depth: strip.frame.height, buttons: buttons.map(\.frame.origin))
    }

    /// Puts the first button's start and all their middles at `point`, measured from the window's top
    /// left, in a strip `depth` deep. Nothing changes when they are there already.
    func place(at point: CGPoint, depth: CGFloat) {
        deepen(to: depth)
        guard let frame = strip.superview else { return }
        let middle = bar.convert(NSPoint(x: point.x, y: frame.bounds.maxY - point.y), from: frame)
        let shift = middle.x - buttons[0].frame.minX
        move(to: buttons.map { button in
            CGPoint(x: button.frame.minX + shift, y: middle.y - button.frame.height / 2)
        })
    }

    /// Puts everything back where AppKit had it.
    func restore(_ places: Places) {
        deepen(to: places.depth)
        move(to: places.buttons)
    }

    private func deepen(to depth: CGFloat) {
        guard let frame = strip.superview else { return }
        let place = NSRect(x: strip.frame.minX, y: frame.bounds.maxY - depth, width: strip.frame.width, height: depth)
        if strip.frame != place { strip.frame = place }
        if bar.frame != strip.bounds { bar.frame = strip.bounds }
    }

    private func move(to origins: [CGPoint]) {
        for (button, origin) in zip(buttons, origins) where button.frame.origin != origin {
            button.setFrameOrigin(origin)
        }
    }
}

/// The room for the window's buttons at the top bar's start: they stand in its middle for as long as
/// it is there and `holds` them.
struct WindowButtonsRoom: NSViewRepresentable {
    /// Off while Now Playing covers the bar, whose own top row starts beside the system's places.
    var holds: Bool
    /// The same, asked whenever the buttons are looked at: for a bar that is made in the moment Now Playing opens,
    /// `holds` is from before.
    var holdsNow: @MainActor () -> Bool
    /// The strip reaches this far down from the window's top.
    var depth: CGFloat
    /// The window is in full screen, where its buttons are not in the bar and need no room.
    @Binding var fullScreen: Bool

    /// What the buttons take on macOS 14 and 15, until the window's own are measured.
    static let width: CGFloat = 54

    func makeNSView(context: Context) -> RoomView {
        RoomView()
    }

    func updateNSView(_ view: RoomView, context: Context) {
        view.onFullScreen = { fullScreen = $0 }
        view.depth = depth
        view.holdsNow = holdsNow
        view.holds = holds
        view.place()
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: RoomView, context: Context) -> CGSize? {
        CGSize(width: nsView.buttonsWidth, height: proposal.height ?? depth)
    }

    static func dismantleNSView(_ view: RoomView, coordinator: ()) {
        view.holds = false
    }

    final class RoomView: NSView {
        var onFullScreen: ((Bool) -> Void)?
        var depth: CGFloat = 0
        var holdsNow: @MainActor () -> Bool = { true }
        var holds = false {
            didSet { if !holds { release() } }
        }
        /// The system's places, while the buttons are not there.
        private var system: TitleBarButtons.Places?
        /// The strip whose changes this view hears.
        private weak var watched: NSView?
        /// They are being given back: AppKit says that the strip changed, and it stays as it is.
        private var releasing = false
        /// The window is on its way to full screen, where the buttons are the system's.
        private var leaving = false
        private var reported: Bool?

        var buttonsWidth: CGFloat {
            window.flatMap { TitleBarButtons($0) }?.width ?? WindowButtonsRoom.width
        }

        override func viewWillMove(toWindow newWindow: NSWindow?) {
            super.viewWillMove(toWindow: newWindow)
            if newWindow !== window {
                release()
                NotificationCenter.default.removeObserver(self)
                watched = nil
            }
        }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            guard let window else { return }
            let center = NotificationCenter.default
            center.addObserver(self, selector: #selector(leavesWindow(_:)),
                               name: NSWindow.willEnterFullScreenNotification, object: window)
            for name in [NSWindow.didEnterFullScreenNotification, NSWindow.didExitFullScreenNotification,
                         NSWindow.didResizeNotification, NSWindow.didBecomeKeyNotification,
                         NSWindow.didChangeBackingPropertiesNotification] {
                center.addObserver(self, selector: #selector(windowChanged(_:)), name: name, object: window)
            }
            // AppKit lays the strip out again when it likes, and may make a new one (macOS 26 did as the
            // window's title changed): looked at again after every event, which costs nothing while the
            // buttons are where they belong.
            center.addObserver(self, selector: #selector(stripChanged(_:)), name: NSWindow.didUpdateNotification,
                               object: window)
            windowChanged(nil)
        }

        /// Hears when AppKit moves this strip or its first button.
        private func watch(_ title: TitleBarButtons) {
            guard title.strip !== watched else { return }
            let center = NotificationCenter.default
            if watched != nil {
                center.removeObserver(self, name: NSView.frameDidChangeNotification, object: nil)
            }
            watched = title.strip
            for view in [title.strip, title.buttons[0]] {
                view.postsFrameChangedNotifications = true
                center.addObserver(self, selector: #selector(stripChanged(_:)), name: NSView.frameDidChangeNotification,
                                   object: view)
            }
        }

        override func layout() {
            super.layout()
            place()
        }

        /// Moves the buttons into the room, if they are to be there and are not, or back.
        func place() {
            guard !releasing, !leaving else { return }
            guard holds, holdsNow() else {
                release()
                return
            }
            guard let window, !window.styleMask.contains(.fullScreen), bounds.width > 0,
                  let title = TitleBarButtons(window), let top = title.strip.superview?.bounds.maxY else { return }
            watch(title)
            if system == nil { system = Self.system(of: window, now: title.places) }
            let room = convert(bounds, to: nil)
            title.place(at: CGPoint(x: room.minX, y: top - room.midY), depth: depth)
        }

        /// The system's places in a window, from before a room first moved its buttons. They are the same for as long
        /// as there is the window; read again later, they could be the bar's: AppKit takes the buttons into a new
        /// strip as they are, and a new room may come before the old one goes.
        private static func system(of window: NSWindow, now places: TitleBarButtons.Places) -> TitleBarButtons.Places {
            if let before = known.object(forKey: window) { return before.places }
            known.setObject(Known(places), forKey: window)
            return places
        }

        private static let known = NSMapTable<NSWindow, Known>.weakToStrongObjects()

        private final class Known {
            let places: TitleBarButtons.Places
            init(_ places: TitleBarButtons.Places) { self.places = places }
        }

        /// Gives the buttons back to the system's places, also those that an earlier room of the window left in the
        /// bar. Nothing changes when they are there already, nor in full screen, where they are the system's.
        func release() {
            let kept = system
            system = nil
            guard let window, let title = TitleBarButtons(window) else { return }
            let full = leaving || window.styleMask.contains(.fullScreen)
            guard let places = kept ?? (full ? nil : Self.known.object(forKey: window)?.places) else { return }
            releasing = true
            title.restore(places)
            releasing = false
        }

        @objc private func leavesWindow(_ notification: Notification) {
            leaving = true
            release()
        }

        @objc private func windowChanged(_ notification: Notification?) {
            guard let window else { return }
            let full = window.styleMask.contains(.fullScreen)
            // Back from full screen, or never there: a window that could not enter it stays as it was.
            if !full, notification?.name != NSWindow.didResizeNotification { leaving = false }
            place()
            guard full != reported else { return }
            reported = full
            let report = onFullScreen
            // Not during a view update.
            DispatchQueue.main.async { report?(full) }
        }

        @objc private func stripChanged(_ notification: Notification) {
            place()
        }
    }
}

/// What a double click on a title bar does (System Settings › Desktop & Dock).
enum TitleBarDoubleClick: Equatable {
    case zoom, minimize, nothing

    /// `AppleActionOnDoubleClick`, as the system keeps it: zoom where it says nothing, or something
    /// an app has no way to do (Fill).
    init(setting: String?) {
        switch setting {
        case "Minimize": self = .minimize
        case "None": self = .nothing
        default: self = .zoom
        }
    }

    static var chosen: TitleBarDoubleClick {
        TitleBarDoubleClick(setting: UserDefaults.standard.string(forKey: "AppleActionOnDoubleClick"))
    }

    @MainActor func perform(on window: NSWindow) {
        switch self {
        case .zoom: window.performZoom(nil)
        case .minimize: window.performMiniaturize(nil)
        case .nothing: break
        }
    }
}

/// Moves the window where nothing over it takes the click, and answers a double click as a title bar
/// does: behind the top bar's controls.
struct WindowDragArea: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView {
        DragView()
    }

    func updateNSView(_ view: NSView, context: Context) {}

    final class DragView: NSView {
        /// The click comes here, wherever the window's own title bar ends.
        override var mouseDownCanMoveWindow: Bool { false }

        /// A window behind others moves without coming to the front first, as by its title bar.
        override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

        override func mouseDown(with event: NSEvent) {
            guard let window else { return }
            if event.clickCount == 2 {
                TitleBarDoubleClick.chosen.perform(on: window)
            } else {
                window.performDrag(with: event)
            }
        }
    }
}
