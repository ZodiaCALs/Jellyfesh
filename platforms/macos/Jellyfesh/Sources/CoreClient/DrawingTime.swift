// Drawing time without waste (docs/architecture.md §5): the app draws positions from the shared
// ports in platforms/shared/swift (DisplayClock, LyricTimeline.cursor and nextChange), compiled
// into the JellyfeshFFI module, and never asks the core per frame. These wrappers keep the
// generated types inside this folder.

import JellyfeshFFI

/// The position to draw progress and lyrics at, fed by every playback anchor.
///
/// Wraps the shared `DisplayClock` port: it never steps back while playing and slews small
/// re-anchoring corrections. A reference type so time-driven views can read it per frame without
/// SwiftUI observing it; stores signal new anchors separately. Main thread only.
final class PlaybackClock {
    private var clock = DisplayClock()
    /// The latest anchor.
    private(set) var anchor: Anchor = .zero

    init() {}

    func update(_ anchor: Anchor, nowNs: UInt64) {
        self.anchor = anchor
        clock.update(
            PlaybackAnchor(
                trackGeneration: anchor.trackGeneration,
                positionUs: anchor.positionUs,
                anchorMonoNs: anchor.anchorMonoNs,
                rate: anchor.rate,
                durationUs: anchor.durationUs
            ),
            nowNs: nowNs
        )
    }

    /// The position to draw at `nowNs`, in microseconds within the track.
    func positionUs(nowNs: UInt64) -> Int64 {
        clock.positionUs(nowNs: nowNs)
    }

    /// Where the latest anchor alone puts playback at `nowNs`, kept within the track. The drawn
    /// position slews towards it after a small correction and equals it once the slew is over.
    func anchorPositionUs(nowNs: UInt64) -> Int64 {
        guard let latest = clock.anchor else { return 0 }
        var position = latest.positionAt(nowNs)
        if let duration = latest.durationUs {
            position = min(position, max(duration, 0))
        }
        return max(position, 0)
    }

    /// True while the position moves.
    var isRunning: Bool { clock.isRunning }

    /// The anchor's rate: 1 while playing, 0 while paused, buffering or stopped.
    var rate: Float { clock.anchor?.rate ?? 0 }

    var durationUs: Int64? { anchor.durationUs }

    /// Microseconds until the drawn position reaches `targetUs` (0 when it has), nil while paused.
    func waitUntilUs(targetUs: Int64, nowNs: UInt64) -> UInt64? {
        clock.waitUntilUs(targetUs: targetUs, nowNs: nowNs)
    }
}

/// The next whole second after `positionUs`, when an m:ss label changes (shared port).
func nextSecondUs(after positionUs: Int64) -> Int64 {
    nextSecond(positionUs)
}

/// The next multiple of `stepUs` after `positionUs`, when a bar drawn in steps changes (shared
/// port); nil for a step of zero or less.
func nextStepUs(after positionUs: Int64, step stepUs: Int64) -> Int64? {
    nextStep(positionUs, step: stepUs)
}

/// Where the playhead is in the lyrics (`LyricCursor`).
struct LyricsPosition: Equatable, Sendable {
    /// Index of the active line in `LyricsDocument.lines`; nil before the first line and in gaps.
    var line: Int?
    /// Index of the current word in that line's `words`; nil before its first word.
    var word: Int?
    /// How much of the current word has been sung, 0 to 1.
    var wordProgress: Float

    static let none = LyricsPosition(line: nil, word: nil, wordProgress: 0)
}

/// What a line of timed lyrics is to the views (`LyricLineKind`).
enum LyricsLineKind: Hashable, Sendable {
    /// A line with words, or with background vocals alone.
    case words
    /// An instrumental the lyrics mark: shown as dots.
    case dots
    /// Only the end of the line before it: not shown.
    case end
}

/// Where the lyrics stay (`LyricPlace`; docs/lyrics-model.md, "The current line").
struct LyricsPlace: Equatable, Sendable {
    /// The line being sung, and in a pause the one sung last; nil before the first line.
    var line: Int?
    /// Whether it is the current line, the bright one; false once it has dimmed in a long pause.
    var current: Bool
    /// How many lines have begun by then, which tells a line after `line` that is over already (the
    /// shorter of two voices at once) from those to come.
    var started: Int

    /// Before the first line.
    static let nowhere = LyricsPlace(line: nil, current: false, started: 0)
}

/// The flat lyric lookup arrays (`LyricTimeline`) with the shared cursor port.
struct LyricsTimeline: Equatable, @unchecked Sendable {
    fileprivate let timeline: LyricTimeline
    private let kinds: [LyricsLineKind]
    private let rows: [Int]

    init(_ timeline: LyricTimeline) {
        self.timeline = timeline
        kinds = timeline.lineKinds.map(LyricsLineKind.init)
        rows = LyricsLayout.rows(of: kinds)
    }

