// The mini player's window (ADR-0026 §4, ADR-0049), built as Desktop Lyrics' is: a small borderless
// panel that does not make Jellyfesh the active app, on every Space and beside full-screen apps, at the
// floating level while Keep on Top is on (a normal window otherwise). It is as large as the core says
// (`MiniWindowSpec`), is moved by its background and keeps its place between launches; it first opens at
// the top right of the screen. Its edge is dragged for any other size. Its glass is the system's
// behind-window material with the Veil tint, in the window's outline. What it shows is MiniPlayerView;
// when it shows is MiniPlayerStore's.
//
// With Jellyfesh Pro it hides at the screen's edge: dropped at the left, right or top one it stays there,
// slides out of sight once the pointer has left it, and a small tab, a panel of its own, brings it back.
// Where it shows, hides and leaves its tab is the core's (`MiniWindowGeometry.dock`), when it does is
// EdgeHiding's.

import AppKit
import SwiftUI

@MainActor
final class MiniPlayerWindow: NSObject, MiniPlayerHost {
    /// The name its frame is kept under in the defaults.
    nonisolated static let frameName = "Mini Player"
    /// How far the pointer moves before a press on the window's background is a drag.
    private static let slop: CGFloat = 3

    private unowned let player: MiniPlayerStore
    private let content: () -> AnyView
    private let tabContent: () -> AnyView
    private let menu: () -> NSMenu
    /// How much moves. It fades instead of sliding while less movement is asked for.
    private let movement: () -> Moves
    /// Nil keeps no place (tests).
    private let placeName: String?

    /// The computer's displays, the one with the menu bar first, and where the pointer is: of their own in
    /// tests.
    var displays: () -> [DisplayArea] = {
        NSScreen.screens.map { DisplayArea(frame: $0.frame, visibleFrame: $0.visibleFrame) }
    }
    var pointer: () -> CGPoint = { NSEvent.mouseLocation }

    private(set) var panel: MiniPanel?
    private(set) var tab: MiniPanel?
    private var keepOnTop = true
    /// Where the window is kept at an edge, and whether it is hidden there.
    private(set) var dock: MiniWindowDock?
    private(set) var hiding = EdgeHiding() {
        didSet { if hiding != oldValue { schedule() } }
    }
    private var due: EdgeHiding.Due?
    private var waiting: Task<Void, Never>?
    /// The last slide or fade: one that starts takes the window over from the one before.
    private var moves = 0
    private var drag: Drag?

    /// A press on the background or the edge: where the pointer and the window were.
    private struct Drag {
        var from: CGPoint
        var frame: CGRect
        /// The edge that is dragged; nil moves the window.
        var edge: MiniWindowEdge?
        var began = false
    }

    /// `content` makes the window's view the first time it shows, `tab` its tab's and `menu` its menu each time.
    init(player: MiniPlayerStore, content: @escaping () -> AnyView, tab: @escaping () -> AnyView,
         menu: @escaping () -> NSMenu, movement: @escaping () -> Moves,
         placeName: String? = MiniPlayerWindow.frameName) {
        self.player = player
        self.placeName = placeName
        self.content = content
        self.tabContent = tab
        self.menu = menu
        self.movement = movement
        super.init()
    }

    // MARK: Showing it

    func show() {
        let panel = self.panel ?? makePanel()
        self.panel = panel
        applyLevel()
        panel.setFrame(placed(panel.frame), display: true)
        WindowEntrance.open(panel, movement())
        dockAgain(.opened)
    }

    func hide() {
        waiting?.cancel()
        waiting = nil
        moves += 1
        drag = nil
        tab?.orderOut(nil)
        if hiding.hidden, let dock {
            // The next time it opens where it shows.
            panel?.setFrame(dock.shown, display: false)
        }
        panel?.orderOut(nil)
        hiding = EdgeHiding()
    }

    func setKeepOnTop(_ keepOnTop: Bool) {
        self.keepOnTop = keepOnTop
        applyLevel()
    }

    func setWindow(_ window: MiniWindowSpec) {
        guard let panel, let frame = shownFrame else { return }
        let resized = MiniWindowGeometry.resized(frame, to: window.size, displays: displays())
        if !hiding.hidden {
            panel.setFrame(resized, display: true)
        }
        // A closed one only has its place for the next time.
        if player.shown { dockAgain(.changed, from: resized) }
        keepPlace()
        followOutline()
    }

    func pointerChanged() {
        hiding.pointed = hiding.hidden ? player.tabPointed : player.pointed
    }

