package org.jellyfesh.logic

import org.jellyfesh.logic.core.LyricLine
import org.jellyfesh.logic.core.LyricWord
import org.jellyfesh.logic.core.PlaybackAnchor
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.lyrics.LyricsBars
import org.jellyfesh.logic.lyrics.TimelineArrays
import org.jellyfesh.logic.time.DrawClock
import org.jellyfesh.logic.time.LyricCursor
import org.jellyfesh.logic.time.LyricLineKind
import org.jellyfesh.logic.time.LyricPlace
import org.jellyfesh.logic.time.LyricTimelineLookup

/** A plain extrapolating clock (no slew): enough to test scheduling around the real port. */
class LinearClock : DrawClock {
    var anchor: PlaybackAnchor? = null

    override fun update(anchor: PlaybackAnchor, nowNs: Long) {
        this.anchor = anchor
    }

    override fun positionUs(nowNs: Long): Long {
        val a = anchor ?: return 0
        if (a.rate == 0f) return a.positionUs
        val pos = a.positionUs + ((nowNs - a.anchorMonoNs) * a.rate / 1_000.0).toLong()
        return pos.coerceIn(0, a.durationUs ?: Long.MAX_VALUE)
    }

    override val isRunning: Boolean get() = (anchor?.rate ?: 0f) > 0f

    override fun waitUntilNs(targetUs: Long, nowNs: Long): Long? {
        val a = anchor?.takeIf { it.rate > 0f } ?: return null
        val ahead = targetUs - positionUs(nowNs)
        return if (ahead <= 0) 0 else (ahead * 1_000 / a.rate).toLong()
    }
}

/**
 * Lyrics as (line, word, start, end) word spans, each line holding its words back to back:
 * a small stand-in for the ported cursor with the same rules for these simple cases.
 */
class SpanTimeline(private val words: List<Span>) : LyricTimelineLookup {
    data class Span(val line: Int, val word: Int, val startMs: Long, val endMs: Long)

    override val isEmpty: Boolean get() = words.isEmpty()

    override fun cursor(tMs: Long): LyricCursor {
        val current = words.lastOrNull { it.startMs <= tMs } ?: return LyricCursor.None
        val lineEnd = words.filter { it.line == current.line }.maxOf { it.endMs }
        if (tMs >= lineEnd) return LyricCursor.None
        val progress = if (current.endMs <= current.startMs) 1f else ((tMs - current.startMs).toFloat() / (current.endMs - current.startMs)).coerceIn(0f, 1f)
        return LyricCursor(current.line, current.word, progress)
    }

    override fun nextChange(tMs: Long): Long? {
        val points = words.flatMap { listOf(it.startMs, it.endMs) }.filter { it > tMs }
        return points.minOrNull()
    }

    override fun place(tMs: Long): LyricPlace = LyricsBars.place(arrays, tMs)

    /** The arrays the core sends for these spans: lines in order, words back to back. */
    override val arrays: TimelineArrays by lazy {
        timelineOf(
            words.groupBy { it.line }.toSortedMap().values.map { line ->
                LyricLine(
                    id = line.first().line,
                    startMs = line.minOf { it.startMs },
                    endMs = line.maxOf { it.endMs },
                    agent = null,
                    text = "",
                    words = line.sortedBy { it.word }.map { LyricWord(it.startMs, it.endMs, "", joinsNext = false) },
                    background = emptyList(),
                    direction = TextDir.Auto,
                )
            },
        )
    }
}

/** From [startMs] on the lyrics stay at [line], the current one or a dimmed one. */
data class Stay(val startMs: Long, val line: Int?, val current: Boolean = true)

/**
 * The timeline arrays the core builds for [lines] (jf-lyrics' `LyricDoc::timeline`): from each
 * start and end on, the active line is the last one that started and is not over. Where the lyrics
 * stay is the core's rule for pauses, so a test with a pause says it: by default each line is the
 * current one until the next, and every line has words.
 */
fun timelineOf(
    lines: List<LyricLine>,
    stays: List<Stay> = lines.mapIndexedNotNull { i, line -> line.startMs?.let { Stay(it, i) } },
    kinds: List<LyricLineKind> = lines.map { LyricLineKind.Words },
): TimelineArrays {
    val starts = lines.map { it.startMs ?: TimelineArrays.NONE }
    val ends = lines.map { it.endMs ?: TimelineArrays.NONE }
    val segments = (starts + ends).filter { it != TimelineArrays.NONE }.distinct().sorted()
        .map { t -> t to (lines.indices.filter { starts[it] <= t && t < ends[it] }.maxWithOrNull(compareBy({ starts[it] }, { it }))?.toLong() ?: TimelineArrays.NONE) }
        .fold(emptyList<Pair<Long, Long>>()) { kept, next -> if (kept.lastOrNull()?.second == next.second) kept else kept + next }
    val words = lines.flatMap { it.words }
    return TimelineArrays(
        lineStarts = starts.toLongArray(),
        lineEnds = ends.toLongArray(),
        segmentStarts = segments.map { it.first }.toLongArray(),
        segmentLines = segments.map { it.second }.toLongArray(),
        wordOffsets = lines.runningFold(0L) { count, line -> count + line.words.size }.toLongArray(),
        wordStarts = words.map { it.startMs }.toLongArray(),
        wordEnds = words.map { it.endMs }.toLongArray(),
        lineKinds = kinds,
        placeStarts = stays.map { it.startMs }.toLongArray(),
        placeLines = stays.map { it.line?.toLong() ?: TimelineArrays.NONE }.toLongArray(),
        placeCurrent = stays.map { it.current },
    )
}

fun anchor(positionMs: Long, atMs: Long, rate: Float = 1f, generation: Long = 1, durationMs: Long? = 240_000) =
    PlaybackAnchor(generation, positionMs * 1_000, atMs * 1_000_000, rate, durationMs?.times(1_000))

const val MS: Long = 1_000_000
