// The lyrics bar (ADR-0022 §6, docs/core-api.md "The lyrics bar"): what the one-line lyrics bar in
// the player bar and Desktop Lyrics show at a time. A port of jf_core::lyrics_bar
// (core/jf-core/src/timing.rs), so it can run every frame while words are swept without asking
// the core; Tests/LyricsBarContractTests.swift replays tests/contract/lyrics-bar.json, which is
// recorded from the Rust original, as every app's port does.

import Foundation

/// What the lyrics bar shows at a time (`LyricsBar`).
struct LyricsBarState: Equatable, Sendable {
    /// The line to show, an index into `LyricsDocument.lines`: where the lyrics stay
    /// (`LyricsTimeline.place`), so in a pause the last line stays until the next one starts. Nil
    /// before the first line and for unsynced lyrics.
    var line: Int?
    /// The next line with words to start (before the first line, the first one).
    var next: Int?
    /// How much of each word of `line` is sung, 0 (to come) to 1 (sung). Empty for lines without
    /// word timing.
    var words: [Float]
    /// How much of `line` is over, 0–1, for lines without word timing; 1 in the pause after it.
    var lineProgress: Float
    /// Whether `line` is the current one: false once it has dimmed in a long pause.
    var current = false
    /// Whether `line` is an instrumental the lyrics mark, shown as dots.
    var dots = false

    static let empty = LyricsBarState(line: nil, next: nil, words: [], lineProgress: 0)
}

extension LyricsTimeline {
    /// The lyrics bar at `tMs`: three binary searches and one pass over the line's words.
    func bar(atMs tMs: UInt32) -> LyricsBarState {
        let starts = lineStarts
        let place = self.place(atMs: tMs)
        let next = (min(place.started, starts.count)..<starts.count).first {
            starts[$0] != .max && kind(of: $0) == .words
        }
        guard let line = place.line, line < starts.count else {
            return LyricsBarState(line: nil, next: next, words: [], lineProgress: 0)
        }

        // In a pause the line is over, however late its words are said to end.
        let over = position(atMs: tMs).line != line
        func share(_ start: UInt32, _ end: UInt32) -> Float {
            if over || tMs >= end { return 1 }
            return tMs < start ? 0 : Float(tMs - start) / Float(end - start)
        }

        let offsets = wordOffsets
        var words: [Float] = []
        if line + 1 < offsets.count {
            let from = Int(offsets[line])
            let to = min(Int(offsets[line + 1]), wordStarts.count, wordEnds.count)
            if to > from {
                words.reserveCapacity(to - from)
                for word in from..<to {
                    let start = wordStarts[word]
                    // A word of no length is sung once it starts.
                    words.append(!over && tMs < start ? 0 : share(start, max(wordEnds[word], start)))
                }
            }
        }

        let progress: Float
        if line < lineEnds.count, lineEnds[line] != .max {
            progress = share(starts[line], lineEnds[line])
        } else if let next {
            progress = share(starts[line], starts[next])
        } else {
            progress = over ? 1 : 0
        }
        return LyricsBarState(line: line, next: next, words: words, lineProgress: progress,
                              current: place.current, dots: kind(of: line) == .dots)
    }
}
