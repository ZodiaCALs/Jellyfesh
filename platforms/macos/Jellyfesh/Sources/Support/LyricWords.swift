// The words of a lyric line as they are sung (ADR-0059; docs/ui.md, "The lyrics' menu, and words one by one"): how far
// each has filled and risen at a moment, and how far a long note has come, for the one line that is drawn word by word
// (Views/Common/LyricLineText.swift). Pure, so that a view only draws it and a test can ask it at any time.

import Foundation

/// How a line's words light: what the person chose, as far as the app moves (ADR-0056).
struct WordStyle: Equatable {
    enum Light {
        /// The whole line, when it begins.
        case line
        /// A word, when it begins.
        case steps
        /// A word from its start to its end.
        case fills
    }

    var light = Light.line
    /// Words go up as they begin, and come down with their line.
    var rises = false
    /// The letters of a long note swell one after another.
    var grows = false

    init(light: Light, rises: Bool = false, grows: Bool = false) {
        self.light = light
        self.rises = rises
        self.grows = grows
    }

    init(_ settings: AppSettings, movement: Movement) {
        switch movement {
        case _ where !settings.wordByWord: self.init(light: .line)
        case .lively: self.init(light: .fills, rises: settings.wordRise, grows: settings.wordGrow)
        case .calm: self.init(light: .fills)
        case .fades: self.init(light: .line)
        case .none: self.init(light: .steps)
        }
    }
}

/// The current line's words, or those of the line that was the current one until just now.
struct LyricWords: Equatable {
    /// A word at a moment.
    struct Word: Equatable {
        /// How much of it is sung, 0 to 1.
        var fill: Float = 0
        /// How far it is up, 0 to 1.
        var rise = 0.0
        /// How far a long note has come, 0 to 1, while it is sung.
        var swell: Double?
    }

    /// The line's place in the document.
    var line: Int
    var timeline: LyricsTimeline
    var style: WordStyle
    /// When the view was drawn.
    var drawnAtMs: UInt32
    /// Playback goes on and can be seen: between two of the view's own wakes each frame reads the time.
    var goesOn: Bool

    /// Words go up by this much of the text's size, over their own length but at least so many milliseconds.
    static let riseBy = 0.06
    static let riseMs = 300.0
    /// The letters of a long note grow by this much.
    static let swellBy = 0.08

    /// Nil for a line that is drawn whole: in the style that lights the line, and without word timing or read from the
    /// right (its words' places are not in the order they are sung in).
    init?(line: LyricsLine, index: Int, timeline: LyricsTimeline, style: WordStyle, atMs: UInt32, goesOn: Bool) {
        guard style.light != .line, !line.words.isEmpty, line.direction != .rightToLeft,
              !timeline.words(of: index).isEmpty else { return nil }
        self.line = index
        self.timeline = timeline
        self.style = style
        drawnAtMs = atMs
        self.goesOn = goesOn
    }

    private var range: Range<Int> { timeline.words(of: line) }

    /// Each word at `tMs`. Once the lyrics have left the line all of it is sung, and up.
    func words(atMs tMs: UInt32) -> [Word] {
        let bar = timeline.bar(atMs: tMs)
        guard bar.line == line else {
            return range.map { _ in Word(fill: 1, rise: style.rises ? 1 : 0) }
        }
        return zip(range, bar.words).map { place, sung in
            let start = Double(timeline.wordStarts[place])
            let length = max(Double(timeline.wordEnds[place]) - start, 0)
            let since = Double(tMs) - start
            var word = Word(fill: style.light == .steps ? (since >= 0 || sung >= 1 ? 1 : 0) : sung)
            if style.rises {
                // A line that is over in a pause is up, however late its words are said to end.
                word.rise = sung >= 1 && since < 0 ? 1
                    : NowPlayingMotion.ease(Tokens.Motion.easeFluid, since / max(length, Self.riseMs))
            }
            if style.grows, sung > 0, sung < 1, timeline.isHeld(word: place) { word.swell = Double(sung) }
            return word
        }
    }

    /// The words that are on their way at `tMs`, by their place in the line: one that fills, and one that still goes up.
    func underWay(atMs tMs: UInt32) -> Set<Int> {
        guard style.light == .fills else { return [] }
        return Set(words(atMs: tMs).enumerated().filter { _, word in
            (word.fill > 0 && word.fill < 1) || (style.rises && word.rise > 0 && word.rise < 1)
        }.map(\.offset))
    }

    /// Nothing of the line stands out: all of it is sung, and it can be drawn as any other.
    var isWhole: Bool {
        !style.rises && words(atMs: drawnAtMs).allSatisfy { $0.fill >= 1 }
    }

    /// The next time after `tMs` that a short word has come up, which the timeline knows nothing of.
    static func nextRisen(after tMs: UInt32, in timeline: LyricsTimeline) -> UInt32? {
        guard let line = timeline.place(atMs: tMs).line else { return nil }
        return timeline.words(of: line).lazy
            .filter { timeline.wordEnds[$0] < timeline.wordStarts[$0].addingClamped(UInt32(riseMs)) }
            .map { timeline.wordStarts[$0].addingClamped(UInt32(riseMs)) }
            .filter { $0 > tMs }
            .min()
    }

    /// How much a letter of a long note has grown, 0 to 1, when the note has come `part` of its way: the letters go one
    /// after another, the first from its start and the last until its end, each in step with its neighbours.
    static func swell(letter: Int, of letters: Int, at part: Double) -> Double {
        let gaps = Double(max(letters - 1, 0))
        // Half of a letter's own time; the middles lie between the first's and the last's.
        let half = 1 / (2 + 0.6 * gaps)
        let middle = letters > 1 ? half + (1 - 2 * half) * Double(letter) / gaps : 0.5
        let off = (part - middle) / half
        guard abs(off) < 1 else { return 0 }
        let shape = 1 - off * off
        return shape * shape
    }
}

private extension UInt32 {
    func addingClamped(_ other: UInt32) -> UInt32 {
        let (sum, over) = addingReportingOverflow(other)
        return over ? .max : sum
    }
}
