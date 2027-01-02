// Lyrics (docs/lyrics-model.md, "Display behaviour"; docs/design-controls.md, "v0.0.4"): one size
// for every line, scaled by the Lyrics size setting and aligned to the start or the centre. The
// current line is ink-90; the others are ink-50 (sung ones ink-30), at the same size and crisp: no
// glow, blur or scale (ADR-0038); on a wide stage lines are 40 pt bold at line height 1.18
// (`lyrics.line`). A line is set as one text in every state, so it never breaks anew when it is
// sung (LyricLineText.swift). In word-timed lyrics each word fills over its own duration, as the
// core's timing helper says (`LyricsTimeline.bar`, shared with the lyrics bar), in the look's
// highlight and weight. Between two lines the line just sung stays the current one; it dims only in
// a long pause, and an instrumental the lyrics mark shows as dots, as the core says
// (`LyricsTimeline.place`; docs/lyrics-model.md, "The current line"). The view wakes only when a
// line or word changes (LyricsSchedule) and draws per frame only while a word is being sung, which goes
// up as it begins and comes down with its line (ADR-0059). The lines glide until the current one stands at
// 38 % of the panel, in Lively each further down a moment after the one over it (Movement.swift); the
// person's own scrolling pauses that for 4 s. A click on a timed line plays from it
// and brings the lines back to it. Under reduced motion they are there at once, and the whole line lights
// when it begins. While a remote session plays, no lyrics show:
// the service plays its own track. AI Lyrics (LyricsMaking.swift) offers Create Synced Lyrics with
// no lyrics and Time These Lyrics under plain ones, shows a job's stage over the pane, and credits
// made lyrics under their last line.

import AppKit
import SwiftUI

struct LyricsPanel: View {
    @Environment(PlaybackStore.self) private var playback
    @Environment(LyricsStore.self) private var lyrics
    @Environment(SettingsStore.self) private var settings
    @Environment(AiLyricsStore.self) private var aiLyrics

    var body: some View {
        let uid = playback.nowPlaying?.uid
        let shown = settings.current
        let look = LyricsLook(scale: CGFloat(shown.lyricsScale),
                              centred: shown.lyricsAlign == .center, gradual: shown.lyricsGradual)
        if playback.isRemote {
            // The service plays its own track: no lyrics are drawn against it (ADR-0010, ADR-0018).
            ContentUnavailableView {
                Label("No Lyrics", systemImage: "quote.bubble")
            } description: {
                Text(RemoteText.lyricsHidden(service: playback.remoteService))
            }
        } else if let document = lyrics.document(for: uid), !document.lines.isEmpty {
            if let timeline = lyrics.timeline(for: uid) {
                SyncedLyrics(document: document, timeline: timeline, translation: shown.showTranslation,
                             romanization: shown.showRomanization, look: look, madeBy: lyrics.madeBy(for: uid))
                    .overlay(alignment: .bottom) {
                        // Make Again's job, over the lyrics it replaces.
                        if AiLyricsText.step(job: aiLyrics.job(forEntry: uid), state: aiLyrics.state).isJob {
                            LyricsMakingActions(jobsOnly: true)
                                .environment(\.buttonGround, .surface)
                                .padding(Tokens.Space.s4)
                                .glass(.veil, in: RoundedRectangle(cornerRadius: Tokens.Radius.rXl, style: .continuous))
                                .padding(.bottom, Tokens.Space.s4)
                        }
                    }
            } else {
                UnsyncedLyrics(document: document, translation: shown.showTranslation,
                               romanization: shown.showRomanization, look: look)
            }
        } else if uid == nil || lyrics.isKnown(for: uid) {
            EmptyState(title: "No Lyrics", symbol: "quote.bubble",
                       message: "Jellyfesh shows lyrics from a .lrc, .ttml or .vtt file next to the song, or from its tags.") {
                LyricsMakingActions()
            }
        } else {
            LyricsOnTheirWay()
                .id(uid)
        }
    }
}

