// A lyric line as one text, the same before, while and after it is sung (docs/macos.md, "Lyrics"): a
// line never changes its breaks, its width or its height when it becomes the current one. The line's
// own text gives its size in every state. The current line, and the one that was until just now, is drawn
// letter by letter over it from that text as SwiftUI laid it out (`Text.LayoutKey`), never from a second
// layout: each word in the ink it has, a little higher once it has begun, the letters of a long note one
// after another a little larger (ADR-0059). Letters are only moved and scaled as they are drawn, so nothing
// is laid out again.
//
// What stands is drawn when a word begins or ends, and only the words that are on their way every frame,
// in step with their time (LyricWords.swift). With Gradual Change (ADR-0051) the edge of the part sung is
// soft: there the two inks share each point and add up to one between them. The Lyrics pane and every
// one-line lyrics view draw their line with this.

import SwiftUI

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
    /// The line's words, while it is sung word by word; nil draws it whole.
    var words: LyricWords?
    /// The line is the current one. One that was goes back to its place with its colours.
    var current = true
    /// Rows aligned like this in the width offered; nil keeps the line in one row at its own width.
    var rows: HorizontalAlignment?
    /// The type's size.
    var size: CGFloat
    /// How wide the edge of the part sung is, in points; 0 for a sharp one.
    var edge: CGFloat = 0
    /// How much of its height a line has that is the current one no more, on the way down: `current`, as a number.
    private var up: Double

    init(pieces: [LyricPiece], inks: LyricInks, words: LyricWords? = nil, current: Bool = true,
         rows: HorizontalAlignment? = nil, size: CGFloat, edge: CGFloat = 0) {
        self.pieces = pieces
        self.inks = inks
        self.words = words
        self.current = current
        self.rows = rows
        self.size = size
        self.edge = edge
        up = current ? 1 : 0
    }

    /// Inks and the height on their way pass through here, frame by frame.
    var animatableData: AnimatablePair<LyricInks, Double> {
        get { AnimatablePair(inks, up) }
        set { (inks, up) = (newValue.first, newValue.second) }
    }

    /// The words, while the line is drawn by them.
    private var drawn: LyricWords? {
        guard let words, !words.isWhole else { return nil }
        // Only what rose has a way down; else the line is as whole at once as it was sung.
        return current || (words.style.rises && up > 0.001) ? words : nil
    }

    var body: some View {
        let text = Self.text(pieces)
        let drawn = drawn
        LyricCopy(text: text, rows: rows)
            .foregroundStyle(drawn == nil ? inks.ink : Color.clear)
            .overlay {
                if let drawn {
                    SungLine(copy: LyricCopy(text: text, rows: rows), words: drawn, sung: inks.ink, unsung: inks.unsung,
                             edge: edge, rise: size * LyricWords.riseBy * (current ? 1 : up), room: (size * 0.6).rounded(.up))
                        .accessibilityHidden(true)
                        .transition(.identity)
                }
            }
            // The two change places at once; only the inks and the height take their time.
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

/// The line drawn word by word: from two copies of it that aren't seen, one in the sung ink and one in the
/// unsung, whose letters stand where the line's do.
private struct SungLine: View {
    var copy: LyricCopy
    var words: LyricWords
    var sung: Color
    var unsung: Color
    var edge: CGFloat
    /// How far a word goes up, in points.
    var rise: CGFloat
    /// What is drawn may reach this far past the line: letters that are up, a low tail.
    var room: CGFloat

    @Environment(\.displayScale) private var displayScale

    var body: some View {
        ZStack {
            copy.foregroundStyle(sung)
            copy.foregroundStyle(unsung)
        }
        .opacity(0)
        .overlayPreferenceValue(Text.LayoutKey.self) { layouts in
            GeometryReader { proxy in
                if layouts.count == 2, let letters = LyricLetters(sung: layouts[0], unsung: layouts[1], in: proxy, scale: displayScale) {
                    SungLetters(letters: letters, words: words, edge: edge, rise: rise, room: room)
                        .padding(-room)
                } else {
                    // No layout to read: the line lights whole, as one without word timing.
                    copy.foregroundStyle(sung)
                }
            }
        }
    }
}

/// The letters of a laid-out line, by the row and the word they belong to.
private struct LyricLetters {
    struct Run {
        /// Its place among all of them.
        var place: Int
        var mark: LyricPieceMark
        var sung: Text.Layout.Run
        var unsung: Text.Layout.Run
    }

    var origin: CGPoint
    /// The rows with something in them.
    var rows: [[Run]]
    var geometry: LyricSweepGeometry

    /// Nil where the two copies aren't laid out alike, or have nothing in them. `scale`: the screen's pixels to a point.
    init?(sung: Text.LayoutKey.AnchoredLayout, unsung: Text.LayoutKey.AnchoredLayout, in proxy: GeometryProxy, scale: CGFloat) {
        guard sung.layout.count == unsung.layout.count else { return nil }
        // A text is drawn from a whole pixel, wherever its place begins (a centred one begins anywhere).
        let place = proxy[sung.origin]
        origin = CGPoint(x: (place.x * scale).rounded() / scale, y: (place.y * scale).rounded() / scale)
        var rows: [[Run]] = []
        var places: [LyricSweepGeometry.Row] = []
        var count = 0
        for (line, other) in zip(sung.layout, unsung.layout) {
            var row: [Run] = []
            var runs: [LyricSweepGeometry.Run] = []
            for (run, same) in zip(line, other) {
                guard let mark = run[LyricPieceMark.self] else { continue }
                row.append(Run(place: count, mark: mark, sung: run, unsung: same))
                count += 1
                let bounds = run.typographicBounds.rect
                runs.append(LyricSweepGeometry.Run(word: mark.word, timed: mark.timed, minX: bounds.minX, maxX: bounds.maxX,
                                                   rightToLeft: run.layoutDirection == .rightToLeft))
            }
            guard !row.isEmpty else { continue }
            rows.append(row)
            let bounds = line.typographicBounds.rect
            places.append(LyricSweepGeometry.Row(minY: bounds.minY, maxY: bounds.maxY, runs: runs))
        }
        guard let geometry = LyricSweepGeometry(rows: places) else { return nil }
        self.rows = rows
        self.geometry = geometry
    }
}

/// Draws the letters: the words that stand, when the view is drawn; those on their way, every frame.
private struct SungLetters: View {
    var letters: LyricLetters
    var words: LyricWords
    var edge: CGFloat
    var rise: CGFloat
    var room: CGFloat

    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        let still = words.words(atMs: words.drawnAtMs)
        let moving = words.underWay(atMs: words.drawnAtMs)
        ZStack {
            Canvas { context, _ in
                draw(still, in: context) { !moving.contains($0) }
            }
            if !moving.isEmpty {
                // Alone in its time-driven view, so nothing else is made again from frame to frame.
                TimelineView(.animation(minimumInterval: nil, paused: !words.goesOn)) { _ in
                    let now = words.goesOn ? words.words(atMs: lyricMilliseconds(playback.positionUs())) : still
                    Canvas { context, _ in
                        draw(now, in: context) { moving.contains($0) }
                    }
                }
            }
        }
        .allowsHitTesting(false)
    }

    /// The line's words that `belongs` names, as they stand.
    private func draw(_ states: [LyricWords.Word], in context: GraphicsContext, where belongs: (Int) -> Bool) {
        var context = context
        context.translateBy(x: room + letters.origin.x, y: room + letters.origin.y)
        for (row, runs) in letters.rows.enumerated() {
            for run in runs {
                // Text before the first word lights and goes up with it.
                let index = max(run.mark.word, 0)
                guard belongs(index), states.indices.contains(index) else { continue }
                let word = states[index]
                var place = context
                place.translateBy(x: 0, y: -rise * word.rise)
                if !run.mark.timed {
                    // Text between two words belongs to the one before it, and to the line before the first.
                    place.draw(run.mark.word < 0 || word.fill >= 1 ? run.sung : run.unsung)
                } else if word.fill >= 1 {
                    place.draw(run.sung)
                } else if word.fill <= 0 {
                    place.draw(run.unsung)
                } else {
                    fill(run, of: index, in: row, word, context: place)
                }
            }
        }
    }

    /// A word that is being sung, or its part in a row.
    private func fill(_ run: LyricLetters.Run, of index: Int, in row: Int, _ word: LyricWords.Word, context: GraphicsContext) {
        let reach = letters.geometry.reach(of: index, fill: CGFloat(word.fill), edge: edge).first { $0.row == row }
        guard let reach, let band = letters.geometry.band(ofRow: row)?.insetBy(dx: -room, dy: -room) else { return }
        if reach.isAhead || reach.isBehind {
            draw(run, sung: reach.isBehind, index, word, in: context)
            return
        }
        guard reach.from != reach.to else {
            for sung in [true, false] {
                var part = context
                let before = CGRect(x: band.minX, y: band.minY, width: reach.to - band.minX, height: band.height)
                let after = CGRect(x: reach.to, y: band.minY, width: band.maxX - reach.to, height: band.height)
                let rightToLeft = run.sung.layoutDirection == .rightToLeft
                part.clip(to: Path(sung != rightToLeft ? before : after))
                draw(run, sung: sung, index, word, in: part)
            }
            return
        }
        // Along the soft edge a point is partly in either ink: one over the other they would be paler than both, added up
        // they are the ink between them.
        context.drawLayer { whole in
            for sung in [true, false] {
                whole.blendMode = sung ? .normal : .plusLighter
                whole.drawLayer { part in
                    draw(run, sung: sung, index, word, in: part)
                    part.blendMode = .destinationIn
                    part.fill(Path(band), with: .linearGradient(Gradient(colors: sung ? [.black, .clear] : [.clear, .black]),
                                                                startPoint: CGPoint(x: reach.from, y: 0),
                                                                endPoint: CGPoint(x: reach.to, y: 0)))
                }
            }
        }
    }

    /// The run's letters in one ink; those of a long note one after another a little larger, each about the middle of its
    /// foot.
    private func draw(_ run: LyricLetters.Run, sung: Bool, _ index: Int, _ word: LyricWords.Word, in context: GraphicsContext) {
        let letters = sung ? run.sung : run.unsung
        guard let part = word.swell else {
            context.draw(letters)
            return
        }
        let (before, all) = self.letters.count(of: index, before: run)
        for (place, letter) in letters.enumerated() {
            let size = 1 + LyricWords.swellBy * LyricWords.swell(letter: before + place, of: all, at: part)
            let foot = letter.typographicBounds
            let middle = CGPoint(x: foot.rect.midX, y: foot.origin.y)
            var own = context
            own.translateBy(x: middle.x, y: middle.y)
            own.scaleBy(x: size, y: size)
            own.translateBy(x: -middle.x, y: -middle.y)
            own.draw(letter)
        }
    }
}

private extension LyricLetters {
    /// How many letters a word has in the runs before this one, and in all of them: a word may be in two fonts or rows.
    func count(of word: Int, before run: Run) -> (before: Int, all: Int) {
        let runs = rows.joined().filter { $0.mark.timed && $0.mark.word == word }
        return (runs.filter { $0.place < run.place }.reduce(0) { $0 + $1.sung.count }, runs.reduce(0) { $0 + $1.sung.count })
    }
}
