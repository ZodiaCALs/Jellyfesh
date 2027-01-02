package org.jellyfesh.logic.lyrics

import org.jellyfesh.logic.core.AuxKind
import org.jellyfesh.logic.core.LyricDoc
import org.jellyfesh.logic.core.LyricLine
import org.jellyfesh.logic.core.LyricWord
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.player.LyricLineRole
import org.jellyfesh.logic.time.LyricCursor
import org.jellyfesh.logic.time.LyricLineKind
import org.jellyfesh.logic.time.LyricPlace
import org.jellyfesh.logic.time.LyricTimelineLookup

/**
 * One lyric line as the view draws it.
 *
 * @property text the display text, the same letters whether the line is being sung or not.
 * @property wordRanges the UTF-16 range of each word in [text]; empty for line-timed lines.
 */
data class LyricRow(
    val index: Int,
    val text: String,
    val wordRanges: List<IntRange>,
    val startMs: Long?,
    val translation: String?,
    val romanization: String?,
    /** Background vocals, shown smaller under the line. */
    val background: String?,
    val direction: TextDir,
    /** Han, Kana or Hangul: drawn with the CJK line height (tokens: lyrics.line-cjk-line-height). */
    val cjk: Boolean,
)

/** How much of the active line is sung. */
data class Sweep(
    /** Characters before this offset are sung. */
    val sungEnd: Int,
    /** The word being sung, and how much of it ([progress], 0 to 1), or null. */
    val current: IntRange?,
    val progress: Float,
) {
    companion object {
        val NoneSung = Sweep(0, null, 0f)
        fun allSung(row: LyricRow) = Sweep(row.text.length, null, 0f)
    }
}

/**
 * Where the lyrics stay at a time, for the pane: the core's [place], and how many lines have
 * [started], which tells a line after the current one that is over already (the shorter of two
 * voices at once) from those to come.
 */
data class LyricStand(val place: LyricPlace, val started: Int) {
    /** What line [index] is then: a line that was sung stays so, whether another is sung now or not. */
    fun role(index: Int): LyricLineRole {
        val line = place.line
        return when {
            line == null -> LyricLineRole.Upcoming
            index == line -> if (place.current) LyricLineRole.Active else LyricLineRole.Sung
            index < line || index < started -> LyricLineRole.Sung
            else -> LyricLineRole.Upcoming
        }
    }

    companion object {
        /** Before the first line, and for lyrics without times. */
        val None = LyricStand(LyricPlace.None, 0)
    }
}

/** Turns a [LyricDoc] into rows and a cursor into a sweep. Pure; tested on the JVM. */
object LyricsLayout {
    /** Where the lyrics of [timeline] stay at [tMs]. */
    fun stand(timeline: LyricTimelineLookup, tMs: Long): LyricStand =
        LyricStand(timeline.place(tMs), LyricsBars.started(timeline.arrays, tMs))

    /** The rows the pane shows: not a line that only says when the one before it ends. */
    fun shown(rows: List<LyricRow>, timeline: LyricTimelineLookup?): List<LyricRow> =
        if (timeline == null) rows else rows.filter { timeline.arrays.kind(it.index) != LyricLineKind.End }

    fun rows(doc: LyricDoc, showTranslation: Boolean, showRomanization: Boolean): List<LyricRow> {
        val translation = doc.tracks.firstOrNull { it.kind == AuxKind.Translation }.takeIf { showTranslation }
        val romanization = doc.tracks.firstOrNull { it.kind == AuxKind.Romanization }.takeIf { showRomanization }
        return doc.lines.mapIndexed { index, line ->
            val (text, ranges) = displayText(line)
            val background = line.background.takeIf { it.isNotEmpty() }?.let { joinWords(it).first }
            LyricRow(
                index = index,
                text = text,
                wordRanges = ranges,
                startMs = line.startMs,
                translation = translation?.lines?.get(line.id)?.text?.takeIf { it.isNotBlank() },
                romanization = romanization?.lines?.get(line.id)?.text?.takeIf { it.isNotBlank() },
                background = background,
                direction = line.direction,
                cjk = isCjk(text),
            )
        }
    }

    /**
     * The line's text and where each timed word is in it. Text without a time of its own ("(ooh),
     * yeah !" may time only "yeah") is in the text and in no word, so words alone would drop it.
     * When the words cannot be found in the text (no parser writes that), the text is the words, a
     * space after each unless it joins the next.
     */
    fun displayText(line: LyricLine): Pair<String, List<IntRange>> =
        if (line.words.isEmpty()) line.text to emptyList() else findWords(line.text, line.words)?.let { line.text to it } ?: joinWords(line.words)