/// Before the core has said what lyrics a song has: nothing, as they mostly come at once, and a quiet spinner once
/// they take longer (a busy source).
private struct LyricsOnTheirWay: View {
    @State private var takesLong = false

    var body: some View {
        ZStack {
            if takesLong {
                ProgressView()
                    .controlSize(.small)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task {
            try? await Task.sleep(for: .seconds(1))
            takesLong = !Task.isCancelled
        }
    }
}

/// The Lyrics size and alignment settings.
private struct LyricsLook: Equatable {
    /// Lyrics Size: line, translation and romanization sizes ×.
    var scale: CGFloat
    /// Lines centred instead of at the start edge.
    var centred: Bool
    /// Gradual Change (ADR-0051 §4).
    var gradual: Bool

    func size(_ role: Typography) -> CGFloat { (role.size * scale).rounded() }

    /// How much of the pane the lines fade over at its top and at its bottom, a share of its height.
    var fade: Double { gradual ? Tokens.Lyrics.fadeGradual : Tokens.Lyrics.fade }
}

/// Timed lyrics that follow playback.
private struct SyncedLyrics: View {
    var document: LyricsDocument
    var timeline: LyricsTimeline
    var translation: Bool
    var romanization: Bool
    var look: LyricsLook
    /// The engine that made these lyrics, when AI Lyrics did.
    var madeBy: String?

    @Environment(PlaybackStore.self) private var playback
    @Environment(SettingsStore.self) private var settings
    @Environment(\.effects) private var effects

    var body: some View {
        TimelineView(LyricsSchedule(timeline, of: playback, settings: settings.current, effects: effects)) { _ in
            LyricsColumn(document: document, timeline: timeline, tMs: lyricMilliseconds(playback.positionUs()),
                         words: WordStyle(settings.current, movement: effects.movement), translation: translation,
                         romanization: romanization, look: look, madeBy: madeBy)
        }
    }
}

/// The lines in a column that keeps the current one at 38 % of its height. Each line has a height of its own over it
/// (`LyricsGlide`), so that they can set out for the next line one after another; the person's wheel moves them all
/// together, and after 4 s they go back to the line being sung.
private struct LyricsColumn: View {
    var document: LyricsDocument
    var timeline: LyricsTimeline
    /// The time the lines are drawn at.
    var tMs: UInt32
    var words: WordStyle
    var translation: Bool
    var romanization: Bool
    var look: LyricsLook
    var madeBy: String?

    @Environment(PlaybackStore.self) private var playback
    @Environment(\.effects) private var effects
    @Environment(\.look) private var style
    @State private var pane = CGSize.zero
    /// Each line's height, by its place in the document, once it has been laid out.
    @State private var heights: [Int: CGFloat] = [:]
    /// Where the person moved the column to; nil while it follows.
    @State private var moved: CGFloat?
    /// Counts the person's moves: the last one is waited after.
    @State private var moves = 0
    @State private var followed = Followed()
    @FocusState private var focused: Int?

    /// How long the column stays where the person moved it, in seconds.
    private static let pause = 4.0

    var body: some View {
        // The Lyrics Size setting and the look's text scale.
        let size = (LyricsLayout.lineSize(forWidth: pane.width) * look.scale * style.textScale).rounded()
        let place = timeline.place(atMs: tMs)
        let glide = LyricsGlide(heights: heights, gap: Tokens.Lyrics.lineGap, pane: pane.height,
                                anchor: Tokens.Lyrics.anchorPosition)
        let line = timeline.scrollLine(at: place)
        let _ = followed.go(to: line.map(timeline.row(of:)))
        let top = moved ?? glide.top(following: line)
        let step = Step(line: moved == nil ? line : nil, moves: moves)
        VStack(alignment: look.centred ? .center : .leading, spacing: Tokens.Lyrics.lineGap) {
            ForEach(Array(document.lines.enumerated()), id: \.offset) { index, text in
                // A line that only says where the one before it ends is not shown.
                if timeline.kind(of: index) != .end {
                    LyricLineView(
                        line: text,
                        index: index,
                        dots: timeline.kind(of: index) == .dots,
                        aux: LyricsLayout.auxLines(in: document, for: text, translation: translation,
                                                   romanization: romanization),
                        role: LyricsLayout.role(of: index, at: place),
                        words: wordsToDraw(of: text, at: index, current: place.line),
                        fontSize: size,
                        look: look,
                        language: document.language,
                        onJump: { jump(to: text) }
                    )
                    .equatable()
                    .focused($focused, equals: index)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { heights[index] = $0 }
                    // Out of sight it takes no click: the lines reach past the pane, over what is beside it.
                    .allowsHitTesting(glide.shows(index, from: top))
                    // It goes as one: each text in it would else move by itself, and the line sung, whose two drawings change
                    // places at once, not at all.
                    .geometryGroup()
                    .offset(y: top)
                    .animation(glides(index, from: line), value: step)
                }
            }
            if let madeBy {
                MadeByLine(engine: madeBy)
                    .offset(y: top)
                    .animation(effects.moves.lines(0), value: step)
            }
        }
        .padding(.horizontal, LyricLineView.outset.width)
        .frame(maxWidth: .infinity, alignment: look.centred ? .center : .leading)
        .fixedSize(horizontal: false, vertical: true)
        .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity, alignment: .top)
        // Before the lines have been laid out there is no telling where they belong.
        .opacity(heights.isEmpty ? 0 : 1)
        .mask {
            // Lines fade towards the panel's edges instead of being cut.
            LinearGradient(stops: [
                .init(color: .clear, location: 0),
                .init(color: .black, location: look.fade),
                .init(color: .black, location: 1 - look.fade),
                .init(color: .clear, location: 1),
            ], startPoint: .top, endPoint: .bottom)
        }
        .modifier(WheelReader { by in move(by: by, glide: glide, from: top) })
        // Room beside the lines for the fill under the one pointed at; the lines keep their place.
        .padding(.horizontal, -LyricLineView.outset.width)
        .onGeometryChange(for: CGSize.self) { $0.size } action: { pane = $0 }
        .onChange(of: focused) { _, line in
            // The keyboard came to a line that can't be seen: it comes to the current one's place.
            guard let line, !glide.shows(line, from: top) else { return }
            moved = glide.held(glide.top(following: line))
            moves += 1
        }
        .task(id: moves) {
            guard moved != nil, (try? await Task.sleep(for: .seconds(Self.pause))) != nil else { return }
            moved = nil
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Lyrics"))
    }

    /// The row that is followed, and whether the lines after it set out one after another: on the way to one of the next
    /// two. Back, or far on, they would run into each other.
    private final class Followed {
        private var row: Int?
        private(set) var apart = false

        func go(to row: Int?) {
            guard row != self.row else { return }
            apart = (1...2).contains((row ?? 0) - (self.row ?? 0))
            self.row = row
        }
    }

    /// What the lines set out for: another line to follow, or the one they left.
    private struct Step: Equatable {
        var line: Int?
        /// The person's own moves are at once: only the way back from them is not.
        var moves: Int
    }

    /// How a line goes to where it belongs when another is the current one.
    private func glides(_ index: Int, from line: Int?) -> Animation? {
        // The person's hand moves them.
        guard moved == nil else { return nil }
        let after = line.map { timeline.row(of: index) - timeline.row(of: $0) } ?? 0
        return effects.moves.lines(followed.apart ? after : 0)
    }

    private func move(by distance: CGFloat, glide: LyricsGlide, from top: CGFloat) {
        moved = glide.held(top + distance)
        moves += 1
    }

    /// A click on a timed line plays from it, and the lines follow again at once.
    private func jump(to line: LyricsLine) {
        guard let start = line.startMs else { return }
        moved = nil
        playback.play(fromUs: Int64(start) * 1_000)
    }

    /// The words of the current line, and of the one before it, which may still be on its way down.
    private func wordsToDraw(of line: LyricsLine, at index: Int, current: Int?) -> LyricWords? {
        guard let current else { return nil }
        guard index != current else {
            return LyricWords(line: line, index: index, timeline: timeline, style: words, atMs: tMs,
                              goesOn: playback.isPlaying && !playback.buffering && effects.windowVisible)
        }
        // All of it sung, whatever the time is.
        guard words.rises, abs(index - current) <= 2 else { return nil }
        return LyricWords(line: line, index: index, timeline: timeline, style: words, atMs: .max, goesOn: false)
    }
}

/// Hears the wheel over the lyrics, which have no scroll view: how far the person moves them, the swing after a flick
/// among it.
private struct WheelReader: ViewModifier {
    var onMove: (CGFloat) -> Void
    @State private var wheel = Wheel()

    func body(content: Content) -> some View {
        let _ = wheel.tells(onMove)
        content
            .contentShape(Rectangle())
            .onHover { inside in
                if inside { wheel.listen() } else { wheel.stop() }
            }
            .onDisappear { wheel.stop() }
    }

    @MainActor
    private final class Wheel {
        private var onMove: ((CGFloat) -> Void)?
        private var monitor: Any?
        /// What one notch of a wheel without fine steps moves, in points.
        private static let notch: CGFloat = 24

        /// Who hears it: the view as it was drawn last.
        func tells(_ onMove: @escaping (CGFloat) -> Void) { self.onMove = onMove }

        func listen() {
            guard monitor == nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { [weak self] event in
                let by = event.hasPreciseScrollingDeltas ? event.scrollingDeltaY : event.scrollingDeltaY * Self.notch
                // Monitors are called on the main thread.
                MainActor.assumeIsolated {
                    if by != 0 { self?.onMove?(by) }
                }
                return event
            }
        }

        func stop() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
        }
    }
}

/// One lyric line with its translation and romanization lines. A click anywhere on a timed line plays
/// from it; pointed at, it brightens a little over a soft fill.
private struct LyricLineView: View, Equatable {
    /// How far the fill reaches past the line, which keeps its place (as the web's: 8 and 4 pt).
    static let outset = CGSize(width: Tokens.Space.s2, height: Tokens.Space.s1)

