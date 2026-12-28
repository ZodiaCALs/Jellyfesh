package org.jellyfesh.logic.lyrics

import org.jellyfesh.logic.player.LyricLineRole

/** What a timed line is to the lyrics views. */
enum class LyricLineKind {
    /** A line with words, or with background vocals alone. */
    Words,

    /** An instrumental the lyrics mark: shown as dots. */
    Dots,

    /** Only the end of the line before it: not shown. */
    End,
}

/**
 * Where the lyrics stay at a time.
 *
 * @property line the line being sung, or in a gap the one sung last; null before the first line.
 * @property current whether [line] is the current one; false once it has dimmed in a long gap.
 * @property started how many lines have started by then, which tells a line after [line] that is
 *   over already (the shorter of two voices at once) from those to come.
 */
data class LyricPlace(val line: Int?, val current: Boolean, val started: Int) {
    /** How line [index] is drawn: a line that was sung stays dim, whether another is sung now or not. */
    fun role(index: Int): LyricLineRole = when {
        line == null -> LyricLineRole.Upcoming
        index == line -> if (current) LyricLineRole.Active else LyricLineRole.Sung
        index < line || index < started -> LyricLineRole.Sung
        else -> LyricLineRole.Upcoming
    }

    companion object {
        /** Before the first line. */
        val Nowhere = LyricPlace(null, current = false, started = 0)
    }
}

/**
 * Which line is the current one through a song: what happens between two lines, where the core's
 * cursor has none. Every lyrics view follows it (the pane, the lyrics bar, the picture-in-picture's
 * line, the Artwork layout's), as on Jellyfesh Web and in the Linux app.
 *
 * The line just sung stays the current one until the next begins, so nothing changes while a
 * singer breathes. Only a long gap lets it dim, as the lines before it are:
 *
 * * A gap the lyrics mark as instrumental, with a timed line without text (the core keeps those),
 *   of [MARKED_GAP_MS] or more: its dots are the current line until the next one.
 * * A gap without a mark, of [LONG_GAP_MS] or more: the lyrics stay where they are, with no line
 *   lit.
 *
 * In a shorter gap a line without text only says when the line before it ends (many LRC files have
 * one after every line), so it is not shown. After the last line the song's end closes the gap, and
 * there are no dots: they say that more is coming.
 *
 * Worked out once for a song's lyrics. Every place begins at one of the timeline's own changes, so
 * a view that wakes at those needs no timer for it.
 */
class LyricPlaces private constructor(
    private val timeline: TimelineArrays,
    /** What each line is, by its index. */
    val kinds: List<LyricLineKind>,
    private val starts: LongArray,
    private val places: List<LyricPlace>,
) {
    /** The place at [tMs]: a binary search. */
    fun at(tMs: Long): LyricPlace =
        places.getOrElse(LyricsBars.countAtMost(starts, 0, starts.size, tMs) - 1) { LyricPlace.Nowhere }

    /** The line a one-line view shows at [place]: before the first line, the one to come. */
    fun shownLine(place: LyricPlace): Int? = place.line ?: nextWords(-1)

    /**
     * What a one-line view shows at [tMs]: the core's [LyricsBars.bar] while a line is sung, and
     * by the same rule between lines: the line sung last, all of it sung, until the next begins.
     * The next line is the next one with words.
     */
    fun bar(tMs: Long): LyricsBar {
        val line = at(tMs).line ?: return LyricsBar(null, nextWords(-1), emptyList(), 0f)
        val next = nextWords(line)
        if (LyricsBars.activeLine(timeline, tMs) == line) return LyricsBars.bar(timeline, tMs).copy(next = next)
        val words = (timeline.wordOffsets.getOrElse(line + 1) { 0L } - timeline.wordOffsets.getOrElse(line) { 0L }).toInt()
        return LyricsBar(line, next, List(words.coerceAtLeast(0)) { 1f }, lineProgress = 1f)
    }

    /** The first line with words after [line]. */
    private fun nextWords(line: Int): Int? = (line + 1 until kinds.size).firstOrNull {
        kinds[it] == LyricLineKind.Words && timeline.lineStarts.getOrElse(it) { TimelineArrays.NONE } != TimelineArrays.NONE
    }

    companion object {
        /** The shortest gap the lyrics mark that shows as an instrumental. */
        const val MARKED_GAP_MS = 4_000L

        /** The shortest gap without a mark in which the line before it dims. */
        const val LONG_GAP_MS = 8_000L

        /** The places of [rows] on [timeline], in a song that ends at [endMs] (null: not known). */
        fun of(rows: List<LyricRow>, timeline: TimelineArrays, endMs: Long?): LyricPlaces {
            val kinds = rows.mapTo(ArrayList(rows.size)) { if (it.isGap) LyricLineKind.End else LyricLineKind.Words }
            val starts = ArrayList<Long>()
            val places = ArrayList<LyricPlace>()
            fun put(from: Long, line: Int?, current: Boolean) {
                val place = LyricPlace(line, current, LyricsBars.countAtMost(timeline.lineStarts, 0, timeline.lineStarts.size, from))
                if (places.lastOrNull() == place) return
                starts += from
                places += place
            }

            val from = timeline.segmentStarts
            fun line(k: Int): Int? = timeline.segmentLines[k].takeIf { it in rows.indices }?.toInt()
            fun sung(k: Int): Boolean = line(k)?.let { !rows[it].isGap } ?: false
            // The line that was sung last.
            var held: Int? = null
            var k = 0
            while (k < from.size) {
                if (sung(k)) {
                    held = line(k)
                    put(from[k], held, current = true)
                    k++
                    continue
                }
                // A gap: to the next line with words, or to the end of the song.
                val gap = k
                var mark: Int? = null
                while (k < from.size && !sung(k)) {
                    if (mark == null && line(k) != null) mark = k
                    k++
                }
                val ending = k == from.size
                val end = if (ending) endMs ?: Long.MAX_VALUE else from[k]
                if (mark != null && !ending && end - from[mark] >= MARKED_GAP_MS) {
                    val dots = line(mark)!!
                    kinds[dots] = LyricLineKind.Dots
                    if (gap < mark) put(from[gap], held, current = held != null)
                    put(from[mark], dots, current = true)
                } else {
                    put(from[gap], held, current = held != null && end - from[gap] < LONG_GAP_MS)
                }
            }
            return LyricPlaces(timeline, kinds, starts.toLongArray(), places)
        }
    }
}