    private fun findWords(text: String, words: List<LyricWord>): List<IntRange>? {
        val ranges = ArrayList<IntRange>(words.size)
        var at = 0
        words.forEachIndexed { i, word ->
            val joined = i > 0 && words[i - 1].joinsNext
            val start = if (joined) at else wordStart(text, word.text, at)
            if (start < 0 || !text.startsWith(word.text, start)) return null
            at = start + word.text.length
            ranges += start until at
        }
        return ranges
    }

    /** Where [word] starts in [text] from [at] on, at the start of the text or after a space; -1 when it does not. */
    private fun wordStart(text: String, word: String, at: Int): Int {
        var start = text.indexOf(word, at)
        while (start > at && text[start - 1] != ' ') {
            if (start == text.length) return -1
            start = text.indexOf(word, start + 1)
        }
        return start
    }

    private fun joinWords(words: List<LyricWord>): Pair<String, List<IntRange>> {
        val text = StringBuilder()
        val ranges = ArrayList<IntRange>(words.size)
        words.forEachIndexed { i, word ->
            val start = text.length
            text.append(word.text)
            ranges += start until text.length
            if (!word.joinsNext && i + 1 < words.size) text.append(' ')
        }
        return text.toString() to ranges
    }

    /**
     * The sweep of the current line at [cursor], its words lighting as [light] says. Line-timed
     * lines light whole; a word-timed line before its first word is unsung, and between two lines,
     * when the cursor has left it, all of it is sung.
     */
    fun sweep(row: LyricRow, cursor: LyricCursor, light: WordLight = WordLight.Fill): Sweep {
        if (light == WordLight.Line || row.wordRanges.isEmpty() || cursor.line != row.index) return Sweep.allSung(row)
        val word = cursor.word ?: return Sweep.NoneSung
        val range = row.wordRanges.getOrNull(word) ?: return Sweep.allSung(row)
        val progress = if (light == WordLight.Step) 1f else cursor.wordProgress.coerceIn(0f, 1f)
        return if (progress >= 1f) {
            // The word is sung, and the space after it with it.
            val next = row.wordRanges.getOrNull(word + 1)?.first ?: row.text.length
            Sweep(next, null, 0f)
        } else {
            Sweep(range.first, range, progress)
        }
    }

    /**
     * The sweep of a one-line view's line from [LyricsBars.bar]: the words sung whole, then the
     * share of the word being sung, as [light] says; a line without word timing fills as one by its
     * line progress. Before the first line the one to come is unsung.
     */
    fun barSweep(row: LyricRow, bar: LyricsBar, light: WordLight = WordLight.Fill): Sweep {
        if (bar.line == null) return Sweep.NoneSung
        if (light == WordLight.Line) return Sweep.allSung(row)
        if (row.wordRanges.isEmpty() || bar.words.isEmpty()) {
            val p = bar.lineProgress.coerceIn(0f, 1f)
            return when {
                p >= 1f -> Sweep.allSung(row)
                p <= 0f || row.text.isEmpty() -> Sweep.NoneSung
                else -> Sweep(0, 0 until row.text.length, p)
            }
        }
        var sungEnd = 0
        for ((i, p) in bar.words.withIndex()) {
            val range = row.wordRanges.getOrNull(i) ?: break
            when {
                // The word is sung, and the space after it with it.
                p >= 1f || p > 0f && light == WordLight.Step -> sungEnd = row.wordRanges.getOrNull(i + 1)?.first ?: row.text.length
                p > 0f -> return Sweep(sungEnd, range, p)
                else -> break
            }
        }
        return Sweep(sungEnd, null, 0f)
    }

    /** True when [text] holds Han, Hiragana, Katakana or Hangul characters. */
    fun isCjk(text: String): Boolean {
        var i = 0
        while (i < text.length) {
            val cp = text.codePointAt(i)
            when (Character.UnicodeScript.of(cp)) {
                Character.UnicodeScript.HAN,
                Character.UnicodeScript.HIRAGANA,
                Character.UnicodeScript.KATAKANA,
                Character.UnicodeScript.HANGUL,
                -> return true
                else -> {}
            }
            i += Character.charCount(cp)
        }
        return false
    }

    /**
     * Where the top of the current line goes, [linePx] high in a pane of [panePx]: its centre at [anchor] of
     * the pane (tokens: lyrics.anchor-position, 38 %). A line so high that it would begin where the pane's top
     * fades ([fade] of its height) begins under that, and one with no room between the two fades stands in
     * their middle: what is being sung is never the part that fades.
     */
    fun lineTopPx(panePx: Float, linePx: Float, anchor: Float, fade: Float): Float =
        maxOf(panePx * anchor - linePx / 2, minOf(panePx * fade, (panePx - linePx) / 2))
}

