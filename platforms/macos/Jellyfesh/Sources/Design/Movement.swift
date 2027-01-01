// How much Jellyfesh moves, and what each of its movements is (ADR-0056; docs/ui.md, "Movement"). The one place that
// says, for each row of that table, from how far something comes, from what size, and on which curve: in Lively, in
// Calm, while less movement is asked for, and with Animations off. The numbers are the tokens' (`movement`, `switching`,
// `motion`). A view asks `effects.moves` and has no number of its own. Where a movement takes more than an animation it
// is drawn beside this file: what comes and goes (Passing.swift), marks (GlidingMark.swift), covers that fly
// (CoverFlight.swift).

import SwiftUI

/// What moves, once everything that has a say is heard: `jf_tokens::Movement`, held to tests/contract/movement.json.
enum Movement: String, CaseIterable, Sendable {
    /// Springs, and lists that come in one after another.
    case lively
    /// Short, soft movements on Misty's curves.
    case calm
    /// Less movement was asked for: short fades, and nothing travels.
    case fades
    /// Every change shows at once.
    case none

    /// `systemLess`: the system's Reduce Motion. `systemNone`: its animations are turned off altogether, which a Mac
    /// has no setting for. `reduceEffects`: Reduce Motion and Transparency is on.
    init(_ animations: AnimationsOption, systemLess: Bool, systemNone: Bool = false, reduceEffects: Bool) {
        switch animations {
        case .off: self = .none
        case _ where systemNone: self = .none
        case _ where systemLess || reduceEffects: self = .fades
        case .lively: self = .lively
        case .calm: self = .calm
        }
    }

    /// Whether anything travels or changes its size.
    var travels: Bool { self == .lively || self == .calm }
}

/// Which way something goes: on to what comes after it in a list, a row of tabs or the queue, or back.
enum Way: Equatable {
    case onward, back

    init(from old: Int, to new: Int) {
        self = new < old ? .back : .onward
    }

    var sign: CGFloat { self == .onward ? 1 : -1 }
}

/// Where something comes from or goes to, and how it gets there.
struct Passage: Equatable {
    var shift = CGSize.zero
    var scale: CGFloat = 1
    /// What it grows out of.
    var anchor = UnitPoint.center
    var opacity = 0.0
    /// On which curve it travels and grows; nil: at once.
    var move: Animation?
    /// On which it fades; nil: at once.
    var fade: Animation?
}

/// How something comes, and how it goes.
struct Transit: Equatable {
    var comes = Passage()
    var goes = Passage()

    static let atOnce = Transit()
}

/// How something gives way or rests: its size then, and how it gets there.
struct Giving: Equatable {
    var scale: CGFloat = 1
    var move: Animation?
}

/// The movements of one level.
struct Moves: Equatable {
    var movement = Movement.none
    /// How many times slower than they are: a test films them so.
    var slowness = 1.0

    private typealias M = Tokens.Movement
    private typealias S = Tokens.Switching

    /// What docs/ui.md has beside the tokens: how far Calm's pages and notices travel, and Now Playing as it rises and
    /// sinks; the size its menus grow from; how far the names of the next song travel, and how much later than its
    /// artwork; the size a Play button comes from, and a heart shrinks to before it goes.
    private static let calmRise: CGFloat = 8
    private static let stageRise: CGFloat = 32
    private static let stageSink: CGFloat = 24
    private static let calmPopup: CGFloat = 0.96
    private static let namesShift: CGFloat = 12
    private static let namesWait = 0.03
    private static let small: CGFloat = 0.8

    // MARK: Curves

    private func timed(_ animation: Animation) -> Animation {
        slowness == 1 ? animation : animation.speed(1 / slowness)
    }

    /// Movement's two springs: a response and a bounce, as the tokens have them.
    private var spring: Animation { timed(.spring(Self.standardSpring)) }
    private var snappy: Animation { timed(.spring(Self.snappySpring)) }
    static let standardSpring = Spring(duration: seconds(M.responseMs), bounce: M.bounce)
    static let snappySpring = Spring(duration: seconds(M.snappyResponseMs), bounce: M.snappyBounce)