    func comeBack() {
        guard hiding.hidden else { return }
        // It stays until the pointer or the keyboard has been in it: VoiceOver can press the tab too.
        hiding.put(docked: hiding.docked, anew: true)
        take(.show)
    }

    private func applyLevel() {
        for panel in [panel, tab].compactMap({ $0 }) {
            panel.isFloatingPanel = keepOnTop
            panel.level = keepOnTop ? .floating : .normal
        }
    }

    private func makePanel() -> MiniPanel {
        let panel = MiniPanel(host: self, content: content())
        panel.title = String(localized: "Mini Player")
        panel.rim.outline = { [unowned player] in player.window }
        // Back where the person left it, whatever its size was then.
        let kept = placeName.map { panel.setFrameUsingName($0, force: true) } ?? false
        if !kept {
            panel.setFrame(firstPlace(), display: false)
        }
        let center = NotificationCenter.default
        for name in [NSWindow.didBecomeKeyNotification, NSWindow.didResignKeyNotification] {
            center.addObserver(self, selector: #selector(keyChanged(_:)), name: name, object: panel)
        }
        center.addObserver(self, selector: #selector(displaysChanged(_:)),
                           name: NSApplication.didChangeScreenParametersNotification, object: nil)
        return panel
    }

    // MARK: Its place

    /// Where the window shows, or would if it were not hidden.
    private var shownFrame: CGRect? {
        hiding.hidden ? dock?.shown : panel?.frame
    }

    private func firstPlace() -> CGRect {
        let main = NSScreen.main.map { DisplayArea(frame: $0.frame, visibleFrame: $0.visibleFrame) }
        guard let display = displays().first(where: { $0 == main }) ?? displays().first else {
            return CGRect(origin: .zero, size: player.window.size)
        }
        return MiniWindowGeometry.firstPlace(player.window.size, on: display)
    }

    /// `frame` at the window's size, or the first place when its display is gone.
    private func placed(_ frame: CGRect) -> CGRect {
        let displays = self.displays()
        guard displays.contains(where: { $0.frame.intersects(frame) }) else { return firstPlace() }
        guard frame.size != player.window.size else { return frame }
        return MiniWindowGeometry.resized(frame, to: player.window.size, displays: displays)
    }

    /// The place it opens at the next time: where it shows, never where it is hidden.
    private func keepPlace() {
        guard let panel, let placeName, !hiding.hidden else { return }
        panel.saveFrame(usingName: placeName)
    }

    @objc private func displaysChanged(_ notification: Notification) {
        guard let panel, player.shown, let frame = shownFrame else { return }
        let place = placed(frame)
        if !hiding.hidden, panel.frame != place { panel.setFrame(place, display: true) }
        dockAgain(.displays, from: place)
    }

    /// The system draws the window's shadow around what it shows, and is told when the outline changes.
    private func followOutline() {
        // Once the views have drawn it.
        Task { [weak self] in
            self?.panel?.invalidateShadow()
        }
    }

    // MARK: Moving it and dragging its edge

    /// The background was pressed, or the edge.
    func press(_ edge: MiniWindowEdge? = nil) {
        guard let frame = shownFrame, !hiding.hidden else { return }
        drag = Drag(from: pointer(), frame: frame, edge: edge)
    }

    func dragged() {
        guard var drag, let panel else { return }
        let point = pointer()
        let moved = CGSize(width: point.x - drag.from.x, height: point.y - drag.from.y)
        if !drag.began {
            guard drag.edge != nil || hypot(moved.width, moved.height) >= Self.slop else { return }
            drag.began = true
            hiding.dragged = true
        }
        self.drag = drag
        if let edge = drag.edge {
            let square = player.window.limits.square
            let size = player.drag(to: edge.size(from: drag.frame.size, moved: moved, square: square)).size
            panel.setFrame(edge.frame(from: drag.frame, size: size), display: true)
            followOutline()
        } else {
            var origin = CGPoint(x: drag.frame.minX + moved.width, y: drag.frame.minY + moved.height)
            // Not under the menu bar, where it could not be taken hold of again.
            if let display = displays().first(where: { $0.frame.contains(point) }) {
                origin.y = min(origin.y, display.visibleFrame.maxY - drag.frame.height)
            }
            panel.setFrameOrigin(origin)
        }
    }

    func released() {
        guard let drag else { return }
        self.drag = nil
        guard drag.began else { return }
        player.endDrag()
        hiding.dragged = false
        dockAgain(.moved)
        keepPlace()
    }

    /// A double click on the Cover layout's picture.
    func openApp() {
        drag = nil
        player.openApp?()
    }

    // MARK: Its menu and the keyboard

    /// Its menu, at a click of the other button or from VoiceOver. It stays where it is while it is open.
    func showMenu(for event: NSEvent, in view: NSView) {
        hiding.menuOpen = true
        NSMenu.popUpContextMenu(menu(), with: event, for: view)
        hiding.menuOpen = false
    }

    func showMenu() {
        guard let view = panel?.contentView else { return }
        hiding.menuOpen = true
        menu().popUp(positioning: nil, at: NSPoint(x: view.bounds.midX, y: view.bounds.midY), in: view)
        hiding.menuOpen = false
    }

    func closeFromKeyboard() {
        player.close()
    }

    /// The keyboard is in the window: it was brought there with keyboard navigation on, which alone
    /// reaches its buttons.
    @objc private func keyChanged(_ notification: Notification) {
        let focused = panel?.isKeyWindow == true && NSApplication.shared.isFullKeyboardAccessEnabled
        player.focus(focused)
        hiding.focused = focused
    }

    // MARK: Hiding at the screen's edge

    /// Why its place is looked at again.
    private enum Occasion {
        /// It opens.
        case opened
        /// The person let go of it.
        case moved
        /// It has another layout or size, or hides at an edge from now on.
        case changed
        /// A display came, went or changed.
        case displays
    }

    /// Whether the window hides at an edge where it is now (or at `frame`).
    private func dockAgain(_ occasion: Occasion, from frame: CGRect? = nil) {
        guard let panel, let place = frame ?? shownFrame else { return }
        let next = player.window.hideAtEdge ? MiniWindowGeometry.dock(place, displays: displays()) : nil
        // At an edge where the person did not put it, it is seen first.
        let anew: Bool
        switch occasion {
        case .opened: anew = true
        case .moved: anew = false
        case .changed: anew = !hiding.hidden && next?.edge != dock?.edge
        case .displays: anew = next?.shown != dock?.shown
        }
        dock = next
        if let next {
            if hiding.hidden {
                panel.setFrame(next.hidden, display: false)
                tab?.setFrame(next.tab, display: true)
            } else if panel.frame != next.shown {
                panel.setFrame(next.shown, display: true)
            }
        } else if hiding.hidden {
            // It comes back where it was.
            panel.setFrame(place, display: false)
        }
        hiding.put(docked: next != nil, anew: anew)
    }

    /// Takes the next step once everything has stayed as it is for long enough.
    private func schedule() {
        let next = hiding.due
        guard next != due else { return }
        wait(for: next)
    }

    private func wait(for next: EdgeHiding.Due?) {
        due = next
        waiting?.cancel()
        waiting = nil
        guard let next else { return }
        waiting = Task { [weak self] in
            if next.afterMs > 0 {
                try? await Task.sleep(for: .milliseconds(next.afterMs))
            }
            guard !Task.isCancelled else { return }
            self?.take(next.step)
        }
    }

    private func take(_ step: EdgeHiding.Step) {
        guard let panel, player.shown else { return }
        switch step {
        case .hide:
            guard let dock else { return }
            // Between the window and the edge, or on a window that came to it, the pointer is with it still.
            if dock.shown.union(dock.tab).contains(pointer()) {
                wait(for: hiding.due)
                return
            }
            hiding.take(.hide)
            move(panel, to: dock.hidden, out: true) { [weak self] in self?.showTab() }
        case .show:
            tab?.orderOut(nil)
            player.pointTab(false)
            hiding.take(.show)
            move(panel, to: dock?.shown ?? placed(panel.frame), out: false) { [weak self] in self?.keepPlace() }
        }
    }

    /// Slides the window past the edge or back, or fades it where it is while less movement is asked for.
    private func move(_ panel: MiniPanel, to place: CGRect, out: Bool, then: @escaping @MainActor () -> Void = {}) {
        moves += 1
        let move = moves
        let moving = movement()
        let still = !moving.movement.travels
        let shown = out ? panel.frame : place
        if still {
            panel.setFrame(shown, display: true)
            if !out { panel.alphaValue = 0 }
        }
        if !out { panel.orderFrontRegardless() }
        NSAnimationContext.runAnimationGroup({ context in
            let curve = out ? Tokens.Motion.easeExit : Tokens.Motion.easeFluid
            context.timingFunction = CAMediaTimingFunction(controlPoints: Float(curve.x1), Float(curve.y1),
                                                           Float(curve.x2), Float(curve.y2))
            if still {
                context.duration = moving.window.fade
                panel.animator().alphaValue = out ? 0 : 1
            } else {
                context.duration = Double(out ? Tokens.MiniWindow.slideOutMs : Tokens.MiniWindow.slideInMs) / 1_000
                panel.animator().setFrame(place, display: true)
            }
        }, completionHandler: { [weak self] in
            // Called on the main thread.
            MainActor.assumeIsolated {
                // Another move took the window over, or it was closed.
                guard let self, self.moves == move else { return }
                if out {
                    panel.orderOut(nil)
                    panel.setFrame(place, display: false)
                }
                panel.alphaValue = 1
                then()
            }
        })
    }

    private func showTab() {
        guard hiding.hidden, player.shown, let dock else { return }
        // A new one each time: the last one was hidden under the pointer, and may still think it is there.
        let tab = MiniPanel(host: self, content: tabContent())
        tab.title = String(localized: "Show Mini Player")
        self.tab = tab
        applyLevel()
        tab.setFrame(dock.tab, display: true)
        tab.orderFrontRegardless()
        // A pointer that came there before the tab, and rests, is on it too.
        if dock.tab.contains(pointer()) { player.pointTab(true) }
    }
}

/// A panel of the mini player's: the window itself, or its tab at the screen's edge.
@MainActor
final class MiniPanel: NSPanel {
    private weak var host: MiniPlayerWindow?
    let rim: MiniWindowRim

