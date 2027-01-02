package org.jellyfesh.logic.lyrics

import java.text.BreakIterator
import kotlin.math.abs
import kotlin.math.roundToInt

/** One row of a laid-out text: its edges, and the foot its letters stand on. */
data class TextRow(val left: Float, val top: Float, val right: Float, val bottom: Float, val foot: Float)

/**
 * Where one word of a laid-out line is, and what goes with it when it is drawn apart from its line. Together the words
 * of a line have all of it, and no two have the same place.
 */
data class PlacedWord(
    /** Text before the first word: it lights and goes up with that one. */
    val before: List<Box>,
    /** The word itself, a box for each row it is on: how much of it is sung is measured in these. */
    val rows: List<Box>,
    /** The same boxes with the room letters may reach into: half of the space at either side, and a little past the text's edges. */
    val rooms: List<Box>,
    /** Text between it and the next word that has no time of its own: it goes up with the word, and lights when that is sung. */
    val after: List<Box>,
)

/** A letter of a long note: what of the line's text it is, where it stands and its [room], and the middle of its foot, about which it grows. */
data class PlacedLetter(val text: IntRange, val left: Float, val room: Box, val middle: Float, val foot: Float)

/**
 * Finds the words of a line in its one layout, which the view asks only for the box of a character ([box]) and for its
 * rows. Every side is on a whole pixel: half of one would be drawn twice, and paler.
 *
 * @property reach how far letters may reach past the text's outer edges.
 */
class WordPlaces(private val text: String, words: List<IntRange>, private val lines: List<TextRow>, private val reach: Float, private val box: (Int) -> Box) {
    /** The line's words; a line without times for words is one. */
    private val words = words.ifEmpty { if (text.isEmpty()) emptyList() else listOf(text.indices) }

    val count: Int get() = words.size

    /** How many of the words are sung whole when everything before [sungEnd] is. */
    fun sung(sungEnd: Int): Int {
        var n = 0
        while (n < words.size && words[n].first < sungEnd) n++
        return n
    }

    /** Word [index] in the text. */
    fun range(index: Int): IntRange = words[index]

    fun place(index: Int): PlacedWord {
        val word = words[index]
        val next = words.getOrNull(index + 1)?.first ?: text.length
        val rows = rows(word)
        // The space beside it is shared with its neighbour: the hook of a "j" reaches into the one before, the top of an "f" into the one after.
        val spaceBefore = (word.first - 1).takeIf { index > 0 && text[it].isWhitespace() }?.let { whole(box(it)) }
        val spaceAfter = (next - 1).takeIf { it > word.last && next < text.length && text[it].isWhitespace() }?.let { whole(box(it)) }
        val blank = (word.last + 1 until next).all { text[it].isWhitespace() }
        val rooms = rows.mapIndexed { i, row ->
            var room = row
            if (i == 0 && spaceBefore != null) room = room.with(half(spaceBefore, row))
            if (i == rows.lastIndex && blank && spaceAfter != null) room = room.with(half(spaceAfter, row))
            past(room)
        }
        val after = if (blank) emptyList() else runs(word.last + 1 until next).map { if (spaceAfter != null && it.endsWith(spaceAfter)) it.cutHalf(spaceAfter) else it }
        return PlacedWord(
            before = if (index == 0 && word.first > 0) runs(0 until word.first).map(::past) else emptyList(),
            rows = rows,
            rooms = rooms,
            after = after.map(::past),
        )
    }

    /**
     * The letters of word [index], which is at [placed]: what a reader counts as one, whatever it is written with. Where
     * a script joins its letters the word is one, for a joint that shifts would show.
     */
    fun letters(index: Int, placed: PlacedWord): List<PlacedLetter> {
        val word = words[index]
        return Letters.of(text, word).flatMap { letter ->
            SweepGeometry.rows(letter.map(box)).mapNotNull { exact ->
                val at = whole(exact)
                val k = placed.rows.indexOfFirst { it.sameRow(at) }.takeIf { it >= 0 } ?: return@mapNotNull null
                val row = placed.rows[k]
                val room = placed.rooms[k]
                PlacedLetter(
                    letter,
                    left = exact.left,
                    room = Box(
                        if (at.left <= row.left) room.left else at.left,
                        room.top,
                        if (at.right >= row.right) room.right else at.right,
                        room.bottom,
                    ),
                    middle = (exact.left + exact.right) / 2,
                    foot = line(at)?.foot ?: at.bottom,
                )
            }
        }
    }

