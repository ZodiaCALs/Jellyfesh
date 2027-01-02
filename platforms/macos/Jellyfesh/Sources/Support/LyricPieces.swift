// A lyric line in pieces, and which part of a laid-out line has been sung (docs/macos.md, "Lyrics").
//
// The pieces are the line's timed words and the text between them, in order. The views set a word-timed
// line from them whether it is being sung or not, so its text is the same letters in the same places
// all the time, and only its inks change while it is sung (Views/Common/LyricLineText.swift).
//
// A line's words are not all of its text: text without a time of its own ("(ooh), yeah !" may time only
// "yeah") is in `LyricsLine.text` and in no word. It lights up once the word before it is over, and
// with the line when it comes first.

import CoreGraphics
import Foundation

struct LyricPiece: Equatable, Sendable {
    var text: String
    /// The word's index in `LyricsLine.words`; for the text between words, the word before it (-1:
    /// none).
    var word: Int
    /// Whether this is the word itself, not text after it.
    var timed: Bool

    /// An instrumental the lyrics mark, as every app draws it.
    static let dots = [LyricPiece(text: "• • •", word: -1, timed: false)]

    /// The pieces of `line`: joined, they are its text. When its words cannot be found in its text (no
    /// parser writes that), the pieces are the words, with a space where they do not join.
    static func pieces(of line: LyricsLine) -> [LyricPiece] {
        let text = Array(line.text)
        var pieces: [LyricPiece] = []
        var at = 0
        for (index, word) in line.words.enumerated() {
            let letters = Array(word.text.trimmingCharacters(in: .whitespaces))
            guard !letters.isEmpty else { continue }
            let joined = index > 0 && line.words[index - 1].joinsNext
            guard let start = find(letters, in: text, from: at, joined: joined) else { return joinedWords(line.words) }
            if start > at {
                pieces.append(LyricPiece(text: String(text[at..<start]), word: index - 1, timed: false))
            }
            at = start + letters.count
            pieces.append(LyricPiece(text: String(text[start..<at]), word: index, timed: true))
        }
        if at < text.count {
            pieces.append(LyricPiece(text: String(text[at...]), word: line.words.count - 1, timed: false))
        }
        return pieces
    }

    /// Where `word` starts in `text` from `at` on: right there when it joins the word before it, else at
    /// the start of the text or after a space.
    private static func find(_ word: [Character], in text: [Character], from at: Int, joined: Bool) -> Int? {
        var start = at
        while start + word.count <= text.count {
            let begins = joined || start == 0 || text[start - 1].isWhitespace
            if begins, text[start..<(start + word.count)].elementsEqual(word) { return start }
            if joined { return nil }
            start += 1
        }
        return nil
    }

    private static func joinedWords(_ words: [LyricsWord]) -> [LyricPiece] {
        var pieces: [LyricPiece] = []
        for (index, word) in words.enumerated() {
            pieces.append(LyricPiece(text: word.text.trimmingCharacters(in: .whitespaces), word: index, timed: true))
            if !word.joinsNext, index + 1 < words.count {
                pieces.append(LyricPiece(text: " ", word: index, timed: false))
            }
        }
        return pieces
    }
}

/// Where the pieces of a laid-out lyric line stand, and how far a word of it has been sung: plain geometry in the
/// text's own points, so the view only draws the letters by it.
struct LyricSweepGeometry: Equatable {
    /// A word that is being sung, in one of the line's rows: all sung up to `from`, nothing yet at `to`, and from the
    /// one to the other little by little. In a word that reads from its right end `from` is right of `to`. With a
    /// sharp edge they are one place.
    struct Reach: Equatable {
        var row: Int
        var from: CGFloat
        var to: CGFloat
        /// The word has not come to this row yet, or has left it.
        var isAhead = false
        var isBehind = false
    }

    /// A piece of the line in one row: a word or a part of one, or the text after one.
    struct Run: Equatable {
        var word: Int
        var timed: Bool
        var minX: CGFloat
        var maxX: CGFloat
        /// It reads, and fills, from its right end.
        var rightToLeft = false
    }

    struct Row: Equatable {
        var minY: CGFloat
        var maxY: CGFloat
        /// From left to right.
        var runs: [Run]
    }