    init(host: MiniPlayerWindow, content: AnyView) {
        self.host = host
        rim = MiniWindowRim(frame: .zero)
        super.init(contentRect: CGRect(x: 0, y: 0, width: 100, height: 100), styleMask: [.borderless, .nonactivatingPanel],
                   backing: .buffered, defer: true)
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .participatesInCycle]
        // Panels hide when their app is not active unless told otherwise.
        hidesOnDeactivate = false
        // Moved by its background, which says when it is let go (MiniWindowGround).
        isMovable = false
        // A click presses a button and leaves the keyboard where it is; the window cycle (⌘`) brings it here.
        becomesKeyOnlyIfNeeded = true
        isReleasedWhenClosed = false
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        let holder = NSView(frame: CGRect(x: 0, y: 0, width: 100, height: 100))
        let view = MiniHostingView(rootView: content)
        // The window's size is the core's, never the content's.
        view.sizingOptions = []
        for part in [view, rim] {
            part.frame = holder.bounds
            part.autoresizingMask = [.width, .height]
            holder.addSubview(part)
        }
        rim.host = host
        contentView = holder
    }

    override var canBecomeKey: Bool { true }

    /// Wherever it is put: past the screen's edge too.
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }

    /// The window's own menu, wherever on it the other button is pressed (or Control with the first).
    override func sendEvent(_ event: NSEvent) {
        let control = event.type == .leftMouseDown && event.modifierFlags.contains(.control)
        if event.type == .rightMouseDown || control, let contentView {
            host?.showMenu(for: event, in: contentView)
            return
        }
        super.sendEvent(event)
    }

    /// Esc closes it while it has the keyboard, and so does ⌘W.
    override func cancelOperation(_ sender: Any?) {
        host?.closeFromKeyboard()
    }

    override func performClose(_ sender: Any?) {
        host?.closeFromKeyboard()
    }

    /// The background was pressed, dragged or let go (MiniWindowGround), or the edge (MiniWindowRim).
    func press(_ edge: MiniWindowEdge? = nil) { host?.press(edge) }
    func dragged() { host?.dragged() }
    func released() { host?.released() }
    func openApp() { host?.openApp() }
}

