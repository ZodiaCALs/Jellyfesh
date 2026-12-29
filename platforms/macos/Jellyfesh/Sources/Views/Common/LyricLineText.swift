// A lyric line as one text, the same before, while and after it is sung (docs/macos.md, "Lyrics"): a
// line never changes its breaks, its width or its height when it becomes the current one. The line's
// own text gives its size in every state. While its words are sung it is drawn by two copies of that
// text over it, one in the sung ink and one in the unsung ink, each cut to its own part: the inks are
// one colour at several strengths, so every point is drawn once. Where the words stand comes from the
// text as SwiftUI laid it out (`Text.LayoutKey`), never from a second layout.
//
// Only the two cuts change while a word fills, every frame and in step with its time; the text is not
// laid out again. With Gradual Change (ADR-0051) the edge of the part sung is soft: there the copies
// share each point and add up to one ink between the two. The Lyrics pane and every one-line lyrics view
// draw their line with this.

import SwiftUI

/// The words of the current line while some are still to be sung: their progress as the view was last
/// drawn, and in each frame while one of them fills.
struct LyricSweep: Equatable {
    /// The line's index in the document.
    var line: Int
    var timeline: LyricsTimeline
    /// Each word's progress, 0 (to come) to 1 (sung).
    var drawn: [Float]
    /// A word is being sung: the fill moves every frame until it ends.
    var live: Bool

    /// The sweep of line `index` at `tMs`, or nil for one that shows whole: a line without word
    /// timing, a right-to-left one, one that is not the current one, and one with every word sung.
    /// `moving` says whether playback moves and can be seen.
    init?(line: LyricsLine, index: Int, timeline: LyricsTimeline, atMs tMs: UInt32, moving: Bool) {
        guard !line.words.isEmpty, line.direction != .rightToLeft else { return nil }
        let bar = timeline.bar(atMs: tMs)
        guard bar.current, bar.line == index, bar.words.contains(where: { $0 < 1 }) else { return nil }
        self.line = index
        self.timeline = timeline
        drawn = bar.words
        live = moving && LyricsBarText.isSweeping(bar)
    }

    /// Each word's progress at `tMs`, while it moves. In the frame before the view hears that the next
    /// line has begun, this one is all sung.
    func fills(atMs tMs: UInt32) -> [Float] {
        guard live else { return drawn }
        let now = timeline.bar(atMs: tMs)
        return now.line == line ? now.words : drawn.map { _ in 1 }
    }
}

/// A line's inks as numbers, red, green, blue and alpha of each, so that they can be on their way from one to
/// another when a line becomes the current one and when it stops being it.
struct LyricInks: VectorArithmetic {
    private var values: SIMD8<Double>

    /// `ink` is the whole line's, and that of its sung part while it is swept; `unsung` that of the words still
    /// to come.
    init(ink: Color, unsung: Color) {
        func parts(_ color: Color) -> SIMD4<Double> {
            let shown = color.resolve(in: EnvironmentValues())
            return SIMD4(Double(shown.red), Double(shown.green), Double(shown.blue), Double(shown.opacity))
        }
        values = SIMD8(lowHalf: parts(ink), highHalf: parts(unsung))
    }

    private init(values: SIMD8<Double>) {
        self.values = values
    }

    var ink: Color { Self.color(values.lowHalf) }
    var unsung: Color { Self.color(values.highHalf) }

    private static func color(_ parts: SIMD4<Double>) -> Color {
        Color(.sRGB, red: parts.x, green: parts.y, blue: parts.z, opacity: parts.w)
    }

    static let zero = LyricInks(values: .zero)
    static func + (first: LyricInks, second: LyricInks) -> LyricInks { LyricInks(values: first.values + second.values) }
    static func - (first: LyricInks, second: LyricInks) -> LyricInks { LyricInks(values: first.values - second.values) }
    mutating func scale(by factor: Double) { values *= factor }
    var magnitudeSquared: Double { (values * values).sum() }
}

struct LyricLineText: View, Animatable {
    var pieces: [LyricPiece]
    var inks: LyricInks
    var sweep: LyricSweep?
    /// Rows aligned like this in the width offered; nil keeps the line in one row at its own width.
    var rows: HorizontalAlignment?
    /// How wide the edge of the part sung is, in points; 0 for a sharp one.
    var edge: CGFloat = 0

    /// Inks on their way pass through here, frame by frame, to both copies alike.
    var animatableData: LyricInks {
        get { inks }
        set { inks = newValue }
    }

    var body: some View {
        let text = Self.text(pieces)
        LyricCopy(text: text, rows: rows)
            .foregroundStyle(sweep == nil ? inks.ink : Color.clear)
            .overlay {
                if let sweep {
                    SweptLyric(copy: LyricCopy(text: text, rows: rows), sweep: sweep, sung: inks.ink,
                               unsung: inks.unsung, edge: edge)
                        .accessibilityHidden(true)
                        .transition(.identity)
                }
            }
            // The copies change places at once; only the inks take their time.
            .transaction { $0.animation = nil }
    }