    var line: LyricsLine
    /// Its place in the document.
    var index: Int
    /// An instrumental the lyrics mark.
    var dots: Bool
    var aux: [LyricsLayout.AuxLine]
    var role: LyricLineRole
    /// Its words, where it is drawn by them (LyricLineText).
    var words: LyricWords?
    var fontSize: CGFloat
    var look: LyricsLook
    var language: String?
    /// Plays from this line. Not compared: for the same line it does the same.
    var onJump: () -> Void

    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @Environment(\.look) private var style
    @Environment(\.pointedLyric) private var pointedLyric
    @State private var hovering = false

    static func == (a: LyricLineView, b: LyricLineView) -> Bool {
        a.line == b.line && a.index == b.index && a.dots == b.dots && a.aux == b.aux && a.role == b.role
            && a.words == b.words && a.fontSize == b.fontSize && a.look == b.look && a.language == b.language
    }

    /// Only a line with a time can be played from.
    private var isTimed: Bool { line.startMs != nil }
    private var isPointedAt: Bool { isTimed && (hovering || pointedLyric == index) }

    /// Start, end or centre, for the stack, the frame and the text under the line.
    private var alignment: HorizontalAlignment {
        if look.centred { return .center }
        return line.direction == .rightToLeft ? .trailing : .leading
    }