/// The view of one of the mini player's panels: the first click on a button presses it.
private final class MiniHostingView: NSHostingView<AnyView> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override var mouseDownCanMoveWindow: Bool { false }
    override var needsPanelToBecomeKey: Bool { false }
}

/// Moves the mini player where nothing over it takes the click; in the Cover layout, whose picture is all
/// of the window, a double click opens Jellyfesh.
struct MiniWindowGround: NSViewRepresentable {
    var opensApp = false

    func makeNSView(context: Context) -> GroundView {
        GroundView()
    }

    func updateNSView(_ view: GroundView, context: Context) {
        view.opensApp = opensApp
    }

    final class GroundView: NSView {
        var opensApp = false

        override var mouseDownCanMoveWindow: Bool { false }
        override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

        override func mouseDown(with event: NSEvent) {
            guard let panel = window as? MiniPanel else { return }
            if opensApp, event.clickCount == 2 {
                panel.openApp()
            } else {
                panel.press()
            }
        }

        override func mouseDragged(with event: NSEvent) {
            (window as? MiniPanel)?.dragged()
        }

        override func mouseUp(with event: NSEvent) {
            (window as? MiniPanel)?.released()
        }
    }
}

/// The window's outline, a few points deep, over everything in it: dragged, it changes the window's size.
/// The tab has none.
@MainActor
final class MiniWindowRim: NSView {
    weak var host: MiniPlayerWindow?
    /// The window's size and corner radius; nil on the tab.
    var outline: (() -> MiniWindowSpec)?
    private var pointed: MiniWindowEdge?

