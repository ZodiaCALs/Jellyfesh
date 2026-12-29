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
// line or word changes (LyricsSchedule) and draws per frame only while a word is being sung. The
// current line scrolls to 38 % of the panel in 380 ms and the lines below follow 40 ms
// apart (the cascade); manual scrolling pauses that for 4 s. A click on a timed line plays from it
// and brings the list back to it. Under reduced motion there is no cascade and the view jumps;
// under the system's Reduce Motion there is no sweep. While a remote session plays, no lyrics show:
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
        let look = LyricsLook(scale: NowPlayingMotion.lyricsScale(shown.lyricsSize),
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
    /// `lyrics.scale-small`, 1 or `lyrics.scale-large`: line, translation and romanization sizes.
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
    @Environment(\.effects) private var effects
    @State private var userScrolledAt: Date?

    var body: some View {
        let start = playback.scheduleStart()
        TimelineView(LyricsSchedule(timeline: timeline, start: start, active: effects.windowVisible)) { context in
            LyricsScroller(
                document: document,
                timeline: timeline,
                tMs: lyricMilliseconds(playback.positionUs()),
                translation: translation,
                romanization: romanization,
                look: look,
                madeBy: madeBy,
                following: following(at: context.date),
                onUserScroll: { userScrolledAt = Date() },
                onJump: { jump(to: $0) }
            )
        }
    }

    /// Follow mode, paused for 4 s after the person scrolls.
    private func following(at date: Date) -> Bool {
        guard let scrolled = userScrolledAt else { return true }
        return date.timeIntervalSince(scrolled) > 4
    }

    /// A click on a timed line plays from it, and the list follows again at once.
    private func jump(to line: LyricsLine) {
        guard let start = line.startMs else { return }
        userScrolledAt = nil
        playback.play(fromUs: Int64(start) * 1_000)
    }
}

/// The lines in a scroll view that keeps the current one at 38 % of its height.
private struct LyricsScroller: View {
    var document: LyricsDocument
    var timeline: LyricsTimeline
    /// The time the lines are drawn at.
    var tMs: UInt32
    var translation: Bool
    var romanization: Bool
    var look: LyricsLook
    var madeBy: String?
    var following: Bool
    var onUserScroll: () -> Void
    var onJump: (LyricsLine) -> Void

    @Environment(PlaybackStore.self) private var playback
    @Environment(\.effects) private var effects
    @Environment(\.look) private var style
    @State private var width: CGFloat = 600
    @State private var height: CGFloat = 600
    @State private var cascade = LyricsCascade()