    private func fluid(_ ms: Int) -> Animation { timed(Motion.fluid(ms)) }
    /// What leaves: quick, and out of the way.
    private var out: Animation { timed(Motion.exit(M.fadeOutMs)) }
    /// A fade in place of a movement (ADR-0045): never longer than dur-1.
    private func short(_ ms: Int) -> Animation { fluid(min(ms, Tokens.Motion.dur1Ms)) }

    private static func seconds(_ ms: Int) -> Double { Double(ms) / 1_000 }

    /// `value` by level; the last is for both that travel nowhere.
    private func by<Value>(lively: @autoclosure () -> Value, calm: @autoclosure () -> Value, fades: @autoclosure () -> Value,
                           none: @autoclosure () -> Value) -> Value {
        switch movement {
        case .lively: return lively()
        case .calm: return calm()
        case .fades: return fades()
        case .none: return none()
        }
    }

    /// For what holds what comes and goes: SwiftUI keeps a view that leaves only while something animates. What the
    /// view itself does is its Transit's.
    var holding: Animation? {
        by(lively: spring, calm: fluid(S.pageInMs), fades: short(S.pageInMs), none: nil)
    }

    // MARK: Places, pages and sections

    /// A place, or a page opened from a row or a name.
    func page(_ way: Way) -> Transit {
        by(lively: Transit(comes: Passage(shift: CGSize(width: 0, height: way.sign * M.pageRise), move: spring,
                                          fade: fluid(M.fadeMs)),
                           goes: Passage(fade: out)),
           // Always from below, and a little.
           calm: Transit(comes: Passage(shift: CGSize(width: 0, height: Self.calmRise), move: fluid(S.pageInMs),
                                        fade: fluid(S.pageInMs)),
                         goes: Passage(fade: out)),
           fades: Transit(comes: Passage(fade: short(S.pageInMs)), goes: Passage(fade: out)),
           none: .atOnce)
    }

    /// A page whose cover flies to its place, or back (CoverFlight): the rest of it fades.
    var pageAroundCover: Transit {
        Transit(comes: Passage(fade: page(.onward).comes.fade), goes: Passage(fade: page(.onward).goes.fade))
    }

    /// A page that another one covers, and that going back shows again: from above, unless its cover flies back to it.
    /// It goes up there once it can't be seen any more.
    func covered(flying: Bool) -> Transit {
        by(lively: Transit(comes: Passage(shift: CGSize(width: 0, height: -M.pageRise), move: flying ? nil : spring,
                                          fade: fluid(M.fadeMs)),
                           goes: Passage(shift: CGSize(width: 0, height: -M.pageRise),
                                         move: timed(.linear(duration: 0.001)).delay(Self.seconds(M.fadeOutMs) * slowness),
                                         fade: out)),
           calm: Transit(comes: Passage(fade: fluid(S.pageBackMs)), goes: Passage(fade: out)),
           fades: Transit(comes: Passage(fade: short(S.pageBackMs)), goes: Passage(fade: out)),
           none: .atOnce)
    }

    /// A section of a panel, from the side its tab is on: a settings section, a pane of Now Playing, a library place
    /// of the phone layout, a kind of result, a guide's page.
    func section(_ way: Way) -> Transit {
        by(lively: Transit(comes: Passage(shift: CGSize(width: way.sign * M.sectionShift, height: 0), move: spring,
                                          fade: fluid(M.fadeMs)),
                           goes: Passage(shift: CGSize(width: -way.sign * M.sectionShift / 2, height: 0), move: out,
                                         fade: out)),
           calm: Transit(comes: Passage(shift: CGSize(width: way.sign * M.sectionShiftCalm, height: 0),
                                        move: fluid(S.paneMs), fade: fluid(S.paneMs)),
                         goes: Passage(fade: fluid(S.paneMs))),
           fades: Transit(comes: Passage(fade: short(S.paneMs)), goes: Passage(fade: short(S.paneMs))),
           none: .atOnce)
    }

    /// The mark under the place or the tab that shows: it glides to the next one.
    var mark: Animation? { by(lively: spring, calm: fluid(S.pageInMs), fades: nil, none: nil) }

    // MARK: Lists

