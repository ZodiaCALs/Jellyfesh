// Covers that fly (docs/ui.md, "Movement"): in Lively a cover grows out of the card it was chosen at into the page's own
// and goes back there, and the player's artwork does so into Now Playing's. The cover on its way is drawn over both
// pages at its larger size, and only moved and scaled; the two it flies between aren't drawn meanwhile. Where a cover
// is in the window is asked when it is to fly and not before, so a list of covers costs no more than it did.

import AppKit
import SwiftUI

/// A cover that another can grow out of, or go back to: how it is drawn there, and where in the window that is.
@MainActor
@Observable
final class CoverPort {
    /// Its cover is on its way.
    fileprivate(set) var away = false
    /// The page that was opened here is shown: the way back leads here.
    fileprivate(set) var awaited = false
    /// The views that have its place, the one made last at the end: SwiftUI makes some that it never shows, to see what
    /// fits, and a cover that gives way to the next song's has its own until it has gone.
    @ObservationIgnored private var views: [Weakly] = []

    private struct Weakly {
        weak var view: NSView?
    }

    /// What is drawn there.
    @ObservationIgnored fileprivate var cover: ArtworkSource?
    @ObservationIgnored fileprivate var radius: CGFloat = 0
    @ObservationIgnored fileprivate var elevation: Shadow?
    /// Drawn at this much of its size, around its middle: a scale is no part of a view's place.
    @ObservationIgnored fileprivate var scale: CGFloat = 1

    /// A view has its place from now on.
    fileprivate func stands(at view: NSView) {
        guard views.last?.view !== view else { return }
        views.removeAll { $0.view == nil || $0.view === view }
        views.append(Weakly(view: view))
    }

    /// The one of them that is in a window.
    private var view: NSView? { views.last { $0.view?.window != nil }?.view }

    /// Its place is in a window, seen or not.
    fileprivate var isInWindow: Bool { view != nil }

    /// Where it is, in a view's own places; nil when it is not in the window, or less than half of it can be seen.
    fileprivate func frame(in field: NSView) -> CGRect? {
        guard let view, view.window === field.window, view.bounds.width > 0 else { return nil }
        let shown = view.visibleRect
        guard shown.width * shown.height >= view.bounds.width * view.bounds.height / 2 else { return nil }
        let frame = view.convert(view.bounds, to: field)
        return frame.insetBy(dx: frame.width * (1 - scale) / 2, dy: frame.height * (1 - scale) / 2)
    }
}

extension View {
    /// This cover is `port`, and isn't drawn while the port's cover flies. `known`: its place may be asked for, which
    /// takes a view of its own; a card has it while it is pointed at, and while its page is open. `placed` hears when
    /// it has been laid out.
    func coverPort(_ port: CoverPort, cover: ArtworkSource?, radius: CGFloat, elevation: Shadow?, scale: CGFloat = 1,
                   known: Bool = true, placed: (() -> Void)? = nil) -> some View {
        opacity(port.away ? 0 : 1)
            .background {
                if known || port.awaited {
                    CoverPlace(port: port, cover: cover, radius: radius, elevation: elevation, scale: scale,
                               placed: placed)
                        .accessibilityHidden(true)
                }
            }
    }
}

private struct CoverPlace: NSViewRepresentable {
    var port: CoverPort
    var cover: ArtworkSource?
    var radius: CGFloat
    var elevation: Shadow?
    var scale: CGFloat
    var placed: (() -> Void)?

    func makeNSView(context: Context) -> PlaceView { PlaceView() }

    func updateNSView(_ view: PlaceView, context: Context) {
        view.placed = placed
        port.stands(at: view)
        port.cover = cover
        port.radius = radius
        port.elevation = elevation
        port.scale = scale
    }

    /// Nothing to see or click: it has the cover's place.
    final class PlaceView: NSView {
        var placed: (() -> Void)?
        override var isFlipped: Bool { true }

        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func layout() {
            super.layout()
            guard window != nil, bounds.width > 0, let placed else { return }
            // Not while the views are being laid out.
            DispatchQueue.main.async(execute: placed)
        }
    }
}

/// The cover that flies over one part of the window: over the pages, or over Now Playing.
@MainActor
@Observable
final class CoverFlights {
    /// One end of the way.
    struct End: Equatable {
        var frame: CGRect
        var radius: CGFloat
        var elevation: Shadow?
    }

