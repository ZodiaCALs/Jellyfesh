// How what comes and goes is drawn (Movement.swift says how far and how fast): the transition of a view that is put in
// or taken out, the sections of a panel, lists that come in one after another, and the parts of a page that rise beside
// its cover. Only offsets, scales and opacity change, so nothing is laid out or blurred again on the way (ADR-0045).

import SwiftUI

extension View {
    /// At the far end of `passage`, or at its own place: each part on its own curve, so a fade is over before a spring
    /// has settled. What never changes its size says so (`grows`): a page is not drawn through a scale for nothing. `most`:
    /// how large it gets, as a spring goes past its end: the system's own controls are drawn anew for a larger size, which
    /// shows.
    func at(_ passage: Passage, away: Bool, grows: Bool = false, most: CGFloat = .infinity) -> some View {
        modifier(AtPassage(passage: passage, away: away, grows: grows, most: most))
    }

    /// This far from its place, on its way there and back as `move` says; nil: at once. SwiftUI hands a plain offset down to
    /// each text and picture in the view, and those go with whatever animation is around them, or with none.
    func shifted(_ shift: CGSize, _ move: Animation?) -> some View {
        // At once is the next frame: what changes in this one is animated with what is around it.
        animation(move ?? .linear(duration: 0.001)) { $0.modifier(Shifted(shift: shift)) }
    }
}

private struct AtPassage: ViewModifier {
    var passage: Passage
    var away: Bool
    var grows: Bool
    var most: CGFloat

    func body(content: Content) -> some View {
        moved(content)
            .animation(passage.fade) { $0.opacity(away ? passage.opacity : 1) }
    }

    @ViewBuilder private func moved(_ content: Content) -> some View {
        let shift = away ? passage.shift : .zero
        if grows {
            content
                .animation(passage.move) {
                    $0.modifier(Grown(scale: away ? passage.scale : 1, most: most, anchor: passage.anchor))
                }
                .shifted(shift, passage.move)
        } else {
            content.shifted(shift, passage.move)
        }
    }
}

/// An offset on its way.
private struct Shifted: ViewModifier, Animatable {
    var shift: CGSize

    var animatableData: AnimatablePair<CGFloat, CGFloat> {
        get { AnimatablePair(shift.width, shift.height) }
        set { shift = CGSize(width: newValue.first, height: newValue.second) }
    }

    func body(content: Content) -> some View {
        content.offset(shift)
    }
}

/// A scale on its way, up to the `most` it may be.
private struct Grown: ViewModifier, Animatable {
    var scale: CGFloat
    var most: CGFloat
    var anchor: UnitPoint

    var animatableData: CGFloat {
        get { scale }
        set { scale = newValue }
    }

    func body(content: Content) -> some View {
        content.scaleEffect(min(scale, most), anchor: anchor)
    }
}

/// A view comes and goes as a Transit says. The Transit is asked for as it comes and again as it goes: what leaves goes
/// the way that the one in its place has come, which it could not know when it was drawn last. Whatever holds the view
/// has to animate with the change (`Moves.holding`).
struct Passing: Transition {
    var grows = false
    var most: CGFloat
    var transit: () -> Transit

    init(grows: Bool = false, most: CGFloat = .infinity, _ transit: @escaping () -> Transit) {
        self.grows = grows
        self.most = most
        self.transit = transit
    }

    /// Less movement is `Movement`'s to answer: SwiftUI would put a fade of its own here while the system asks for it.
    static var properties: TransitionProperties { TransitionProperties(hasMotion: false) }

    func body(content: Content, phase: TransitionPhase) -> some View {
        let transit = transit()
        content.at(phase == .didDisappear ? transit.goes : transit.comes, away: !phase.isIdentity, grows: grows, most: most)
    }
}

/// Which of several places shows, and which way it was gone to. Kept apart from what the views observe: it is read as
/// they come and go.
final class Travel<Place: Hashable> {
    private(set) var here: Place?
    private(set) var before: Place?
    private(set) var way = Way.onward

    /// Notes that `place` shows, one of `order`. Called as the view is drawn with it; again with the same changes nothing.
    func go(to place: Place, in order: [Place]) {
        guard place != here else { return }
        before = here
        here = place
        guard let before, let old = order.firstIndex(of: before), let new = order.firstIndex(of: place) else { return }
        way = Way(from: old, to: new)
    }