    private var textAlignment: TextAlignment {
        if look.centred { return .center }
        return line.direction == .rightToLeft ? .trailing : .leading
    }

    /// The main line's ink: ink-90 for the current one (or the look's highlight), ink-50 to come,
    /// ink-30 sung; a step brighter while it is pointed at.
    private var lineInk: Color {
        switch role {
        case .active: return style.sungInk(palette)
        case .upcoming: return palette.ink(isPointedAt ? Tokens.Lyrics.inkUnsung : Tokens.Lyrics.inkInactive)
        case .sung: return palette[isPointedAt ? Tokens.Ink.ink50 : Tokens.Ink.ink30]
        }
    }

    /// Of the current line's words still to come, and of translation, romanization and background vocals:
    /// ink-70 while the line is the current one. In any other line they have its ink, so the words brighten
    /// from there.
    private var auxInk: Color {
        role == .active ? palette.ink(Tokens.Lyrics.inkUnsung) : lineInk
    }

    var body: some View {
        VStack(alignment: alignment, spacing: Tokens.Space.s1) {
            mainLine
            if !line.background.isEmpty {
                Text(line.background.map(LyricsBarText.wordText).joined().trimmingCharacters(in: .whitespaces))
                    .font(style.lyricsFont(size: look.size(Tokens.Lyrics.translation),
                                           weight: Font.Weight(cssWeight: Tokens.Lyrics.translation.weight)))
                    .foregroundStyle(auxInk)
                    .multilineTextAlignment(textAlignment)
            }
            // At most two, each a view with its ink of its own. In a ForEach whose texts stay the same
            // they kept the ink of the light appearance when the window turned dark.
            if let first = aux.first {
                LyricAuxLine(extra: first, ink: auxInk, look: look, alignment: textAlignment)
            }
            if aux.count > 1 {
                LyricAuxLine(extra: aux[1], ink: auxInk, look: look, alignment: textAlignment)
            }
        }
        .animation(effects.moves.inks(gradual: look.gradual), value: role)
        .frame(maxWidth: .infinity, alignment: Alignment(horizontal: alignment, vertical: .center))
        .padding(.horizontal, Self.outset.width)
        .padding(.vertical, Self.outset.height)
        .background {
            RoundedRectangle(cornerRadius: style.radius(Tokens.Radius.rMd), style: .continuous)
                .fill(palette[Tokens.Line.fill])
                .opacity(isPointedAt ? 1 : 0)
        }
        .animation(effects.moves.hover, value: isPointedAt)
        .contentShape(Rectangle())
        .contentShape(.focusEffect, RoundedRectangle(cornerRadius: style.radius(Tokens.Radius.rMd), style: .continuous))
        .onHover { hovering = $0 }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(role == .active ? .isSelected : [])
        .modifier(LyricJump(action: isTimed ? onJump : nil))
        .padding(.horizontal, -Self.outset.width)
        .padding(.vertical, -Self.outset.height)
    }