    var body: some View {
        // The Lyrics Size setting and the look's text scale.
        let size = (LyricsLayout.lineSize(forWidth: width) * look.scale * style.textScale).rounded()
        let anchor = Tokens.Lyrics.anchorPosition
        let place = timeline.place(atMs: tMs)
        let scrollLine = timeline.scrollLine(at: place)
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: look.centred ? .center : .leading, spacing: Tokens.Lyrics.lineGap) {
                    ForEach(Array(document.lines.enumerated()), id: \.offset) { index, line in
                        // A line that only says where the one before it ends is not shown.
                        if timeline.kind(of: index) != .end {
                            LyricLineView(
                                line: line,
                                index: index,
                                dots: timeline.kind(of: index) == .dots,
                                aux: LyricsLayout.auxLines(in: document, for: line, translation: translation,
                                                           romanization: romanization),
                                role: LyricsLayout.role(of: index, at: place),
                                sweep: index == place.line ? sweep(of: line, at: index) : nil,
                                fontSize: size,
                                look: look,
                                language: document.language,
                                onJump: { onJump(line) }
                            )
                            .equatable()
                            .modifier(CascadeOffset(
                                cascade: cascade,
                                delayMs: effects.animates
                                    ? NowPlayingMotion.cascadeDelayMs(index: timeline.row(of: index),
                                                                      active: cascade.row) : 0
                            ))
                            .id(index)
                        }
                    }
                    if let madeBy {
                        MadeByLine(engine: madeBy)
                    }
                }
                .padding(.top, height * anchor)
                .padding(.bottom, height * (1 - anchor))
                .padding(.horizontal, LyricLineView.outset.width)
                .frame(maxWidth: .infinity, alignment: look.centred ? .center : .leading)
            }
            .scrollIndicators(.never)
            .mask {
                // Lines fade towards the panel's edges instead of being cut.
                LinearGradient(stops: [
                    .init(color: .clear, location: 0),
                    .init(color: .black, location: look.fade),
                    .init(color: .black, location: 1 - look.fade),
                    .init(color: .clear, location: 1),
                ], startPoint: .top, endPoint: .bottom)
            }
            .modifier(UserScrollDetector(onScroll: onUserScroll))
            // Room beside the lines for the fill under the one pointed at; the lines keep their place.
            .padding(.horizontal, -LyricLineView.outset.width)
            .onChange(of: scrollLine, initial: true) { previous, line in
                guard following, let line else { return }
                if effects.animates {
                    if let previous, line > previous, timeline.row(of: line) - timeline.row(of: previous) <= 2 {
                        // The lines below follow the scroll one after another.
                        cascade = cascade.next(row: timeline.row(of: line),
                                               distance: advance(from: previous, to: line, size: size))
                    }
                    withAnimation(Motion.lyricScroll) {
                        proxy.scrollTo(line, anchor: UnitPoint(x: 0, y: anchor))
                    }
                } else {
                    proxy.scrollTo(line, anchor: UnitPoint(x: 0, y: anchor))
                }
            }
            .onChange(of: following) { _, now in
                guard now, let line = scrollLine else { return }
                withAnimation(Motion.unless(!effects.animates, Motion.lyricScroll)) {
                    proxy.scrollTo(line, anchor: UnitPoint(x: 0, y: anchor))
                }
            }
            .onChange(of: LyricsShape(width: width, height: height, size: size, look: look, translation: translation,
                                      romanization: romanization)) { _, _ in
                // Every line moved: the current one goes back to its place at once.
                guard following, let line = scrollLine else { return }
                proxy.scrollTo(line, anchor: UnitPoint(x: 0, y: anchor))
            }
        }
        .background {
            GeometryReader { geometry in
                Color.clear
                    .onAppear {
                        width = geometry.size.width
                        height = geometry.size.height
                    }
                    .onChange(of: geometry.size) { _, size in
                        width = size.width
                        height = size.height
                    }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Lyrics"))
    }

    /// About how far the lines scroll when the current line moves from `from` to `to`: the lines
    /// between, one row each with their translation and romanization, and the gaps.
    private func advance(from: Int, to: Int, size: CGFloat) -> CGFloat {
        var distance: CGFloat = 0
        for index in from..<min(to, document.lines.count) where timeline.kind(of: index) != .end {
            let line = document.lines[index]
            distance += size * CGFloat(LyricsLayout.lineHeight(for: line.text, language: document.language))
            for extra in LyricsLayout.auxLines(in: document, for: line, translation: translation,
                                               romanization: romanization) {
                let role = extra.kind == .translation ? Tokens.Lyrics.translation : Tokens.Lyrics.romanization
                distance += style.size(look.size(role)) * CGFloat(role.lineHeight) + Tokens.Space.s1
            }
            distance += Tokens.Lyrics.lineGap
        }
        return distance
    }

    /// The sweep of the current line, while words of it are still to be sung.
    private func sweep(of line: LyricsLine, at index: Int) -> LyricSweep? {
        // Under Reduce Motion the whole line lights at once.
        guard effects.sweepsLyrics else { return nil }
        return LyricSweep(line: line, index: index, timeline: timeline, atMs: tMs,
                          moving: playback.isPlaying && !playback.buffering && effects.windowVisible)
    }
}

/// What every line's place in the panel depends on.
private struct LyricsShape: Equatable {
    var width: CGFloat
    var height: CGFloat
    var size: CGFloat
    var look: LyricsLook
    var translation: Bool
    var romanization: Bool
}

/// A line change's scroll, which the lines below the new current line follow one after another.
private struct LyricsCascade: Equatable {
    var serial = 0
    /// The new current line's row among the lines on show.
    var row: Int?
    var distance: CGFloat = 0

    func next(row: Int, distance: CGFloat) -> LyricsCascade {
        LyricsCascade(serial: serial + 1, row: row, distance: distance)
    }
}

/// A line's part in the cascade: it starts `delayMs` after the scroll by lagging behind it and
/// catching up (`NowPlayingMotion.cascadeKeyframes`), on SwiftUI's keyframe animator. Lines with no
/// delay keep a fixed trigger, so nothing runs for them.
private struct CascadeOffset: ViewModifier {
    var cascade: LyricsCascade
    var delayMs: Int