    /// Whether both the place shown and the one before it are such.
    func isWithin(_ such: (Place) -> Bool) -> Bool {
        guard let here, let before else { return false }
        return such(here) && such(before)
    }
}

/// The one of a panel's sections that shows. Another comes from the side its tab is on, and the one left goes a little
/// to the other side.
struct Sections<Value: Hashable, Content: View>: View {
    var shown: Value
    /// As their tabs stand.
    var order: [Value]
    var alignment = Alignment.top
    @ViewBuilder var content: (Value) -> Content

    @Environment(\.effects) private var effects
    @State private var travel = Travel<Value>()

    var body: some View {
        let moves = effects.moves
        let travel = travel
        let _ = travel.go(to: shown, in: order)
        ZStack(alignment: alignment) {
            content(shown)
                .id(shown)
                .transition(Passing { moves.section(travel.way) })
        }
        .animation(moves.holding, value: shown)
    }
}

/// What belongs to the song playing, and changes places with the next one's (docs/ui.md, "Movement"): its artwork, or
/// the names beside it, from the side the next song lies on. Each keeps its own song while it goes.
struct SongPassing<Content: View>: View {
    var item: PlayingItem?
    /// The artwork of Now Playing, which goes further and grows; else the names, and what the player has.
    var artwork = false
    var alignment = Alignment.leading
    @ViewBuilder var content: (PlayingItem?) -> Content

    @Environment(PlaybackStore.self) private var playback
    @Environment(\.effects) private var effects

    var body: some View {
        let moves = effects.moves
        ZStack(alignment: alignment) {
            content(item)
                .id(item?.song)
                .transition(Passing(grows: artwork) { [playback] in
                    artwork ? moves.song(playback.songWay) : moves.songNames(playback.songWay)
                })
        }
        .animation(moves.holding, value: item?.song)
    }
}

// MARK: Rows that change

/// Whether a list's change is one to follow row by row: a few added, taken out or moved, and not another page of it, a
/// search's answer or another order of a long list.
enum RowChange {
    static let few = 12
    static let long = 300

    static func isSmall<ID: Hashable>(from old: [ID], to new: [ID]) -> Bool {
        guard !old.isEmpty, !new.isEmpty, max(old.count, new.count) <= long else { return false }
        return Set(old).symmetricDifference(new).count <= few
    }
}

extension View {
    /// The rows of this list glide to their new places when a few of them change (`RowChange`).
    func rowsGlide<ID: Hashable>(_ rows: [ID]) -> some View {
        modifier(RowsGlide(rows: rows))
    }

    /// What was loading takes its placeholder's place in a short fade. Both need `.transition(.opacity)`.
    func fadesIn<Loaded: Equatable>(when loaded: Loaded) -> some View {
        modifier(FadesIn(loaded: loaded))
    }

    /// The number in this text runs to its new value.
    func numberRuns<Value: Equatable>(to value: Value) -> some View {
        modifier(NumberRuns(value: value))
    }
}

private struct RowsGlide<ID: Hashable>: ViewModifier {
    var rows: [ID]
    @Environment(\.effects) private var effects
    @State private var shown = Shown()

    final class Shown {
        var rows: [ID] = []
    }

    func body(content: Content) -> some View {
        content
            .transaction(value: rows) { transaction in
                if !transaction.disablesAnimations, RowChange.isSmall(from: shown.rows, to: rows) {
                    transaction.animation = effects.moves.rows
                }
                shown.rows = rows
            }
    }
}

private struct FadesIn<Loaded: Equatable>: ViewModifier {
    var loaded: Loaded
    @Environment(\.effects) private var effects

    func body(content: Content) -> some View {
        content.animation(effects.moves.loading, value: loaded)
    }
}

private struct NumberRuns<Value: Equatable>: ViewModifier {
    var value: Value
    @Environment(\.effects) private var effects

    func body(content: Content) -> some View {
        let run = effects.moves.value
        content
            .contentTransition(run == nil ? .identity : .numericText())
            .animation(run, value: value)
    }
}

/// A bar that runs to its new value, as every other of the app: a quiet track and the accent.
struct RunningBarStyle: ProgressViewStyle {
    func makeBody(configuration: Configuration) -> some View {
        RunningBar(part: CGFloat(min(max(configuration.fractionCompleted ?? 0, 0), 1)))
    }
}

private struct RunningBar: View {
    var part: CGFloat
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects

    private static let height: CGFloat = 5