    /// The line itself, the same text at the same size in every state; only its inks change.
    private var mainLine: some View {
        let lineHeight = LyricsLayout.lineHeight(for: line.text, language: language)
        // The start edge is the right one in a right-to-left line, whose text reads from there.
        let rows: HorizontalAlignment = look.centred ? .center : .leading
        return LyricLineText(pieces: dots ? LyricPiece.dots : LyricPiece.pieces(of: line),
                             inks: LyricInks(ink: lineInk, unsung: auxInk), words: words, current: role == .active,
                             rows: rows, size: fontSize,
                             edge: look.gradual ? fontSize * CGFloat(Tokens.Lyrics.sweepEdge) : 0)
            .accessibilityLabel(dots ? Text("Instrumental") : Text(verbatim: line.text))
            .font(style.lyricsFace(size: fontSize, weight: style.lyricsWeight))
            .lineSpacing(max(0, fontSize * CGFloat(lineHeight - 1.2)))
            .environment(\.layoutDirection, line.direction == .rightToLeft ? .rightToLeft : .leftToRight)
    }
}

/// A line's romanization or translation, under it.
private struct LyricAuxLine: View {
    var extra: LyricsLayout.AuxLine
    var ink: Color
    var look: LyricsLook
    var alignment: TextAlignment
    @Environment(\.look) private var style

