// What the lyrics view shows and where it scrolls (docs/lyrics-model.md, "Display behaviour"),
// kept apart from the view so tests can check it. The same decisions as the Linux app's
// logic/lyrics.rs.

import CoreGraphics
import Foundation

/// Lyrics Size (ADR-0059): what Now Playing's line, translation and romanization sizes are multiplied by.
enum LyricsScale {
    static let range: ClosedRange<Float> = 0.6...2
    static let step: Float = 0.05
    /// The sizes as designed.
    static let own: Float = 1

    /// The size the core keeps for `scale`: within the range, in its steps.
    static func kept(_ scale: Float) -> Float {
        guard scale.isFinite else { return own }
        return min(max((scale / step).rounded() * step, range.lowerBound), range.upperBound)
    }
}

enum LyricsLayout {
    /// A line under a lyric line: romanization first (it reads the original aloud), then the
    /// translation, each only when the Lyrics settings show it and the text is not blank.
    struct AuxLine: Hashable {
        var kind: LyricsAuxKind
        var text: String
        var language: String?
    }

    static func auxLines(in document: LyricsDocument, for line: LyricsLine, translation: Bool,
                         romanization: Bool) -> [AuxLine] {
        var out: [AuxLine] = []
        let wanted: [(LyricsAuxKind, Bool)] = [(.romanization, romanization), (.translation, translation)]
        for (kind, shown) in wanted where shown {
            guard let track = document.tracks.first(where: { $0.kind == kind }),
                  let text = track.lines[line.id]?.trimmingCharacters(in: .whitespacesAndNewlines),
                  !text.isEmpty
            else { continue }
            out.append(AuxLine(kind: kind, text: text, language: track.language))
        }
        return out
    }

    /// Each line's row among the lines on show; one that is not shown has the next one's.
    static func rows(of kinds: [LyricsLineKind]) -> [Int] {
        var rows: [Int] = []
        var shown = 0
        for kind in kinds {
            rows.append(shown)
            if kind != .end { shown += 1 }
        }
        return rows
    }

    /// How line `index` is drawn while the lyrics stay at `place`: a line that was sung stays dim,
    /// whether another is sung now or not.
    static func role(of index: Int, at place: LyricsPlace) -> LyricLineRole {
        if index == place.line, !place.current { return .sung }
        let role = NowPlayingMotion.role(index: index, active: place.line)
        return role == .upcoming && index < place.started ? .sung : role
    }

    /// The last line that started at or before `tMs`.
    static func lastStarted(lineStarts: [UInt32], atMs tMs: UInt32) -> Int? {
        var low = 0
        var high = lineStarts.count
        while low < high {
            let mid = low + (high - low) / 2
            if lineStarts[mid] <= tMs {
                low = mid + 1
            } else {
                high = mid
            }
        }
        return low > 0 ? low - 1 : nil
    }

    /// How far the pointer may slip between the press and the release of a click on a line, in points.
    /// Further is a drag, which plays nothing.
    static let clickSlip: CGFloat = 6

    static func isClick(moved: CGSize) -> Bool {
        hypot(moved.width, moved.height) <= clickSlip
    }

    /// The lyric line size for a lyrics column `width` points wide (`lyrics.line`): Luminous's 40
    /// once the column is 640 pt wide, fluid down to 28 in narrow windows, in whole points so text
    /// does not reflow on every resize step.
    static func lineSize(forWidth width: CGFloat) -> CGFloat {
        let fluid = Tokens.Lyrics.lineFluid
        guard width.isFinite else { return fluid.max }
        return min(max(width / 16, fluid.min), fluid.max).rounded()
    }

    /// The line height multiple for a line: generous for Han, Kana and Hangul (Misty TYP-08).
    static func lineHeight(for text: String, language: String?) -> Double {
        isCJK(text: text, language: language) ? Tokens.Lyrics.lineCjkLineHeight : Tokens.Lyrics.line.lineHeight
    }

    /// True for Chinese, Japanese and Korean text, by its language tag or its characters.
    static func isCJK(text: String, language: String?) -> Bool {
        if let language {
            let primary = language.split(separator: "-").first.map { $0.lowercased() } ?? ""
            if ["zh", "ja", "ko", "yue"].contains(primary) { return true }
        }
        return text.unicodeScalars.contains { scalar in
            switch scalar.value {
            case 0x3040...0x30FF, // Hiragana, Katakana
                 0x3400...0x4DBF, // CJK Extension A
                 0x4E00...0x9FFF, // CJK Unified Ideographs
                 0xAC00...0xD7AF, // Hangul syllables
                 0xF900...0xFAFF: // CJK Compatibility Ideographs
                return true
            default:
                return false
            }
        }
    }
}

/// Where the lyrics' lines stand in their pane: one under another, and all of them moved so that the one to follow has
/// its place.
struct LyricsGlide: Equatable {
    /// Each line's own place in the column, from its top to its bottom, by its place in the document.
    private var lines: [Int: ClosedRange<CGFloat>] = [:]
    private var first: Int?
    private var last: Int?
    private var pane: CGFloat
    private var anchor: CGFloat

    /// `heights`: the lines' that are shown; `pane`: the pane's. The line to follow has the point `anchor` of its height
    /// at the same point of the pane's.
    init(heights: [Int: CGFloat], gap: CGFloat, pane: CGFloat, anchor: CGFloat) {
        self.pane = pane
        self.anchor = anchor
        var top: CGFloat = 0
        for index in heights.keys.sorted() {
            let height = max(heights[index] ?? 0, 0)
            lines[index] = top...(top + height)
            top += height + gap
            if first == nil { first = index }
            last = index
        }
    }

    /// How far down the pane the column starts while `line` is followed; before any line is, as the first one.
    func top(following line: Int?) -> CGFloat {
        guard let place = (line ?? first).flatMap({ lines[$0] }) else { return pane * anchor }
        return pane * anchor - (place.lowerBound + (place.upperBound - place.lowerBound) * anchor)
    }

    /// The same kept to where a line, the first or the last, stands at the place of the one to follow.
    func held(_ top: CGFloat) -> CGFloat {
        min(max(top, self.top(following: last)), self.top(following: first))
    }

    /// Whether the middle of a line can be seen with the column starting at `top`.
    func shows(_ line: Int, from top: CGFloat) -> Bool {
        guard let place = lines[line] else { return false }
        return (0...max(pane, 0)).contains(top + (place.lowerBound + place.upperBound) / 2)
    }
}
