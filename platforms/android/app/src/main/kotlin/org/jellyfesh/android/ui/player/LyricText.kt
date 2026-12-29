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
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.style.ResolvedTextDirection
import androidx.compose.ui.text.style.TextOverflow
import org.jellyfesh.logic.lyrics.Box
import org.jellyfesh.logic.lyrics.LyricRow
import org.jellyfesh.logic.lyrics.Sweep
import org.jellyfesh.logic.lyrics.SweepGeometry
import kotlin.math.roundToInt

/**
 * The words of a lyric line, one text laid out once: to come, being sung or sung, it is drawn from
 * the same layout, so becoming the current line changes its colours and nothing else (v0.1.2; the
 * same breaks, the same height, every letter in its place).
 *
 * Without a [sweep] all of it is in [ink]. With one, the words sung are in [lit], the word being
 * sung up to where the singer is, and the rest in [ink]. The sweep is read while drawing, so a
 * moving one redraws this line and recomposes nothing.
 *
 * With [fadesOut] it is one line that fades out at its column's edge rather than ending with "…",
 * and nothing of it draws outside that column (the lyrics bar's line, v0.0.9); [rtl] says which
 * edge that is.
 */
@Composable
internal fun LyricText(
    row: LyricRow,
    style: TextStyle,
    ink: Color,
    lit: Color,
    sweep: (() -> Sweep)?,
    modifier: Modifier = Modifier,
    maxLines: Int = Int.MAX_VALUE,
    fadesOut: Boolean = false,
    rtl: Boolean = false,
) {
    val words = remember(row.text) { LaidOutWords() }
    BasicText(
        row.text,
        style = style,
        // The colour is the drawing's alone: another one asks for no new layout.
        color = { ink },
        onTextLayout = { words.layout = it },
        maxLines = if (fadesOut) 1 else maxLines,
        softWrap = !fadesOut,
        overflow = if (fadesOut) TextOverflow.Clip else TextOverflow.Ellipsis,
        modifier = modifier
            .then(if (fadesOut) Modifier.fadeOverflow({ words.layout?.size?.width }, rtl) else Modifier)
            .drawWithContent { drawSung(words, sweep?.invoke(), lit) },
    )
}

/** The text in its own ink, and the part [sweep] says is sung in [lit], each letter drawn once. */
private fun ContentDrawScope.drawSung(words: LaidOutWords, sweep: Sweep?, lit: Color) {
    val layout = words.layout
    when {
        layout == null || sweep == null || (sweep.sungEnd == 0 && sweep.progress <= 0f) -> drawContent()
        sweep.sungEnd >= layout.layoutInput.text.length -> drawText(layout, color = lit)
        else -> {
            val sung = words.sung(layout, sweep)
            clipPath(sung, ClipOp.Difference) { this@drawSung.drawContent() }
            clipPath(sung) { drawText(layout, color = lit) }
        }
    }
}

/**
 * Where the words of a laid-out line are. What stays the same while one word is sung (the words
 * before it, its own boxes) is worked out once a word, so a frame of the sweep only moves an edge.
 */
private class LaidOutWords {
    /** Read while drawing: a line laid out again is drawn again. */
    var layout by mutableStateOf<TextLayoutResult?>(null)

    private val area = Path()
    private var of: TextLayoutResult? = null
    private var sungEnd = -1
    private var before = Path()
    private var word: IntRange? = null
    private var boxes: List<Box> = emptyList()
    private var rtl = false

    /** The part of [layout] that is sung by [sweep]. */
    fun sung(layout: TextLayoutResult, sweep: Sweep): Path {
        val length = layout.layoutInput.text.length
        if (layout !== of) {
            of = layout
            sungEnd = -1
            word = null
        }
        if (sweep.sungEnd != sungEnd) {
            sungEnd = sweep.sungEnd
            before = layout.getPathForRange(0, sungEnd.coerceIn(0, length))
        }
        if (sweep.current != word) {
            word = sweep.current
            val range = sweep.current?.let { it.first..minOf(it.last, length - 1) } ?: IntRange.EMPTY
            boxes = SweepGeometry.rows(range.map { layout.getBoundingBox(it) }.map { Box(it.left, it.top, it.right, it.bottom) })
            // The way this word reads, which in a line of two scripts is not always the line's.
            rtl = !range.isEmpty() && layout.getBidiRunDirection(range.first) == ResolvedTextDirection.Rtl
        }
        area.reset()
        area.addPath(before)
        SweepGeometry.lit(boxes, sweep.progress, rtl).forEach {
            // The moving edge on a whole pixel: half of one would be drawn twice, and paler.
            val left = if (rtl) it.left.roundToInt().toFloat() else it.left
            val right = if (rtl) it.right else it.right.roundToInt().toFloat()
            if (right > left) area.addRect(Rect(left, it.top, right, it.bottom))
        }
        return area
    }
}