    /// How a list or covers come in the first time; nil where they come with their page.
    func cascade(_ index: Int, covers: Bool) -> Passage? {
        guard movement == .lively, index >= 0 else { return nil }
        let wait = Self.seconds(min(index, Int(M.cascadeRows) - 1) * M.cascadeStepMs) * slowness
        return Passage(shift: CGSize(width: 0, height: M.cascadeRise), scale: covers ? M.cascadeScale : 1,
                       move: spring.delay(wait), fade: fluid(M.fadeMs).delay(wait))
    }

    /// Rows that were added, removed, sorted or moved glide to their new places.
    var rows: Animation? { by(lively: spring, calm: fluid(S.pageInMs), fades: nil, none: nil) }

    /// A row that is new, and one that goes.
    var row: Transit {
        by(lively: Transit(comes: Passage(scale: M.cascadeScale, move: spring, fade: fluid(M.fadeMs)),
                           goes: Passage(fade: out)),
           calm: Transit(comes: Passage(scale: M.cascadeScale, move: fluid(S.pageInMs), fade: fluid(S.pageInMs)),
                         goes: Passage(fade: out)),
           fades: .atOnce, none: .atOnce)
    }

    // MARK: Under the pointer

    /// A button or a cover that is held down.
    var press: Giving {
        by(lively: Giving(scale: M.pressScale, move: snappy),
           calm: Giving(scale: M.pressScaleCalm, move: fluid(Tokens.Motion.dur0Ms)), fades: Giving(), none: Giving())
    }

    /// A cover that is pointed at or has the keyboard's focus: how far it rises, to what size it grows, and the size
    /// its Play button springs in from.
    struct Pointed: Equatable {
        var lift: CGFloat = 0
        var scale: CGFloat = 1
        var playScale: CGFloat = 1
        var move: Animation?
    }

    var cover: Pointed {
        by(lively: Pointed(lift: M.hoverLift, scale: M.hoverScale, playScale: Self.small, move: snappy),
           calm: Pointed(lift: M.hoverLiftCalm, move: fluid(Tokens.Motion.dur1Ms)),
           fades: Pointed(move: short(Tokens.Motion.dur1Ms)), none: Pointed())
    }

    /// A heart, a tick: what it grows to when it is given, and shrinks to before it is taken away, and how it goes there
    /// and comes back; nil where the two shapes only change into each other (`shapes`).
    struct Pop: Equatable {
        var given: CGFloat
        var taken: CGFloat
        var out: Animation
        var back: Animation
    }

    var pop: Pop? {
        guard movement == .lively else { return nil }
        return Pop(given: M.popScale, taken: Self.small, out: fluid(Tokens.Motion.dur0Ms), back: snappy)
    }

    /// The Play button of a cover that is pointed at.
    var playOnCover: Transit {
        let cover = cover
        let out = movement == .none ? nil : self.out
        return Transit(comes: Passage(scale: cover.playScale, move: cover.move, fade: cover.move),
                       goes: Passage(fade: out))
    }

    /// Play and Pause, Repeat and the like change into each other, and the mark of a choice slides.
    var shapes: Animation? {
        by(lively: snappy, calm: fluid(Tokens.Motion.dur1Ms), fades: short(Tokens.Motion.dur1Ms), none: nil)
    }
    /// How one symbol becomes the other on the way.
    var shapeChange: ContentTransition {
        by(lively: .symbolEffect(.replace), calm: .symbolEffect(.replace), fades: .opacity, none: .identity)
    }
    /// The mark of one of a few choices, which goes nowhere while less movement is asked for.
    var choice: Animation? { movement.travels ? shapes : nil }

    // MARK: What opens over the window

    /// A menu or popover of the app's own, out of the corner at its button.
    func popup(from anchor: UnitPoint) -> Transit {
        by(lively: Transit(comes: Passage(scale: M.sheetScale, anchor: anchor, move: spring, fade: fluid(M.fadeMs)),
                           goes: Passage(fade: out)),
           calm: Transit(comes: Passage(scale: Self.calmPopup, anchor: anchor, move: fluid(S.popupMs),
                                        fade: fluid(S.popupMs)),
                         goes: Passage(fade: out)),
           fades: Transit(comes: Passage(fade: short(S.popupMs)), goes: Passage(fade: out)),
           none: .atOnce)
    }