    struct Flight: Equatable {
        var id: Int
        var cover: ArtworkSource?
        /// The card, or the player.
        var near: End
        /// The page's own cover; the same as the other end until the page has laid it out.
        var far: End
        /// 0 at the near end, 1 at the far one.
        var progress: CGFloat = 0
    }

    private(set) var flight: Flight?
    /// The page it flies to or from, by how deep that lies (1: the first over a place).
    private(set) var level: Int?

    /// What moves (RootView says so).
    @ObservationIgnored var moves = Moves()
    /// The view it is drawn in.
    @ObservationIgnored fileprivate weak var field: NSView?
    @ObservationIgnored private var near: CoverPort?
    @ObservationIgnored private var far: CoverPort?

    /// Where a page that is open was opened from, and its own cover.
    private struct Opened {
        var near: CoverPort
        var end: End
        /// The field's size then: in a window of another size the card is somewhere else.
        var size: CGSize
        weak var far: CoverPort?
    }

    @ObservationIgnored private var opened: [Int: Opened] = [:]
    /// The page is still to say where its cover is.
    @ObservationIgnored private var waiting = false
    /// Counts the ways gone, so that only the last one's end counts.
    @ObservationIgnored private var ways = 0

    /// How long that is waited for, in seconds: a page may have no cover.
    private static let patience = 0.4

    /// Whether the page `level` deep has its cover on the way: the rest of it only fades.
    func flies(to level: Int) -> Bool { flight != nil && self.level == level }

    /// The cover at `port` was chosen, and its page opens `level` deep. Where it can't fly the page comes as any other.
    func depart(from port: CoverPort?, to level: Int) {
        let turns = flight != nil && port != nil && near === port
        if !turns { forget(from: level) }
        guard moves.flight != nil, let port, let field, let frame = port.frame(in: field) else { return }
        let end = End(frame: frame, radius: port.radius, elevation: port.elevation)
        opened[level] = Opened(near: port, end: end, size: field.bounds.size)
        port.awaited = true
        ways += 1
        if !turns {
            land()
            flight = Flight(id: ways, cover: port.cover, near: end, far: end)
            near = port
            port.away = true
        }
        self.level = level
        waiting = true
        let way = ways
        Task { [weak self, moves] in
            try? await Task.sleep(for: .seconds(Self.patience * moves.slowness))
            guard let self, self.ways == way, self.waiting else { return }
            self.land()
        }
    }

    /// The page `level` deep has laid out its cover.
    func arrive(at port: CoverPort, level: Int) {
        opened[level]?.far = port
        guard waiting, flies(to: level), let field, let frame = port.frame(in: field) else { return }
        waiting = false
        far = port
        port.away = true
        flight?.far = End(frame: frame, radius: port.radius, elevation: port.elevation)
        fly(to: 1)
    }

    /// The page `level` deep closes: its cover goes back to where it was chosen, if both can be seen.
    func goBack(from level: Int) {
        guard moves.flight != nil, let open = opened[level], let field else { return forget(from: level) }
        if flies(to: level) {
            // Still on its way: it turns round where it is.
            opened[level] = nil
            open.near.awaited = false
            waiting = false
            return fly(to: 0)
        }
        guard let port = open.far, let from = port.frame(in: field) else { return forget(from: level) }
        var end = open.end
        if open.near.isInWindow {
            guard let to = open.near.frame(in: field) else { return forget(from: level) }
            end.frame = to
        } else if open.size != field.bounds.size {
            return forget(from: level)
        }
        forget(from: level)
        land()
        flight = Flight(id: ways + 1, cover: port.cover, near: end,
                        far: End(frame: from, radius: port.radius, elevation: port.elevation), progress: 1)
        self.level = level
        (near, far) = (open.near, port)
        open.near.away = true
        port.away = true
        fly(to: 0)
    }

    /// The pages from `level` on are gone, or never had a cover: nothing goes back.
    func forget(from level: Int) {
        for (key, open) in opened where key >= level {
            open.near.awaited = false
            opened[key] = nil
        }
        if let flying = self.level, flying >= level { land() }
    }