    var body: some View {
        Capsule()
            .fill(palette[Tokens.Ink.ink10])
            .overlay {
                // As long as the track, and out of it by what is still to come: nothing is laid out on the way.
                GeometryReader { track in
                    Capsule()
                        .fill(palette[Tokens.Accent.accent])
                        .offset(x: (part - 1) * track.size.width)
                        .animation(effects.moves.value, value: part)
                }
            }
            .clipShape(Capsule())
            .frame(height: Self.height)
    }
}

extension ProgressViewStyle where Self == RunningBarStyle {
    static var running: RunningBarStyle { RunningBarStyle() }
}

// MARK: Lists that come in

/// The first showing of a list: its first rows come in one after another, and never again. Rows that are made later,
/// as the list scrolls or is read again, are there at once.
@MainActor
final class ListEntrance {
    /// When the first row of it was made; nil: none was yet.
    private var began: ContinuousClock.Instant?
    private var over: Bool
    /// A placeholder stood where the list comes: it fades in there, where it doesn't come in one after another.
    var waited = false
    private let now: () -> ContinuousClock.Instant

    /// `over`: the list was shown before.
    init(over: Bool = false, now: @escaping () -> ContinuousClock.Instant = { ContinuousClock.now }) {
        self.over = over
        self.now = now
    }

    /// Whether the row that is being made comes in with the first showing. Those of one screen are made together.
    func takes() -> Bool {
        guard !over else { return false }
        guard let began else {
            began = now()
            return true
        }
        if began.duration(to: now()) > .milliseconds(150) { over = true }
        return !over
    }
}

private struct ListEntranceKey: EnvironmentKey {
    static let defaultValue: ListEntrance? = nil
}

extension EnvironmentValues {
    /// The page's first showing, for its rows and covers (`comesIn`).
    var listEntrance: ListEntrance? {
        get { self[ListEntranceKey.self] }
        set { self[ListEntranceKey.self] = newValue }
    }
}

extension View {
    /// A row or cover of a list that comes in the first time it shows, the `index`th of it.
    func comesIn(_ index: Int, covers: Bool = false) -> some View {
        modifier(ComesIn(index: index, covers: covers))
    }

    /// This stands in the place of a list that is loading (`comesIn`).
    func holdsListsPlace() -> some View {
        modifier(HoldsListsPlace())
    }

    /// The parts of a page beside a cover that flies to it, one `step` after another. `always`: whether or not a cover
    /// does, as Now Playing's.
    func rises(_ step: Int, always: Bool = false) -> some View {
        modifier(Rises(step: step, always: always))
    }
}

private struct ComesIn: ViewModifier {
    var index: Int
    var covers: Bool

    @Environment(\.effects) private var effects
    @Environment(\.listEntrance) private var entrance

    func body(content: Content) -> some View {
        let moves = effects.moves
        let fade = entrance?.waited == true ? moves.loading.map { Passage(fade: $0) } : nil
        Arriving(content: content, passage: moves.cascade(index, covers: covers) ?? fade, entrance: entrance, grows: covers)
    }
}

private struct HoldsListsPlace: ViewModifier {
    @Environment(\.listEntrance) private var entrance

    func body(content: Content) -> some View {
        content.onAppear { entrance?.waited = true }
    }
}

/// Decides once, as the row is made, whether it comes in: a row that doesn't has nothing more around it.
private struct Arriving<Content: View>: View {
    var content: Content
    var passage: Passage?
    var grows: Bool
    @State private var arrives: Bool
    @State private var here = false

    @MainActor
    init(content: Content, passage: Passage?, entrance: ListEntrance?, grows: Bool) {
        self.content = content
        self.passage = passage
        self.grows = grows
        // Asked each time the row is drawn, and heard the first time only.
        _arrives = State(initialValue: passage != nil && entrance?.takes() == true)
    }

    var body: some View {
        if arrives, let passage {
            content
                .at(passage, away: !here, grows: grows)
                .onAppear { here = true }
        } else {
            content
        }
    }
}

private struct Rises: ViewModifier {
    var step: Int
    var always: Bool

    @Environment(\.effects) private var effects
    @Environment(\.coverLands) private var coverLands
    @State private var here = false

    func body(content: Content) -> some View {
        let passage = always || coverLands ? effects.moves.stage(step) : nil
        content
            .at(passage ?? Passage(opacity: 1), away: passage != nil && !here)
            .onAppear { here = true }
    }
}