    /// A notice, from the edge it stands at (`edge`: −1 the top, 1 the bottom), and back there.
    func notice(edge: CGFloat) -> Transit {
        func passage(_ shift: CGFloat, _ move: Animation, _ fade: Animation) -> Passage {
            Passage(shift: CGSize(width: 0, height: edge * shift), move: move, fade: fade)
        }
        return by(lively: Transit(comes: passage(M.noticeShift, snappy, fluid(M.fadeMs)),
                                  goes: passage(M.noticeShift, out, out)),
                  calm: Transit(comes: passage(Self.calmRise, fluid(S.popupMs), fluid(S.popupMs)),
                                goes: passage(Self.calmRise, fluid(S.popupMs), fluid(S.popupMs))),
                  fades: Transit(comes: Passage(fade: short(S.popupMs)), goes: Passage(fade: out)),
                  none: .atOnce)
    }

    // MARK: Playing

    /// Now Playing over the pages. In Lively its parts come one after another (`stage`) around the artwork that grows
    /// out of the player's, and only the backdrop fades here.
    var nowPlaying: Transit {
        by(lively: Transit(comes: Passage(fade: fluid(M.fadeMs)), goes: Passage(fade: out)),
           calm: Transit(comes: Passage(shift: CGSize(width: 0, height: Self.stageRise), move: fluid(S.nowPlayingOpenMs),
                                        fade: fluid(S.nowPlayingOpenMs)),
                         goes: Passage(shift: CGSize(width: 0, height: Self.stageSink),
                                       move: timed(Motion.exit(S.nowPlayingCloseMs)),
                                       fade: timed(Motion.exit(S.nowPlayingCloseMs)))),
           fades: Transit(comes: Passage(fade: short(S.nowPlayingOpenMs)), goes: Passage(fade: short(S.nowPlayingCloseMs))),
           none: .atOnce)
    }

    /// The parts beside a cover that flew to its place, `step` after one another; nil where all of it comes at once.
    func stage(_ step: Int) -> Passage? {
        guard movement == .lively else { return nil }
        let wait = Self.seconds(step * M.stageStepMs) * slowness
        return Passage(shift: CGSize(width: 0, height: M.stageRise), move: spring.delay(wait),
                       fade: fluid(M.fadeMs).delay(wait))
    }

    /// A cover on its way from where it was to the page that opens, and back; nil where it doesn't fly.
    var flight: Animation? { movement == .lively ? spring : nil }

    /// The next song's artwork from the right and the last one's to the left, or the other way.
    func song(_ way: Way) -> Transit {
        by(lively: besides(way, M.songShift, scale: M.songScale, wait: 0),
           calm: crossfade(Tokens.Motion.dur3Ms), fades: crossfade(Tokens.Motion.dur1Ms), none: .atOnce)
    }

    /// Its names, a moment later and less far; the cover and the names of the player.
    func songNames(_ way: Way) -> Transit {
        by(lively: besides(way, Self.namesShift, scale: 1, wait: Self.namesWait),
           calm: crossfade(Tokens.Motion.dur3Ms), fades: crossfade(Tokens.Motion.dur1Ms), none: .atOnce)
    }

    private func besides(_ way: Way, _ shift: CGFloat, scale: CGFloat, wait: Double) -> Transit {
        Transit(comes: Passage(shift: CGSize(width: way.sign * shift, height: 0), scale: scale,
                               move: spring.delay(wait * slowness), fade: fluid(M.fadeMs).delay(wait * slowness)),
                goes: Passage(shift: CGSize(width: -way.sign * shift, height: 0), scale: scale, move: spring, fade: out))
    }

    private func crossfade(_ ms: Int) -> Transit {
        Transit(comes: Passage(fade: fluid(ms)), goes: Passage(fade: fluid(ms)))
    }

    /// The artwork rests a little smaller while the music is paused.
    var paused: Giving {
        by(lively: Giving(scale: NowPlayingMotion.artworkPausedScale, move: spring),
           calm: Giving(scale: NowPlayingMotion.artworkPausedScale, move: fluid(Tokens.Motion.dur3Ms)),
           fades: Giving(), none: Giving())
    }