    func body(content: Content) -> some View {
        let frames = NowPlayingMotion.cascadeKeyframes(distance: cascade.distance, delayMs: delayMs,
                                                       durationMs: Tokens.Motion.dur3Ms,
                                                       curve: Tokens.Motion.easeFluid)
        let k = frames.count == 5 ? frames : Array(repeating: (value: CGFloat(0), seconds: 0.001), count: 5)
        return content.keyframeAnimator(initialValue: CGFloat(0), trigger: frames.isEmpty ? -1 : cascade.serial) { view, y in
            view.offset(y: y)
        } keyframes: { _ in
            KeyframeTrack(\.self) {
                LinearKeyframe(k[0].value, duration: k[0].seconds)
                LinearKeyframe(k[1].value, duration: k[1].seconds)
                LinearKeyframe(k[2].value, duration: k[2].seconds)
                LinearKeyframe(k[3].value, duration: k[3].seconds)
                LinearKeyframe(k[4].value, duration: k[4].seconds)
            }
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
    var sweep: LyricSweep?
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
            && a.sweep == b.sweep && a.fontSize == b.fontSize && a.look == b.look && a.language == b.language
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
        case .active: return style.customized ? style.sungInk(palette) : palette.ink(Tokens.Lyrics.inkActive)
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

    /// A line's inks change when it becomes the current one and when it stops being it: over 600 ms with
    /// Gradual Change, else dur-2; under reduced motion dur-1.
    private var inkChange: Animation {
        guard effects.animates else { return Motion.shortFade }
        return Motion.fluid(look.gradual ? Tokens.Lyrics.changeGradualMs : Tokens.Motion.dur2Ms)
    }

    var body: some View {
        VStack(alignment: alignment, spacing: Tokens.Space.s1) {
            mainLine
            if !line.background.isEmpty {
                Text(line.background.map(LyricsBarText.wordText).joined().trimmingCharacters(in: .whitespaces))
                    .lookFont(size: look.size(Tokens.Lyrics.translation),
                              weight: Font.Weight(cssWeight: Tokens.Lyrics.translation.weight))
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
        .animation(inkChange, value: role)
        .frame(maxWidth: .infinity, alignment: Alignment(horizontal: alignment, vertical: .center))
        .padding(.horizontal, Self.outset.width)
        .padding(.vertical, Self.outset.height)
        .background {
            RoundedRectangle(cornerRadius: style.radius(Tokens.Radius.rMd), style: .continuous)
                .fill(palette[Tokens.Line.fill])
                .opacity(isPointedAt ? 1 : 0)
        }
        .animation(Motion.unless(effects.reduceMotion, Motion.hover), value: isPointedAt)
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
                             inks: LyricInks(ink: lineInk, unsung: auxInk), sweep: sweep, rows: rows,
                             edge: look.gradual ? fontSize * CGFloat(Tokens.Lyrics.sweepEdge) : 0)
            .accessibilityLabel(dots ? Text("Instrumental") : Text(verbatim: line.text))
            .font(style.face(size: fontSize, weight: style.lyricsWeight(token: Tokens.Lyrics.line.weight)))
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

    var body: some View {
        let role = extra.kind == .translation ? Tokens.Lyrics.translation : Tokens.Lyrics.romanization
        Text(extra.text)
            .typography(role, size: look.size(role))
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

    var body: some View {
        let alignment: HorizontalAlignment = look.centred ? .center : .leading
        ScrollView {
            VStack(alignment: alignment, spacing: Tokens.Space.s4) {
                ForEach(Array(document.lines.enumerated()), id: \.offset) { _, line in
                    VStack(alignment: alignment, spacing: Tokens.Space.s1) {
                        Text(line.text)
                            .lookFont(size: (22 * look.scale).rounded(), weight: .semibold)
                            .foregroundStyle(palette[Tokens.Ink.ink90])
                        ForEach(LyricsLayout.auxLines(in: document, for: line, translation: translation,
                                                      romanization: romanization), id: \.self) { extra in
                            let role = extra.kind == .translation ? Tokens.Lyrics.translation : Tokens.Lyrics.romanization
                            Text(extra.text)
                                .typography(role, size: look.size(role))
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

/// Pauses lyric follow mode when the person scrolls the panel with a wheel or trackpad.
private struct UserScrollDetector: ViewModifier {
    var onScroll: () -> Void
    @State private var monitor: Any?

    func body(content: Content) -> some View {
        content
            .onHover { inside in
                if inside { install() } else { remove() }
            }
            .onDisappear { remove() }
    }

    private func install() {
        guard monitor == nil else { return }
        let onScroll = self.onScroll
        monitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { event in
            // Momentum after the fingers lift is not a new scroll.
            if event.momentumPhase.isEmpty {
                onScroll()
            }
            return event
        }
    }

    private func remove() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
    }
}