    /// The pieces as one text, each marked with what it is.
    private static func text(_ pieces: [LyricPiece]) -> Text {
        pieces.reduce(Text(verbatim: "")) { text, piece in
            text + Text(verbatim: piece.text).customAttribute(LyricPieceMark(word: piece.word, timed: piece.timed))
        }
    }
}

/// Marks a piece of a lyric line in its text, so the laid-out text says where the piece stands.
private struct LyricPieceMark: TextAttribute {
    var word: Int
    var timed: Bool
}

/// The line's text as each copy of it is set, so they all break and stand alike.
private struct LyricCopy: View {
    var text: Text
    var rows: HorizontalAlignment?

    var body: some View {
        if let rows {
            text
                .multilineTextAlignment(rows == .center ? .center : .leading)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: Alignment(horizontal: rows, vertical: .center))
        } else {
            text
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
        }
    }
}

/// The two copies of a line whose words are being sung, over a third that is not seen and says where
/// the words stand.
private struct SweptLyric: View {
    var copy: LyricCopy
    var sweep: LyricSweep
    var sung: Color
    var unsung: Color
    var edge: CGFloat

    var body: some View {
        copy
            .foregroundStyle(Color.clear)
            .overlayPreferenceValue(Text.LayoutKey.self) { layouts in
                GeometryReader { proxy in
                    if let geometry = Self.geometry(of: layouts.first, in: proxy) {
                        let cut = LyricCut(geometry: geometry, sweep: sweep, sung: false, edge: edge,
                                           width: proxy.size.width)
                        if edge > 0 {
                            // Along the soft edge a point is partly in either: one over the other they would be
                            // paler than both inks, added up they are the ink between them.
                            ZStack {
                                copy
                                    .foregroundStyle(unsung)
                                    .mask { cut }
                                copy
                                    .foregroundStyle(sung)
                                    .mask { cut.ofTheSung }
                                    .blendMode(.plusLighter)
                            }
                            .compositingGroup()
                        } else {
                            ZStack {
                                copy
                                    .foregroundStyle(unsung)
                                    .mask { cut }
                                copy
                                    .foregroundStyle(sung)
                                    .mask { cut.ofTheSung }
                            }
                        }
                    } else {
                        // No layout to read: the line lights whole, as one without word timing.
                        copy.foregroundStyle(sung)
                    }
                }
            }
    }

    /// Where the line's pieces stand, in the reader's points.
    private static func geometry(of laidOut: Text.LayoutKey.AnchoredLayout?,
                                 in proxy: GeometryProxy) -> LyricSweepGeometry? {
        guard let laidOut else { return nil }
        let origin = proxy[laidOut.origin]
        var rows: [LyricSweepGeometry.Row] = []
        for line in laidOut.layout {
            var runs: [LyricSweepGeometry.Run] = []
            for run in line {
                guard let mark = run[LyricPieceMark.self] else { continue }
                let bounds = run.typographicBounds.rect
                runs.append(LyricSweepGeometry.Run(word: mark.word, timed: mark.timed, minX: origin.x + bounds.minX,
                                                   maxX: origin.x + bounds.maxX,
                                                   rightToLeft: run.layoutDirection == .rightToLeft))
            }
            let bounds = line.typographicBounds.rect
            rows.append(LyricSweepGeometry.Row(minY: origin.y + bounds.minY, maxY: origin.y + bounds.maxY, runs: runs))
        }
        return LyricSweepGeometry(rows: rows)
    }
}

/// One copy's part of a line: what has been sung, or the rest of it. Alone in its time-driven view, so
/// nothing else is made again from frame to frame.
private struct LyricCut: View {
    var geometry: LyricSweepGeometry
    var sweep: LyricSweep
    var sung: Bool
    var edge: CGFloat
    /// The copy's, in which the soft edges are placed.
    var width: CGFloat

    @Environment(PlaybackStore.self) private var playback

    var ofTheSung: LyricCut {
        var cut = self
        cut.sung = true
        return cut
    }

    var body: some View {
        TimelineView(.animation(minimumInterval: nil, paused: !sweep.live)) { _ in
            let cut = geometry.cut(sweep.fills(atMs: lyricMilliseconds(playback.positionUs())), edge: edge)
            ZStack {
                // The rest is the whole line with the other parts cut out of it (the even-odd rule).
                LyricParts(parts: sung ? cut.sung : [geometry.bounds] + cut.sung + cut.filling.map(\.rect))
                    .fill(Color.black, style: FillStyle(eoFill: true))
                ForEach(cut.filling.indices, id: \.self) { index in
                    LyricParts(parts: [cut.filling[index].rect])
                        .fill(shade(of: cut.filling[index]))
                }
            }
        }
    }

    /// From sung to still to come over a word's soft edge.
    private func shade(of word: LyricSweepGeometry.Filling) -> LinearGradient {
        LinearGradient(colors: sung ? [.black, .clear] : [.clear, .black],
                       startPoint: UnitPoint(x: word.from / max(width, 1), y: 0.5),
                       endPoint: UnitPoint(x: word.to / max(width, 1), y: 0.5))
    }
}

private struct LyricParts: Shape {
    var parts: [CGRect]

    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.addRects(parts)
        return path
    }
}