/**
 * Follow mode: the view scrolls the current line into place unless the person scrolled within the
 * last [pauseMs] (docs/lyrics-model.md: manual scrolling pauses follow mode for 4 s).
 */
class LyricsFollow(private val pauseMs: Long = PAUSE_MS) {
    private var scrolledAtMs: Long? = null

    fun userScrolled(nowMs: Long) {
        scrolledAtMs = nowMs
    }

    fun isFollowing(nowMs: Long): Boolean {
        val at = scrolledAtMs ?: return true
        return nowMs - at >= pauseMs
    }

    /** Milliseconds until follow mode resumes; 0 when following. */
    fun resumesInMs(nowMs: Long): Long {
        val at = scrolledAtMs ?: return 0
        return (pauseMs - (nowMs - at)).coerceAtLeast(0)
    }

    /** Follows again at once: a line was chosen. */
    fun reset() {
        scrolledAtMs = null
    }

    companion object {
        const val PAUSE_MS = 4_000L
    }
}

/** A rectangle in the view's pixels. */
data class Box(val left: Float, val top: Float, val right: Float, val bottom: Float) {
    val width: Float get() = right - left
}

/** A row of a word filling with a soft edge: its box, all lit up to [from] and not beyond [to], between them from one to the other. */
data class SoftRow(val box: Box, val from: Float, val to: Float)

/**
 * Geometry of the word sweep: which parts of a word's glyph boxes are lit at a progress. A word
 * that wraps over rows lights row by row, each in proportion to its width; right-to-left lines
 * light from the right.
 */
object SweepGeometry {
    /** Merges character boxes into one box per visual row (boxes sharing a top). */
    fun rows(charBoxes: List<Box>): List<Box> {
        val rows = ArrayList<Box>()
        for (box in charBoxes) {
            val last = rows.lastOrNull()
            if (last != null && kotlin.math.abs(last.top - box.top) < 0.5f) {
                rows[rows.lastIndex] = Box(
                    minOf(last.left, box.left),
                    minOf(last.top, box.top),
                    maxOf(last.right, box.right),
                    maxOf(last.bottom, box.bottom),
                )
            } else {
                rows += box
            }
        }
        return rows
    }

    /**
     * Merges character boxes into the runs they make: neighbours that touch on one row. Unlike [rows] it
     * leaves out what lies between two runs, as a line of two scripts can have words that come later there.
     */
    fun runs(charBoxes: List<Box>): List<Box> {
        val runs = ArrayList<Box>()
        for (box in charBoxes) {
            val last = runs.lastOrNull()
            val touches = last != null && kotlin.math.abs(last.top - box.top) < 0.5f && box.left <= last.right + 0.5f && box.right >= last.left - 0.5f
            if (last != null && touches) {
                runs[runs.lastIndex] = Box(minOf(last.left, box.left), last.top, maxOf(last.right, box.right), maxOf(last.bottom, box.bottom))
            } else {
                runs += box
            }
        }
        return runs
    }

    /** The lit parts of [rows] at [progress] (0 to 1), in reading order. */
    fun lit(rows: List<Box>, progress: Float, rtl: Boolean): List<Box> {
        val total = rows.sumOf { it.width.toDouble() }.toFloat()
        if (total <= 0f || progress <= 0f) return emptyList()
        var remaining = total * progress.coerceAtMost(1f)
        val out = ArrayList<Box>(rows.size)
        for (row in rows) {
            if (remaining <= 0f) break
            val take = minOf(row.width, remaining)
            out += if (rtl) Box(row.right - take, row.top, row.right, row.bottom) else Box(row.left, row.top, row.left + take, row.bottom)
            remaining -= take
        }
        return out
    }

    /**
     * The [rows] of a word filling with an edge [edge] wide (Gradual Change, ADR-0051). The edge runs a
     * little ahead of the time and a little behind it, so that a word begins and ends unmarked: at the
     * word's start its middle is half an edge before the word, at its end half an edge after it. The rows
     * share one edge, as if they stood side by side.
     */
    fun soft(rows: List<Box>, progress: Float, edge: Float, rtl: Boolean): List<SoftRow> {
        val total = rows.sumOf { it.width.toDouble() }.toFloat()
        // From the word's start, where it is all lit; the edge ends one width further on.
        var from = progress.coerceIn(0f, 1f) * (total + edge) - edge
        return rows.map { row ->
            val soft = if (rtl) SoftRow(row, row.right - from, row.right - from - edge) else SoftRow(row, row.left + from, row.left + from + edge)
            from -= row.width
            soft
        }
    }
}