    private func fly(to end: CGFloat) {
        ways += 1
        let way = ways
        guard let animation = moves.flight else { return land() }
        withAnimation(animation, completionCriteria: .removed) {
            flight?.progress = end
        } completion: { [weak self] in
            guard let self, self.ways == way else { return }
            self.land()
        }
    }

    /// It is there, or called off: the covers are drawn at their places again.
    private func land() {
        flight = nil
        level = nil
        waiting = false
        near?.away = false
        far?.away = false
        (near, far) = (nil, nil)
    }
}

/// Draws the cover that flies, over the view this is an overlay of.
struct FlyingCover: View {
    var flights: CoverFlights

    var body: some View {
        ZStack(alignment: .topLeading) {
            FlightField(flights: flights)
            if let flight = flights.flight {
                CoverOnItsWay(progress: flight.progress, cover: flight.cover, near: flight.near, far: flight.far)
                    .id(flight.id)
                    .transition(.identity)
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

private struct CoverOnItsWay: View, Animatable {
    /// A spring passes its end a little.
    var progress: CGFloat
    var cover: ArtworkSource?
    var near: CoverFlights.End
    var far: CoverFlights.End

    @Environment(\.look) private var look

    var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    var body: some View {
        let side = far.frame.width
        let small = near.frame.width / max(side, 1)
        let part = min(max(progress, 0), 1)
        // The corners of the small cover, drawn at the large one's size.
        let radius = between(look.radius(near.radius) / max(small, 0.01), look.radius(far.radius), part)
        ArtworkView(source: cover, size: side, cornerRadius: 0)
            .clipShape(RoundedRectangle(cornerRadius: radius, style: .continuous))
            .background {
                shadow(near, opacity: 1 - part)
                shadow(far, opacity: part)
            }
            .scaleEffect(between(small, 1, progress))
            .position(x: between(near.frame.midX, far.frame.midX, progress),
                      y: between(near.frame.midY, far.frame.midY, progress))
    }

    @ViewBuilder private func shadow(_ end: CoverFlights.End, opacity: CGFloat) -> some View {
        if let elevation = end.elevation {
            ShapeShadow(shape: RoundedRectangle(cornerRadius: look.radius(far.radius), style: .continuous),
                        shadow: elevation)
                .opacity(opacity)
        }
    }

    private func between(_ a: CGFloat, _ b: CGFloat, _ part: CGFloat) -> CGFloat { a + (b - a) * part }
}

/// The view whose places the covers' are told in.
private struct FlightField: NSViewRepresentable {
    var flights: CoverFlights

    func makeNSView(context: Context) -> FieldView { FieldView() }

    func updateNSView(_ view: FieldView, context: Context) {
        flights.field = view
    }

    final class FieldView: NSView {
        override var isFlipped: Bool { true }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
    }
}

// MARK: The page a cover flies to

private struct CoverLandsKey: EnvironmentKey {
    static let defaultValue = false
}

private struct PageLevelKey: EnvironmentKey {
    static let defaultValue = 0
}

extension EnvironmentValues {
    /// The page was opened at a cover that is on its way to it.
    var coverLands: Bool {
        get { self[CoverLandsKey.self] }
        set { self[CoverLandsKey.self] = newValue }
    }

    /// How deep the page lies over its place (0: the place itself).
    var pageLevel: Int {
        get { self[PageLevelKey.self] }
        set { self[PageLevelKey.self] = newValue }
    }
}

extension View {
    /// The page's own cover: one that was chosen elsewhere flies here, and back from here.
    func pageCover(_ cover: ArtworkSource?, radius: CGFloat, elevation: Shadow?, scale: CGFloat = 1,
                   of flights: CoverFlights) -> some View {
        modifier(PageCover(cover: cover, radius: radius, elevation: elevation, scale: scale, flights: flights))
    }
}

private struct PageCover: ViewModifier {
    var cover: ArtworkSource?
    var radius: CGFloat
    var elevation: Shadow?
    var scale: CGFloat
    var flights: CoverFlights

    @Environment(\.coverLands) private var coverLands
    @Environment(\.pageLevel) private var level
    @State private var port = CoverPort()

    func body(content: Content) -> some View {
        content
            .coverPort(port, cover: cover, radius: radius, elevation: elevation, scale: scale) { [flights, level, port] in
                flights.arrive(at: port, level: level)
            }
            // Until it has come.
            .opacity(coverLands ? 0 : 1)
    }
}
