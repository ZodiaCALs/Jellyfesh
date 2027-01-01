package org.jellyfesh.android.ui.player

import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.style.ResolvedTextDirection
import androidx.compose.ui.text.style.TextOverflow
import org.jellyfesh.logic.lyrics.Box
import org.jellyfesh.logic.lyrics.LyricRow
import org.jellyfesh.logic.lyrics.SweepGeometry
import org.jellyfesh.logic.lyrics.TextRow
import org.jellyfesh.logic.lyrics.WordMotion
import org.jellyfesh.logic.lyrics.WordPlaces
import org.jellyfesh.logic.lyrics.WordsNow
import org.jellyfesh.tokens.Tokens
import kotlin.math.roundToInt

/**
 * The words of a lyric line, one text laid out once: to come, being sung or sung, it is drawn from
 * the same layout, so becoming the current line changes its colours and nothing else (v0.1.2; the
 * same breaks, the same height, every letter in its place).
 *
 * Without [words] all of it is in [ink]. With them, the words sung are in [lit], the word being
 * sung up to where the singer is, and the rest in [ink]. That word's edge is sharp, or, with
 * [softEdge], as wide as the token says and from one colour to the other (Gradual Change,
 * ADR-0051). A word that has begun stands a little higher, and the letters of a long note swell one
 * after another (ADR-0059): they are drawn apart from the line, from its own layout, so no other
 * moves for them. All of this is read while drawing, so a moving one redraws this line and
 * recomposes nothing.
 *
 * With [fadesOut] it is one line that fades out at its column's edge rather than ending with "…",
 * and nothing of it draws outside that column (the lyrics bar's line, v0.0.9); [rtl] says which
 * edge that is.
 */
@Composable
internal fun LyricText(
    row: LyricRow,
    style: TextStyle,
    ink: () -> Color,
    lit: () -> Color,
    words: (() -> WordsNow)?,
    modifier: Modifier = Modifier,
    softEdge: Boolean = false,
    maxLines: Int = Int.MAX_VALUE,
    fadesOut: Boolean = false,
    rtl: Boolean = false,
) {
    val line = remember(row.text, row.wordRanges) { LaidOutLine(row) }
    BasicText(
        row.text,
        style = style,
        // The colour is the drawing's alone: another one asks for no new layout.
        color = { ink() },
        onTextLayout = { line.layout = it },
        maxLines = if (fadesOut) 1 else maxLines,
        softWrap = !fadesOut,
        overflow = if (fadesOut) TextOverflow.Clip else TextOverflow.Ellipsis,
        modifier = modifier
            .then(if (fadesOut) Modifier.fadeOverflow({ line.layout?.size?.width }, rtl) else Modifier)
            .drawWithContent { drawWords(line, words?.invoke(), ink(), lit(), softEdge) },
    )
}

/**
 * The line as its words stand in [now]: those that have begun each in their place, what is sung in [lit] and the rest in
 * [ink], and around them the words still to come. Each letter is drawn once; [soft] fills the word being sung with a soft edge.
 */
private fun ContentDrawScope.drawWords(line: LaidOutLine, now: WordsNow?, ink: Color, lit: Color, soft: Boolean) {
    val layout = line.layout
    val sweep = now?.sweep
    if (layout == null || now == null || sweep == null) return drawContent()
    val motion = now.motion?.takeIf { it.moves && now.height > 0f }
    val places = line.places(this, layout)
    val sung = places.sung(sweep.sungEnd)
    val begun = if (sweep.current != null) sung + 1 else sung
    // None of it is sung, or all of it is in one colour and in its place.
    if (begun == 0 || motion == null && lit == ink) return drawContent()

    val up = WordMotion.RISE * layout.layoutInput.style.fontSize.toPx() * now.height
    // Words that are as far up as they go are drawn in one; one that is still on its way has a place of its own.
    val there = if (motion == null) sung else minOf(motion.settled(now.tMs), sung)
    fun height(word: Int): Float = if (motion == null) 0f else up * motion.risen(word, now.tMs)
    if (there == places.count) {
        translate(top = -height(0)) { drawText(layout, color = lit) }
        return
    }
    if (begun < places.count) clipPath(line.begun.of(begun), ClipOp.Difference) { this@drawWords.drawContent() }
    if (there > 0) translate(top = -height(0)) { clipPath(line.there.of(there)) { drawText(layout, color = lit) } }
    for (word in there until sung) translate(top = -height(word)) { clipPath(line.word(word).all) { drawText(layout, color = lit) } }
    if (sweep.current != null) {
        val edge = if (soft) Tokens.Lyrics.sweepEdge * layout.layoutInput.style.fontSize.toPx() else 0f
        translate(top = -height(sung)) { fill(layout, line.word(sung), sweep.progress, edge, ink, lit, motion?.takeIf { it.swells(sung) }, sung, now.tMs) }
    }
}