    private fun rows(range: IntRange): List<Box> = SweepGeometry.rows(range.map(box)).map(::whole)

    private fun runs(range: IntRange): List<Box> = SweepGeometry.runs(range.map(box)).map(::whole)

    private fun line(at: Box): TextRow? = lines.minByOrNull { abs(it.top - at.top) + abs(it.bottom - at.bottom) }

    /** [at] and what letters may reach into past the text's own edges, where no other word is. */
    private fun past(at: Box): Box {
        val line = line(at) ?: return at
        return Box(
            if (at.left <= line.left + 1f) at.left - reach else at.left,
            if (line === lines.first()) at.top - reach else at.top,
            if (at.right >= line.right - 1f) at.right + reach else at.right,
            if (line === lines.last()) at.bottom + reach else at.bottom,
        )
    }

    /** The half of [space] that is next to [word]. */
    private fun half(space: Box, word: Box): Box = if (word.left + word.right < space.left + space.right) space.copy(right = middle(space)) else space.copy(left = middle(space))

    private fun middle(space: Box): Float = ((space.left + space.right) / 2).roundToInt().toFloat()

    private fun Box.sameRow(other: Box): Boolean = abs(top - other.top) < 1f

    private fun Box.endsWith(space: Box): Boolean = sameRow(space) && (abs(right - space.right) < 1f || abs(left - space.left) < 1f)

    /** Without the far half of [space], which it ends with. */
    private fun Box.cutHalf(space: Box): Box = if (abs(right - space.right) <= abs(left - space.left)) copy(right = middle(space)) else copy(left = middle(space))

    /** With [other] beside it, if it is on the same row and touches. */
    private fun Box.with(other: Box): Box =
        if (!sameRow(other) || other.left > right + 1f || other.right < left - 1f) this else copy(left = minOf(left, other.left), right = maxOf(right, other.right))

    private fun whole(box: Box) = Box(box.left.roundToInt().toFloat(), box.top.roundToInt().toFloat(), box.right.roundToInt().toFloat(), box.bottom.roundToInt().toFloat())
}

/** What counts as a letter of a word that is drawn letter by letter. */
object Letters {
    /** Scripts that join their letters: a stroke goes on from one to the next. */
    private val JOINED = setOf(
        Character.UnicodeScript.ARABIC, Character.UnicodeScript.SYRIAC, Character.UnicodeScript.NKO, Character.UnicodeScript.MONGOLIAN, Character.UnicodeScript.PHAGS_PA,
        Character.UnicodeScript.MANDAIC, Character.UnicodeScript.DEVANAGARI, Character.UnicodeScript.BENGALI, Character.UnicodeScript.GURMUKHI,
    )

    /** The letters of [text] in [range], each with the marks on it. */
    fun of(text: String, range: IntRange): List<IntRange> {
        if (range.isEmpty()) return emptyList()
        if (joined(text, range)) return listOf(range)
        val word = text.substring(range.first, range.last + 1)
        val breaks = BreakIterator.getCharacterInstance().apply { setText(word) }
        val letters = ArrayList<IntRange>(word.length)
        var from = breaks.first()
        while (true) {
            val to = breaks.next()
            if (to == BreakIterator.DONE) return letters
            letters += range.first + from until range.first + to
            from = to
        }
    }

    /** Whether the letters of [text] in [range] are joined: no one of them can be drawn by itself. */
    fun joined(text: String, range: IntRange): Boolean {
        var i = range.first
        while (i <= range.last) {
            val cp = text.codePointAt(i)
            if (Character.UnicodeScript.of(cp) in JOINED) return true
            i += Character.charCount(cp)
        }
        return false
    }
}
