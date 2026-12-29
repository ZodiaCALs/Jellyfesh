package org.jellyfesh.android.ui.player

import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.style.ResolvedTextDirection
import androidx.compose.ui.text.style.TextOverflow
import org.jellyfesh.logic.lyrics.Box
import org.jellyfesh.logic.lyrics.LyricRow
import org.jellyfesh.logic.lyrics.Sweep
import org.jellyfesh.logic.lyrics.SweepGeometry
import org.jellyfesh.tokens.Tokens
import kotlin.math.roundToInt

/**
 * The words of a lyric line, one text laid out once: to come, being sung or sung, it is drawn from
 * the same layout, so becoming the current line changes its colours and nothing else (v0.1.2; the
 * same breaks, the same height, every letter in its place).
 *
 * Without a [sweep] all of it is in [ink]. With one, the words sung are in [lit], the word being
 * sung up to where the singer is, and the rest in [ink]. That word's edge is sharp, or, with
 * [softEdge], as wide as the token says and from one colour to the other (Gradual Change,
 * ADR-0051). The sweep and both colours are read while drawing, so a moving one redraws this line
 * and recomposes nothing.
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
    sweep: (() -> Sweep)?,
    modifier: Modifier = Modifier,
    softEdge: Boolean = false,
    maxLines: Int = Int.MAX_VALUE,
    fadesOut: Boolean = false,
    rtl: Boolean = false,
) {
    val words = remember(row.text) { LaidOutWords() }
    BasicText(
        row.text,
        style = style,
        // The colour is the drawing's alone: another one asks for no new layout.
        color = { ink() },
        onTextLayout = { words.layout = it },
        maxLines = if (fadesOut) 1 else maxLines,
        softWrap = !fadesOut,
        overflow = if (fadesOut) TextOverflow.Clip else TextOverflow.Ellipsis,
        modifier = modifier
            .then(if (fadesOut) Modifier.fadeOverflow({ words.layout?.size?.width }, rtl) else Modifier)
            .drawWithContent { drawSung(words, sweep?.invoke(), ink(), lit(), softEdge) },
    )
}

/** The text in [ink], the part [sweep] says is sung in [lit], each letter drawn once; [soft] fills the word being sung with a soft edge. */
private fun ContentDrawScope.drawSung(words: LaidOutWords, sweep: Sweep?, ink: Color, lit: Color, soft: Boolean) {
    val layout = words.layout
    when {
        layout == null || sweep == null || lit == ink || (sweep.sungEnd == 0 && sweep.progress <= 0f) -> drawContent()
        sweep.sungEnd >= layout.layoutInput.text.length -> drawText(layout, color = lit)
        else -> {
            words.find(layout, sweep)
            val edge = if (soft) Tokens.Lyrics.sweepEdge * layout.layoutInput.style.fontSize.toPx() else 0f
            if (edge > 0f && sweep.current != null) {
                clipPath(words.reached, ClipOp.Difference) { this@drawSung.drawContent() }
                if (!words.sung.isEmpty) clipPath(words.sung) { drawText(layout, color = lit) }
                SweepGeometry.soft(words.word, sweep.progress, edge, words.rtl).forEach { (box, from, to) ->
                    clipRect(box.left, box.top, box.right, box.bottom) {
                        drawText(layout, Brush.horizontalGradient(listOf(lit, ink), startX = from, endX = to), alpha = 1f)
                    }
                }
            } else {
                val area = words.litBy(sweep.progress)
                clipPath(area, ClipOp.Difference) { this@drawSung.drawContent() }
                clipPath(area) { drawText(layout, color = lit) }
            }
        }
    }
}

/**
 * Where the words of a laid-out line are. What stays the same while one word is sung (the words
 * before it, its own boxes) is worked out once a word, so a frame of the sweep only moves an edge.
 * Every side is on a whole pixel: half of one would be drawn twice, and paler.
 */
private class LaidOutWords {
    /** Read while drawing: a line laid out again is drawn again. */
    var layout by mutableStateOf<TextLayoutResult?>(null)

    /** Everything before the word being sung. */
    val sung = Path()

    /** That, and the word being sung. */
    val reached = Path()

    /** The word being sung, a box for each row it is on. */
    var word: List<Box> = emptyList()
        private set

    /** The way that word reads, which in a line of two scripts is not always the line's. */
    var rtl = false
        private set

    private val area = Path()
    private var of: TextLayoutResult? = null
    private var sungEnd = -1
    private var current: IntRange? = null

    /** Finds the words of [sweep] in [layout], if they are not the ones found last. */
    fun find(layout: TextLayoutResult, sweep: Sweep) {
        if (layout === of && sweep.sungEnd == sungEnd && sweep.current == current) return
        of = layout
        sungEnd = sweep.sungEnd
        current = sweep.current
        val length = layout.layoutInput.text.length
        fun boxes(range: IntRange) = range.map { layout.getBoundingBox(it) }.map { Box(it.left, it.top, it.right, it.bottom) }
        val range = sweep.current?.let { it.first..minOf(it.last, length - 1) } ?: IntRange.EMPTY
        word = SweepGeometry.rows(boxes(range)).map(::whole)
        rtl = !range.isEmpty() && layout.getBidiRunDirection(range.first) == ResolvedTextDirection.Rtl
        sung.reset()
        SweepGeometry.runs(boxes(0 until sungEnd.coerceIn(0, length))).forEach { sung.add(whole(it)) }
        reached.reset()
        reached.addPath(sung)
        word.forEach(reached::add)
    }

    /** What is sung at [progress] of the word: a sharp edge. */
    fun litBy(progress: Float): Path {
        area.reset()
        area.addPath(sung)
        SweepGeometry.lit(word, progress, rtl).map(::whole).forEach(area::add)
        return area
    }

    private fun whole(box: Box) = Box(
        box.left.roundToInt().toFloat(),
        box.top.roundToInt().toFloat(),
        box.right.roundToInt().toFloat(),
        box.bottom.roundToInt().toFloat(),
    )
}

private fun Path.add(box: Box) {
    if (box.right > box.left) addRect(Rect(box.left, box.top, box.right, box.bottom))
}