    /// A run with the share of its word it is, 0 to 1: all of it, unless the word is broken over rows.
    private struct Part: Equatable {
        var run: Run
        var from: CGFloat
        var to: CGFloat
    }

    private struct Band: Equatable {
        var minY: CGFloat
        var maxY: CGFloat
        var parts: [Part]
    }

    private let bands: [Band]
    /// The line's bounds, with room around them for what reaches past its type's own (an italic f, a
    /// low tail).
    let bounds: CGRect

    /// Nil for a line with nothing in it.
    init?(rows laidOut: [Row]) {
        let rows = laidOut.filter { !$0.runs.isEmpty }
            .map { Row(minY: $0.minY, maxY: $0.maxY, runs: Self.merged($0.runs)) }
        guard let first = rows.first, let last = rows.last else { return nil }
        let runs = rows.flatMap(\.runs)
        let room = (first.maxY - first.minY) / 2
        let left = (runs.map(\.minX).min() ?? 0) - room
        let right = (runs.map(\.maxX).max() ?? 0) + room
        let bounds = CGRect(x: left, y: first.minY - room, width: right - left,
                            height: last.maxY - first.minY + 2 * room)

        // A word broken over two rows fills the one and then the other.
        var widths: [Int: CGFloat] = [:]
        for run in runs where run.timed { widths[run.word, default: 0] += run.maxX - run.minX }
        var done: [Int: CGFloat] = [:]
        var bands: [Band] = []
        for (index, row) in rows.enumerated() {
            var parts: [Part] = []
            for run in row.runs {
                var part = Part(run: run, from: 0, to: 1)
                if run.timed, let width = widths[run.word], width > 0 {
                    let from = done[run.word, default: 0]
                    let to = from + run.maxX - run.minX
                    done[run.word] = to
                    part.from = from / width
                    part.to = to / width
                }
                parts.append(part)
            }
            // Two rows meet halfway between them, so nothing of the type is cut off or drawn twice.
            let top = index == 0 ? bounds.minY : (rows[index - 1].maxY + row.minY) / 2
            let bottom = index + 1 == rows.count ? bounds.maxY : (row.maxY + rows[index + 1].minY) / 2
            bands.append(Band(minY: top, maxY: bottom, parts: parts))
        }
        self.bands = bands
        self.bounds = bounds
    }

    /// Where a word's edge is when `fill` of it has been sung, 0 to 1, in each row that has a part of it. A soft edge
    /// is `edge` points wide: it starts with its end at the word's start and ends with its start at the word's end, so
    /// that a word is unmarked before it is sung and after.
    func reach(of word: Int, fill: CGFloat, edge: CGFloat = 0) -> [Reach] {
        bands.enumerated().flatMap { row, band in
            band.parts.filter { $0.run.timed && $0.run.word == word && $0.to > $0.from }.map { part -> Reach in
                let run = part.run
                // Along the word, from its first letter.
                let length = (run.maxX - run.minX) / (part.to - part.from)
                let end = fill * (length + edge)
                let start = end - edge
                let (first, last) = (part.from * length, part.to * length)
                func place(_ along: CGFloat) -> CGFloat {
                    run.rightToLeft ? run.maxX - (along - first) : run.minX + (along - first)
                }
                return Reach(row: row, from: place(start), to: place(end), isAhead: end <= first, isBehind: start >= last)
            }
        }
    }

    /// The rows from their top to their bottom, with the line's room: two rows meet halfway between them.
    func band(ofRow row: Int) -> CGRect? {
        guard bands.indices.contains(row) else { return nil }
        return CGRect(x: bounds.minX, y: bands[row].minY, width: bounds.width, height: bands[row].maxY - bands[row].minY)
    }

    /// The runs of one piece in a row (a word in two fonts) as one.
    private static func merged(_ runs: [Run]) -> [Run] {
        var out: [Run] = []
        for run in runs {
            if let last = out.last, last.word == run.word, last.timed == run.timed,
               last.rightToLeft == run.rightToLeft {
                out[out.count - 1].minX = min(last.minX, run.minX)
                out[out.count - 1].maxX = max(last.maxX, run.maxX)
            } else {
                out.append(run)
            }
        }
        return out
    }
}