    override var mouseDownCanMoveWindow: Bool { false }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    func edge(at point: CGPoint) -> MiniWindowEdge? {
        guard let window = outline?() else { return nil }
        return MiniWindowEdge.at(point, in: bounds.size, radius: window.corner)
    }

    /// Only the outline takes the pointer; the rest goes to what is under it.
    override func hitTest(_ point: NSPoint) -> NSView? {
        edge(at: convert(point, from: superview)) == nil ? nil : self
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        guard trackingAreas.isEmpty else { return }
        // In the visible rect, so it follows the window's size by itself.
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeAlways,
                                                              .inVisibleRect], owner: self, userInfo: nil))
    }

    override func mouseMoved(with event: NSEvent) {
        let edge = edge(at: convert(event.locationInWindow, from: nil))
        if let edge {
            Self.cursor(for: edge).set()
        } else if pointed != nil {
            NSCursor.arrow.set()
        }
        pointed = edge
    }

    override func mouseExited(with event: NSEvent) {
        if pointed != nil { NSCursor.arrow.set() }
        pointed = nil
    }

    override func mouseDown(with event: NSEvent) {
        host?.press(edge(at: convert(event.locationInWindow, from: nil)))
    }

    override func mouseDragged(with event: NSEvent) {
        host?.dragged()
    }

    override func mouseUp(with event: NSEvent) {
        host?.released()
    }

    /// The system's cursor for a window's side or corner; before macOS 15 it has none for a corner.
    private static func cursor(for edge: MiniWindowEdge) -> NSCursor {
        if #available(macOS 15.0, *) {
            let position: NSCursor.FrameResizePosition
            switch (edge.horizontal, edge.vertical) {
            case (-1, 1): position = .topLeft
            case (1, 1): position = .topRight
            case (-1, -1): position = .bottomLeft
            case (1, -1): position = .bottomRight
            case (-1, _): position = .left
            case (1, _): position = .right
            case (_, 1): position = .top
            default: position = .bottom
            }
            return NSCursor.frameResize(position: position, directions: .all)
        }
        return edge.horizontal == 0 ? .resizeUpDown : .resizeLeftRight
    }
}

/// The system's behind-window material (it follows the window's appearance and Reduce
/// Transparency), rounded with a mask so the blur itself has the corners.
struct BehindWindowMaterial: NSViewRepresentable {
    var cornerRadius: CGFloat

    func makeNSView(context: Context) -> NSVisualEffectView {
        let view = NSVisualEffectView()
        view.material = .popover
        view.blendingMode = .behindWindow
        view.state = .active
        view.maskImage = Self.mask(radius: cornerRadius)
        context.coordinator.radius = cornerRadius
        return view
    }

    func updateNSView(_ view: NSVisualEffectView, context: Context) {
        // A new mask makes the material draw itself again: only when the corners change, not on
        // every update of the window's view (a hover, a new song).
        guard context.coordinator.radius != cornerRadius else { return }
        context.coordinator.radius = cornerRadius
        view.maskImage = Self.mask(radius: cornerRadius)
    }

    func makeCoordinator() -> Coordinator {
        Coordinator()
    }

    /// The corner radius the mask was made for.
    final class Coordinator {
        var radius: CGFloat?
    }

    /// A stretchable rounded rectangle.
    static func mask(radius: CGFloat) -> NSImage {
        let side = 2 * radius + 1
        let image = NSImage(size: NSSize(width: side, height: side), flipped: false) { rect in
            NSColor.black.setFill()
            NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius).fill()
            return true
        }
        image.capInsets = NSEdgeInsets(top: radius, left: radius, bottom: radius, right: radius)
        image.resizingMode = .stretch
        return image
    }
}