    /// The player, when the first song starts and when the queue ends: from below the window's edge, which is `depth`
    /// under its top.
    func player(depth: CGFloat) -> Transit {
        func passage(_ shift: CGFloat, _ move: Animation, opacity: Double = 0, fade: Animation? = nil) -> Passage {
            Passage(shift: CGSize(width: 0, height: shift), opacity: opacity, move: move, fade: fade)
        }
        return by(lively: Transit(comes: passage(depth, spring, opacity: 1), goes: passage(depth, spring, opacity: 1)),
                  calm: Transit(comes: passage(Self.calmRise, fluid(S.popupMs), fade: fluid(S.popupMs)),
                                goes: passage(Self.calmRise, fluid(S.popupMs), fade: fluid(S.popupMs))),
                  fades: Transit(comes: Passage(fade: short(S.popupMs)), goes: Passage(fade: out)),
                  none: .atOnce)
    }

    /// The mini player and Desktop Lyrics where they stand (Platform/WindowEntrance.swift): from what size they grow, on
    /// the standard spring (its response in seconds), and how many seconds they fade in.
    struct Entrance: Equatable {
        var scale: CGFloat = 1
        var spring = 0.0
        var bounce = 0.0
        var fade: Double
    }

    var window: Entrance {
        by(lively: Entrance(scale: M.songScale, spring: Self.seconds(M.responseMs) * slowness, bounce: M.bounce,
                            fade: Self.seconds(M.fadeMs) * slowness),
           calm: Entrance(fade: Self.seconds(S.popupMs) * slowness),
           fades: Entrance(fade: Self.seconds(Tokens.Motion.dur1Ms) * slowness), none: Entrance(fade: 0))
    }

    /// The lyrics' lines on their way to the next one. In Lively each of those after it sets out a moment later than the
    /// one over it, so many of them as can be seen; the others with it.
    func lines(_ after: Int) -> Animation? {
        let wait = Self.seconds(NowPlayingMotion.staggerMs * min(max(after, 0), NowPlayingMotion.maxStaggeredLines))
        return by(lively: spring.delay(wait * slowness), calm: fluid(Tokens.Motion.dur3Ms), fades: nil, none: nil)
    }

    /// A lyric line's colours, and its words on their way down, when it becomes the current one and when it stops being
    /// it: slowly with Gradual Change.
    func inks(gradual: Bool) -> Animation? {
        let change = gradual ? Tokens.Lyrics.changeGradualMs : Tokens.Motion.dur2Ms
        return by(lively: fluid(change), calm: fluid(change), fades: short(change), none: nil)
    }

    // MARK: The rest

    /// A number, a bar or a ring runs to its new value.
    var value: Animation? { movement.travels ? fluid(Tokens.Motion.dur2Ms) : nil }

    /// What was loading takes its placeholder's place.
    var loading: Animation? { movement == .none ? nil : fluid(M.fadeMs) }

    /// The colours of another theme or accent; the backdrop of the next song.
    var colours: Animation? {
        by(lively: fluid(Tokens.Motion.dur4Ms), calm: fluid(Tokens.Motion.dur4Ms), fades: short(Tokens.Motion.dur4Ms),
           none: nil)
    }
    /// The same for light and dark, which a whole window changes to at once (Platform/WindowCrossfade.swift): in
    /// seconds; nil: without a fade.
    var appearance: Double? {
        guard movement != .none else { return nil }
        return Self.seconds(movement.travels ? Tokens.Motion.dur4Ms : Tokens.Motion.dur1Ms) * slowness
    }

    /// The mini player's buttons, which show while it is pointed at (ADR-0049).
    var miniControls: Animation? {
        movement == .none ? nil : fluid(movement.travels ? Tokens.MiniWindow.controlsMs : Tokens.Motion.dur1Ms)
    }

    /// A button's or a row's fill under the pointer, the thumb of a slider: as they were before (Misty's hover).
    var hover: Animation? { movement.travels ? fluid(Tokens.Motion.dur1Ms) : nil }
}
