// Which lyric line is the current one, and what happens between two lines, where the core's cursor
// has none (docs/macos.md, "Lyrics"). Every lyrics view follows this rule: the Lyrics pane, the
// lyrics bar, the mini player's line, the Artwork layout's line and Desktop Lyrics. It is the same in
// every app.
//
// The line just sung stays the current one until the next begins, so nothing changes while a singer
// breathes. Only a long gap lets it dim, as the lines before it are:
//
// * A gap the lyrics mark as instrumental, with a timed line without text (the core keeps those), of
//   `markedGapMs` or more: its dots are the current line until the next one.
// * A gap without a mark, of `longGapMs` or more: the lyrics stay where they are, with no line lit.
//
// In a shorter gap a line without text only says when the line before it ends (many LRC files have one
// after every line), so it is not shown. After the last line the song's end closes the gap, and there
// are no dots: they say that more is coming.

import Foundation

/// What a timed line is to the lyrics views.
enum LyricLineKind: Equatable, Sendable {
    /// A line with words, or with background vocals alone.
    case words
    /// An instrumental the lyrics mark: shown as dots.
    case dots
    /// Only the end of the line before it: not shown.
    case end
}

/// Where the lyrics stay at a time.
struct LyricPlace: Equatable, Sendable {
    /// The line being sung, or in a gap the one sung last; nil before the first line.
    var line: Int?
    /// Whether `line` is the current one; false once it has dimmed in a long gap.
    var current: Bool
    /// How many lines have started by then, which tells a line after `line` that is over already (the
    /// shorter of two voices at once) from those to come.
    var started: Int

    /// Before the first line.
    static let nowhere = LyricPlace(line: nil, current: false, started: 0)

    /// How line `index` is drawn: a line that was sung stays dim, whether another is sung now or not.
    func role(of index: Int) -> LyricLineRole {
        guard let line else { return .upcoming }
        if index == line, !current { return .sung }
        let role = NowPlayingMotion.role(index: index, active: line)
        return role == .upcoming && index < started ? .sung : role
    }
}

/// The places of a song's lyrics, worked out once. Each begins at one of the timeline's own changes
/// (`LyricsTimeline.nextChange`), so a view that wakes at those needs no timer for them.
struct LyricPlaces: Equatable, Sendable {
    /// The shortest gap the lyrics mark that shows as an instrumental.
    static let markedGapMs: UInt32 = 4_000
    /// The shortest gap without a mark in which the line before it dims.
    static let longGapMs: UInt32 = 8_000

    let timeline: LyricsTimeline
    /// What each line is, by its index in `LyricsDocument.lines`.
    let kinds: [LyricLineKind]
    /// Each line's row among the lines on show; one that is not shown has the next one's.
    let rows: [Int]
    /// When each place begins, ascending, one for each of `places`.
    private let starts: [UInt32]
    private let places: [LyricPlace]

    /// The places of `lines` on `timeline`, in a song that ends at `endMs` (nil: not known).
    init(lines: [LyricsLine], timeline: LyricsTimeline, endMs: UInt32?) {
        let blank = lines.map { $0.text.isEmpty && $0.background.isEmpty }
        var kinds: [LyricLineKind] = blank.map { $0 ? .end : .words }
        var starts: [UInt32] = []
        var places: [LyricPlace] = []
        func put(_ line: Int?, current: Bool, from start: UInt32) {
            let last = LyricsLayout.lastStarted(lineStarts: timeline.lineStarts, atMs: start)
            let place = LyricPlace(line: line, current: current, started: last.map { $0 + 1 } ?? 0)
            guard places.last != place else { return }
            starts.append(start)
            places.append(place)
        }

        // The timeline's stretches, each with its line: one with words, a blank one or none.
        let from = timeline.segmentStarts
        let active = timeline.segmentLines
        let count = min(from.count, active.count)
        func owner(of stretch: Int) -> Int? {
            let index = Int(active[stretch])
            return index < lines.count ? index : nil
        }
        func sungLine(in stretch: Int) -> Int? { owner(of: stretch).flatMap { blank[$0] ? nil : $0 } }
        func length(_ start: UInt32, _ end: UInt32) -> UInt32 { end > start ? end - start : 0 }

        /// The line sung last.
        var held: Int?
        var k = 0
        while k < count {
            if let line = sungLine(in: k) {
                held = line
                put(line, current: true, from: from[k])
                k += 1
                continue
            }
            // A gap: to the next line with words, or to the end of the song.
            let gap = k
            var mark: Int?
            while k < count, sungLine(in: k) == nil {
                if mark == nil, owner(of: k) != nil { mark = k }
                k += 1
            }
            let ending = k == count
            let end = ending ? (endMs ?? .max) : from[k]
            if let mark, let dots = owner(of: mark), !ending, length(from[mark], end) >= Self.markedGapMs {
                kinds[dots] = .dots
                if gap < mark { put(held, current: held != nil, from: from[gap]) }
                put(dots, current: true, from: from[mark])
            } else {
                put(held, current: held != nil && length(from[gap], end) < Self.longGapMs, from: from[gap])
            }
        }
        var rows: [Int] = []
        var shown = 0
        for kind in kinds {
            rows.append(shown)
            if kind != .end { shown += 1 }
        }
        self.timeline = timeline
        self.kinds = kinds
        self.rows = rows
        self.starts = starts
        self.places = places
    }

    /// The place at `tMs`: a binary search.
    func place(atMs tMs: UInt32) -> LyricPlace {
        guard let index = LyricsLayout.lastStarted(lineStarts: starts, atMs: tMs) else { return .nowhere }
        return places[index]
    }

    /// The line the pane keeps at its anchor: the place's, or before the first line the one to come
    /// first, so nothing moves when it begins.
    func scrollLine(at place: LyricPlace) -> Int? {
        place.line ?? kinds.firstIndex { $0 != .end }
    }

    /// What a one-line view shows at `tMs`: the core's lyrics bar by the same rule between lines, so
    /// the line stays, all of it sung, until the next begins. `next` is the next line with words.
    func bar(atMs tMs: UInt32) -> LyricsBarState {
        let line = place(atMs: tMs).line
        let next = nextLine(after: line, atMs: tMs)
        guard let line else { return LyricsBarState(line: nil, next: next, words: [], lineProgress: 0) }
        if timeline.position(atMs: tMs).line == line {
            var bar = timeline.bar(atMs: tMs)
            bar.next = next
            return bar
        }
        // Between two lines every word of the line just sung is over.
        let offsets = timeline.wordOffsets
        let words = line + 1 < offsets.count ? Int(offsets[line + 1]) - Int(offsets[line]) : 0
        return LyricsBarState(line: line, next: next, words: Array(repeating: 1, count: max(words, 0)),
                              lineProgress: words > 0 ? 1 : 0)
    }

    /// The first line with words after `line` (or of all) that is still to begin at `tMs`.
    private func nextLine(after line: Int?, atMs tMs: UInt32) -> Int? {
        let starts = timeline.lineStarts
        let first = line.map { $0 + 1 } ?? 0
        let end = min(kinds.count, starts.count)
        guard first < end else { return nil }
        return (first..<end).first { kinds[$0] == .words && starts[$0] != .max && starts[$0] > tMs }
    }
}