/** The word being sung, lit up to [progress] of it; [swelling] has its letters grow as they are sung. */
private fun DrawScope.fill(layout: TextLayoutResult, word: LaidOutWord, progress: Float, edge: Float, ink: Color, lit: Color, swelling: WordMotion?, index: Int, tMs: Float) {
    word.before?.let { clipPath(it) { drawText(layout, color = lit) } }
    word.after?.let { clipPath(it) { drawText(layout, color = ink) } }
    SweepGeometry.soft(word.placed.rows, progress, edge, word.rtl).forEachIndexed { k, (row, from, to) ->
        val brush = if (edge > 0f) Brush.horizontalGradient(listOf(lit, ink), startX = from, endX = to) else null
        val until = from.roundToInt().toFloat()
        fun part(room: Box) {
            if (brush != null) {
                clipRect(room.left, room.top, room.right, room.bottom) { drawText(layout, brush, alpha = 1f) }
            } else {
                val at = until.coerceIn(room.left, room.right)
                if (at > room.left) clipRect(room.left, room.top, at, room.bottom) { drawText(layout, color = if (word.rtl) ink else lit) }
                if (at < room.right) clipRect(at, room.top, room.right, room.bottom) { drawText(layout, color = if (word.rtl) lit else ink) }
            }
        }
        if (swelling == null) {
            part(word.placed.rooms[k])
        } else {
            word.letters.forEachIndexed { i, letter ->
                if (letter.foot < row.top || letter.foot > row.bottom) return@forEachIndexed
                val size = swelling.swell(index, i, word.letters.size, tMs)
                if (size == 1f) part(letter.room) else scale(size, Offset(letter.middle, letter.foot)) { part(letter.room) }
            }
        }
    }
}

/**
 * Where the words of a laid-out line are. Each is looked up once for a layout, when it is first sung, so a frame of the
 * sweep only moves an edge.
 */
private class LaidOutLine(private val row: LyricRow) {
    /** Read while drawing: a line laid out again is drawn again. */
    var layout by mutableStateOf<TextLayoutResult?>(null)

    /** The room of the words that have begun, which is left out of the line, and of those that are as far up as they go. */
    val begun = FirstWords()
    val there = FirstWords()

    private var of: TextLayoutResult? = null
    private var places: WordPlaces? = null
    private val words = HashMap<Int, LaidOutWord>()

    /** Where the words are in [layout]. */
    fun places(scope: DrawScope, layout: TextLayoutResult): WordPlaces {
        places?.let { if (of === layout) return it }
        of = layout
        words.clear()
        begun.clear()
        there.clear()
        val rows = List(layout.lineCount) { i ->
            TextRow(layout.getLineLeft(i), layout.getLineTop(i), layout.getLineRight(i), layout.getLineBottom(i), layout.getLineBaseline(i))
        }
        val reach = with(scope) { layout.layoutInput.style.fontSize.toPx() } * REACH
        return WordPlaces(row.text, row.wordRanges, rows, reach) { layout.getBoundingBox(it).run { Box(left, top, right, bottom) } }.also { places = it }
    }

    fun word(index: Int): LaidOutWord = words.getOrPut(index) { LaidOutWord(checkNotNull(places), index, checkNotNull(of)) }

    /** The room of a line's first words, which changes only from word to word. */
    inner class FirstWords {
        private val path = Path()
        private var count = 0

        fun of(words: Int): Path {
            if (words < count) clear()
            while (count < words) path.addPath(word(count++).all)
            return path
        }

        fun clear() {
            path.reset()
            count = 0
        }
    }

    private companion object {
        /** How far letters may reach past the text's edges, in text sizes: a hook, an accent, a slanted end. */
        const val REACH = 0.3f
    }
}

/** One word of a laid-out line, as it is drawn apart from it. */
private class LaidOutWord(places: WordPlaces, index: Int, layout: TextLayoutResult) {
    val placed = places.place(index)
    val letters by lazy(LazyThreadSafetyMode.NONE) { places.letters(index, placed) }

    /** The way it reads, which in a line of two scripts is not always the line's. */
    val rtl = layout.getBidiRunDirection(places.range(index).first) == ResolvedTextDirection.Rtl
    val before = placed.before.takeIf { it.isNotEmpty() }?.let(::path)
    val after = placed.after.takeIf { it.isNotEmpty() }?.let(::path)
    val all = path(placed.before + placed.rooms + placed.after)
}

private fun path(boxes: List<Box>) = Path().apply { boxes.forEach { if (it.right > it.left) addRect(Rect(it.left, it.top, it.right, it.bottom)) } }
