package org.jellyfesh.logic.lyrics

import org.jellyfesh.logic.core.LyricsSnapshot
import org.jellyfesh.logic.core.Timing
import org.jellyfesh.logic.time.LyricLineKind
import org.jellyfesh.logic.time.LyricPlace

/**
 * The core's `LyricTimeline` arrays, copied once per Lyrics slice: times in milliseconds, with
 * [NONE] (the core's `u32::MAX`) for "no line" in [segmentLines] and [placeLines] and "no end" in
 * [lineEnds]. Lines are in start order, as the core keeps them.
 */
class TimelineArrays(
    val lineStarts: LongArray,
    val lineEnds: LongArray,
    val segmentStarts: LongArray,
    val segmentLines: LongArray,
    val wordOffsets: LongArray,
    val wordStarts: LongArray,
    val wordEnds: LongArray,
    /** What each line is, by its index. */
    val lineKinds: List<LyricLineKind>,
    /** From each of these on, where the lyrics stay: the matching [placeLines] and [placeCurrent]. */
    val placeStarts: LongArray,
    val placeLines: LongArray,
    val placeCurrent: List<Boolean>,
    /** Whether each word is a long note, which swells letter by letter while it is sung (ADR-0059). */
    val wordHeld: List<Boolean> = emptyList(),
) {
    /** What line [index] is. */
    fun kind(index: Int): LyricLineKind = lineKinds.getOrElse(index) { LyricLineKind.Words }

    companion object {
        /** `u32::MAX`: no line, or no end. */
        const val NONE: Long = 4_294_967_295L
    }
}

/**
 * What the one-line lyrics bar shows at a time (the core's `LyricsBar`, ADR-0022 §6): the line
 * (where the lyrics stay: the one being sung, and in a pause the one sung last), the next line with
 * words, how much of each word of the line is sung (0 to 1) and, for lines without word timing, how
 * much of the line is over.
 *
 * @property current whether [line] is the current one; false once it has dimmed in a long pause.
 * @property dots whether [line] is an instrumental, shown as dots.
 */
data class LyricsBar(
    val line: Int?,
    val next: Int?,
    val words: List<Float>,
    val lineProgress: Float,
    val current: Boolean = false,
    val dots: Boolean = false,
) {
    companion object {
        val Empty = LyricsBar(null, null, emptyList(), 0f)
    }
}

/**
 * The line a one-line view shows, without how much of it is sung: [LyricsBar.line], or before the
 * first line the one to come.
 *
 * @property dim whether the line has dimmed: a long pause follows it.
 */
data class LyricsBarLine(val line: Int?, val dots: Boolean, val dim: Boolean)

/**
 * The port of the core's `lyrics_bar` (core/jf-core/src/timing.rs): a binary search and one pass
 * over a line's words, so the lyrics bar may run it every frame while words are swept, instead of
 * asking the core. Replays tests/contract/lyrics-bar.json.
 */
object LyricsBars {
    /** What the lyrics bar shows at [tMs] for [timeline]. */
    fun bar(timeline: TimelineArrays, tMs: Long): LyricsBar {
        val place = place(timeline, tMs)
        val next = nextLine(timeline, tMs)
        val line = place.line ?: return LyricsBar(null, next, emptyList(), 0f)
        // In a pause the line is over, however late its words are said to end.
        val over = activeLine(timeline, tMs) != line
        fun share(start: Long, end: Long): Float = when {
            over -> 1f
            tMs < start -> 0f
            tMs >= end -> 1f
            else -> (tMs - start).toFloat() / (end - start).toFloat()
        }
        val from = timeline.wordOffsets.getOrNull(line)
        val to = timeline.wordOffsets.getOrNull(line + 1)
        val words = if (from == null || to == null || from > to) {
            emptyList()
        } else {
            (from.toInt() until to.toInt()).map { w ->
                val start = timeline.wordStarts.getOrElse(w) { 0L }
                share(start, maxOf(timeline.wordEnds.getOrElse(w) { start }, start))
            }
        }
        val end = timeline.lineEnds.getOrNull(line)?.takeIf { it != TimelineArrays.NONE } ?: next?.let { timeline.lineStarts[it] }
        val lineProgress = if (end != null) share(timeline.lineStarts[line], end) else if (over) 1f else 0f
        return LyricsBar(line, next, words, lineProgress, place.current, dots = timeline.kind(line) == LyricLineKind.Dots)
    }

    /** The line a one-line view shows at [tMs]: what [bar] says of it, without its words. */
    fun line(timeline: TimelineArrays, tMs: Long): LyricsBarLine {
        val place = place(timeline, tMs)
        val line = place.line ?: nextLine(timeline, tMs)
        return LyricsBarLine(line, dots = line != null && timeline.kind(line) == LyricLineKind.Dots, dim = place.line != null && !place.current)
    }

    /** Where the lyrics stay at [tMs] (the port's `LyricTimeline.place`). */
    fun place(timeline: TimelineArrays, tMs: Long): LyricPlace {
        val k = countAtMost(timeline.placeStarts, 0, timeline.placeStarts.size, tMs) - 1
        val line = timeline.placeLines.getOrNull(k)?.takeIf { it != TimelineArrays.NONE } ?: return LyricPlace.None
        return LyricPlace(line.toInt(), timeline.placeCurrent.getOrElse(k) { false })
    }

    /** The next line with words to start after [tMs]. */
    private fun nextLine(timeline: TimelineArrays, tMs: Long): Int? =
        (started(timeline, tMs) until timeline.lineStarts.size).firstOrNull {
            timeline.lineStarts[it] != TimelineArrays.NONE && timeline.kind(it) == LyricLineKind.Words
        }

    /** How many lines have started by [tMs]. */
    fun started(timeline: TimelineArrays, tMs: Long): Int = countAtMost(timeline.lineStarts, 0, timeline.lineStarts.size, tMs)

    /**
     * Whether the lyrics bar shows above the mini-player (docs/ui.md, "Lyrics, word by word"):
     * Show Lyrics Bar is on and the song playing here has timed lyrics. A remote session's song
     * has none here ("Lyrics aren't shown while {Service} plays").
     */
    fun shows(showLyricsBar: Boolean, lyrics: LyricsSnapshot?, remote: Boolean): Boolean {
        if (!showLyricsBar || remote) return false
        val doc = lyrics?.doc ?: return false
        val timeline = lyrics.timeline ?: return false
        return doc.timing != Timing.Unsynced && doc.lines.isNotEmpty() && !timeline.isEmpty
    }

    /** The active line at [tMs] (the line of the core's `LyricTimeline::cursor`), or null. */
    fun activeLine(timeline: TimelineArrays, tMs: Long): Int? {
        val k = countAtMost(timeline.segmentStarts, 0, timeline.segmentStarts.size, tMs)
        if (k == 0) return null
        val line = timeline.segmentLines.getOrNull(k - 1) ?: return null
        return if (line == TimelineArrays.NONE) null else line.toInt()
    }

    /** How many of the ascending values in `[lo, hi)` are at most [t] (Rust's `partition_point`). */
    private fun countAtMost(values: LongArray, lo: Int, hi: Int, t: Long): Int {
        var low = lo
        var high = hi
        while (low < high) {
            val mid = (low + high) ushr 1
            if (values[mid] <= t) low = mid + 1 else high = mid
        }
        return low - lo
    }
}