    /// For tests and previews: the arrays as the core sends them (`u32::MAX` for none).
    init(lineStarts: [UInt32], lineEnds: [UInt32], segmentStarts: [UInt32], segmentLines: [UInt32],
         wordOffsets: [UInt32], wordStarts: [UInt32], wordEnds: [UInt32], wordHeld: [Bool] = [],
         lineKinds: [LyricsLineKind] = [], placeStarts: [UInt32] = [], placeLines: [UInt32] = [],
         placeCurrent: [Bool] = []) {
        self.init(LyricTimeline(
            lineStarts: lineStarts,
            lineEnds: lineEnds,
            segmentStarts: segmentStarts,
            segmentLines: segmentLines,
            wordOffsets: wordOffsets,
            wordStarts: wordStarts,
            wordEnds: wordEnds,
            wordHeld: wordHeld,
            lineKinds: lineKinds.map(\.ffi),
            placeStarts: placeStarts,
            placeLines: placeLines,
            placeCurrent: placeCurrent
        ))
    }

    /// The cursor at `tMs`: two binary searches, cheap enough for every frame.
    func position(atMs tMs: UInt32) -> LyricsPosition {
        let cursor = timeline.cursor(tMs)
        return LyricsPosition(line: cursor.line, word: cursor.word, wordProgress: cursor.wordProgress)
    }

    /// The next time after `tMs` the line or word changes or a word finishes; nil when nothing
    /// changes after it. The places change at these times alone.
    func nextChange(afterMs tMs: UInt32) -> UInt32? {
        timeline.nextChange(tMs)
    }

    /// Where the lyrics stay at `tMs`, in the pauses too: every lyrics view draws this line as the
    /// current one, or none when it has dimmed. Two binary searches.
    func place(atMs tMs: UInt32) -> LyricsPlace {
        let place = timeline.place(tMs)
        let last = LyricsLayout.lastStarted(lineStarts: timeline.lineStarts, atMs: tMs)
        return LyricsPlace(line: place.line, current: place.current, started: last.map { $0 + 1 } ?? 0)
    }

    /// What line `index` of `LyricsDocument.lines` is to the views.
    func kind(of index: Int) -> LyricsLineKind {
        kinds.indices.contains(index) ? kinds[index] : .words
    }

    /// The row of line `index` among the lines on show; one that is not shown has the next one's.
    func row(of index: Int) -> Int {
        rows.indices.contains(index) ? rows[index] : index
    }

    /// The line the lyrics stay at from `place`, or before the first line the one to come first, so
    /// nothing moves when it begins.
    func scrollLine(at place: LyricsPlace) -> Int? {
        place.line ?? kinds.firstIndex { $0 != .end }
    }

    /// Start of each line in `LyricsDocument.lines`, ascending.
    var lineStarts: [UInt32] { timeline.lineStarts }
    /// End of each line; `UInt32.max` when the line never ends.
    var lineEnds: [UInt32] { timeline.lineEnds }
    /// When each stretch of time with one active line, or with none, begins, ascending.
    var segmentStarts: [UInt32] { timeline.segmentStarts }
    /// The active line in each stretch; `UInt32.max` for none.
    var segmentLines: [UInt32] { timeline.segmentLines }
    /// Words of line `i` are at `wordOffsets[i]..<wordOffsets[i + 1]` in the word arrays.
    var wordOffsets: [UInt32] { timeline.wordOffsets }
    var wordStarts: [UInt32] { timeline.wordStarts }
    var wordEnds: [UInt32] { timeline.wordEnds }

    /// The places of line `index`'s words in the word arrays; none for a line without word timing.
    func words(of index: Int) -> Range<Int> {
        let offsets = timeline.wordOffsets
        guard index >= 0, index + 1 < offsets.count, offsets[index] < offsets[index + 1] else { return 0..<0 }
        return Int(offsets[index])..<min(Int(offsets[index + 1]), timeline.wordStarts.count, timeline.wordEnds.count)
    }

    /// A long note (ADR-0059), by its place in the word arrays: the word swells while it is sung.
    func isHeld(word: Int) -> Bool {
        timeline.wordHeld.indices.contains(word) && timeline.wordHeld[word]
    }
}

private extension LyricsLineKind {
    init(_ kind: LyricLineKind) {
        switch kind {
        case .words: self = .words
        case .dots: self = .dots
        case .end: self = .end
        }
    }

    var ffi: LyricLineKind {
        switch self {
        case .words: return .words
        case .dots: return .dots
        case .end: return .end
        }
    }
}

/// Milliseconds for the lyric cursor from a drawn position in microseconds.
func lyricMilliseconds(_ positionUs: Int64) -> UInt32 {
    UInt32(clamping: max(positionUs, 0) / 1_000)
}