    var body: some View {
        let role = extra.kind == .translation ? Tokens.Lyrics.translation : Tokens.Lyrics.romanization
        // In the lyrics' own font, as the line over it.
        Text(extra.text)
            .font(style.lyricsFont(size: look.size(role), weight: Font.Weight(cssWeight: role.weight)))
            .lineSpacing(max(0, style.size(look.size(role)) * CGFloat(role.lineHeight - 1.2)))
            .foregroundStyle(ink)
            .multilineTextAlignment(alignment)
    }
}

/// A timed line plays from its start when it is clicked, wherever on it, and says so: the pointing
/// hand, and VoiceOver's action. A drag is no click. With keyboard navigation on, Tab reaches it and
/// Return or Space plays from it. A line without a time does none of it.
private struct LyricJump: ViewModifier {
    var action: (() -> Void)?

    func body(content: Content) -> some View {
        if let action {
            content
                // Measured in the window: the list may scroll on under a still pointer.
                .gesture(DragGesture(minimumDistance: 0, coordinateSpace: .global).onEnded { press in
                    if LyricsLayout.isClick(moved: press.translation) { action() }
                })
                .pointingHand()
                .focusable(interactions: .activate)
                .onKeyPress(keys: [.return, .space], phases: .down) { _ in
                    action()
                    return .handled
                }
                .accessibilityAddTraits(.isButton)
                .accessibilityAction { action() }
                .accessibilityAction(named: Text("Play from this line")) { action() }
        } else {
            content
        }
    }
}

/// The line drawn as pointed at whatever the pointer does, for pictures of one
/// (Tests/ScreenshotTests.swift).
private struct PointedLyricKey: EnvironmentKey {
    static let defaultValue: Int? = nil
}

extension EnvironmentValues {
    var pointedLyric: Int? {
        get { self[PointedLyricKey.self] }
        set { self[PointedLyricKey.self] = newValue }
    }
}

/// Lyrics without timing: static, scrollable text.
private struct UnsyncedLyrics: View {
    var document: LyricsDocument
    var translation: Bool
    var romanization: Bool
    var look: LyricsLook

    @Environment(\.palette) private var palette
    @Environment(\.look) private var style

    var body: some View {
        let alignment: HorizontalAlignment = look.centred ? .center : .leading
        ScrollView {
            VStack(alignment: alignment, spacing: Tokens.Space.s4) {
                ForEach(Array(document.lines.enumerated()), id: \.offset) { _, line in
                    VStack(alignment: alignment, spacing: Tokens.Space.s1) {
                        Text(line.text)
                            .font(style.lyricsFont(size: (22 * look.scale).rounded(), weight: .semibold))
                            .foregroundStyle(palette[Tokens.Ink.ink90])
                        ForEach(LyricsLayout.auxLines(in: document, for: line, translation: translation,
                                                      romanization: romanization), id: \.self) { extra in
                            let role = extra.kind == .translation ? Tokens.Lyrics.translation : Tokens.Lyrics.romanization
                            Text(extra.text)
                                .font(style.lyricsFont(size: look.size(role), weight: Font.Weight(cssWeight: role.weight)))
                                .foregroundStyle(palette[Tokens.Ink.ink70])
                        }
                    }
                    .multilineTextAlignment(look.centred ? .center : .leading)
                    .frame(maxWidth: .infinity, alignment: Alignment(horizontal: alignment, vertical: .center))
                }
                // Time These Lyrics, or the job timing them.
                LyricsMakingActions(timing: true)
                    .frame(maxWidth: .infinity)
                    .padding(.top, Tokens.Space.s4)
            }
            .padding(.vertical, Tokens.Space.s6)
            .textSelection(.enabled)
        }
        .clearScrollTrack()
        .scrollIndicators(.automatic)
        .accessibilityLabel(Text("Lyrics"))
    }
}
