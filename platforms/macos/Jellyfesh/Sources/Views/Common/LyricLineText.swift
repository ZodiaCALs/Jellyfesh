// A lyric line as one text, the same before, while and after it is sung (docs/macos.md, "Lyrics"): a
// line never changes its breaks, its width or its height when it becomes the current one. The line's
// own text gives its size in every state. While its words are sung it is drawn by two copies of that
// text over it, one in the sung ink and one in the unsung ink, each cut to its own part: the inks are
// one colour at several strengths, so every point is drawn once. Where the words stand comes from the
// text as SwiftUI laid it out (`Text.LayoutKey`), never from a second layout.
//
// Only the two cuts change while a word fills, every frame and in step with its time; the text is not
// laid out again. The Lyrics pane and every one-line lyrics view draw their line with this.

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

struct LyricLineText: View {
    var pieces: [LyricPiece]
    /// The whole line's ink, and the ink of its sung part while it is swept.
    var ink: Color
    /// The ink of the words still to come while it is swept.
    var unsung: Color
    var sweep: LyricSweep?
    /// Rows aligned like this in the width offered; nil keeps the line in one row at its own width.
    var rows: HorizontalAlignment?

    var body: some View {
        let text = Self.text(pieces)
        LyricCopy(text: text, rows: rows)
            .foregroundStyle(sweep == nil ? ink : Color.clear)
            .overlay {
                if let sweep {
                    SweptLyric(copy: LyricCopy(text: text, rows: rows), sweep: sweep, sung: ink, unsung: unsung)
                        .accessibilityHidden(true)
                }
            }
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

    var body: some View {
        copy
            .foregroundStyle(Color.clear)
            .overlayPreferenceValue(Text.LayoutKey.self) { layouts in
                GeometryReader { proxy in
                    if let geometry = Self.geometry(of: layouts.first, in: proxy) {
                        ZStack {
                            copy
                                .foregroundStyle(unsung)
                                .mask { LyricCut(geometry: geometry, sweep: sweep, sung: false) }
                            copy
                                .foregroundStyle(sung)
                                .mask { LyricCut(geometry: geometry, sweep: sweep, sung: true) }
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

    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        TimelineView(.animation(minimumInterval: nil, paused: !sweep.live)) { _ in
            let parts = geometry.sung(sweep.fills(atMs: lyricMilliseconds(playback.positionUs())))
            // The rest is the whole line with the sung parts cut out of it (the even-odd rule).
            LyricParts(parts: sung ? parts : [geometry.bounds] + parts)
                .fill(Color.black, style: FillStyle(eoFill: true))
        }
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
