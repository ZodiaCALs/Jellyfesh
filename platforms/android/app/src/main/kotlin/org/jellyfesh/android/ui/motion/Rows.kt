package org.jellyfesh.android.ui.motion

import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.GraphicsLayerScope
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.node.LayoutModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.invalidatePlacement
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntOffset
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.logic.motion.Moves
import org.jellyfesh.logic.motion.Pace

// Rows that are added, taken away or moved, and one that is dragged (docs/ui.md, "Movement"). The list is laid out as it
// will be, at once; where a row is drawn follows it there.

/** How a list's rows come, make room and go. The same for all of them, so that a row costs the list one modifier. */
@Immutable
internal class RowMoves(val come: FiniteAnimationSpec<Float>?, val room: FiniteAnimationSpec<IntOffset>?, val go: FiniteAnimationSpec<Float>?)

/** [comes]: a row that is new fades in. Not in a list that is read page by page, whose rows are new as it scrolls. */
@Composable
internal fun rememberRowMoves(comes: Boolean = true): RowMoves {
    val moves = Jf.effects.moves
    fun <T> Pace.orNone(): FiniteAnimationSpec<T>? = if (this == Pace.Now) null else spec()
    return remember(moves, comes) { RowMoves(if (comes) moves.rowIn.orNone() else null, moves.rows.orNone(), moves.rowOut.orNone()) }
}

/** This row of the list moves as [rows] says; [still] while the list's order follows what a finger did already. */
internal fun LazyItemScope.glides(rows: RowMoves, still: Boolean = false): Modifier = Modifier.animateItem(rows.come, if (still) null else rows.room, rows.go)

/**
 * Whether the list is laid out by a finger: while it holds a row ([held]), and for the frame in which a drop is laid out.
 * The rows are where the finger left them then, and glide from there themselves ([makesRoom]).
 */
@Composable
internal fun underFinger(held: Any?): Boolean {
    val last = remember { arrayOfNulls<Any>(1) }
    var dropped by remember { mutableStateOf(false) }
    if (held == null && last[0] != null) dropped = true
    last[0] = held
    if (dropped) {
        LaunchedEffect(Unit) {
            repeat(2) { withFrameNanos { } }
            dropped = false
        }
    }
    return held != null || dropped
}

/**
 * Row [index] of a list in which one is being dragged: [shift] pixels from its place, which it glides to, or exactly
 * there while the finger has it ([held]). Dropped, a row that has another place now ([rowPx] apart) glides there from
 * where it was. The one that is held is a little larger.
 */
@Composable
internal fun Modifier.makesRoom(index: Int, shift: Float, held: Boolean, rowPx: Float): Modifier =
    this then RoomElement(index, shift, held, rowPx, Jf.effects.moves)

private data class RoomElement(val index: Int, val shift: Float, val held: Boolean, val rowPx: Float, val moves: Moves) : ModifierNodeElement<RoomNode>() {
    override fun create() = RoomNode(index, shift, held)

    override fun update(node: RoomNode) = node.become(index, shift, held, rowPx, moves)
}

private class RoomNode(private var index: Int, private var shift: Float, private var held: Boolean) : Modifier.Node(), LayoutModifierNode {
    // Made for the rows that a finger moved; the others stay as cheap as they were.
    private var y: Glide? = null
    private var grown: Glide? = null
    private val layer: GraphicsLayerScope.() -> Unit = {
        translationY = y?.value ?: 0f
        scaleX = grown?.value ?: 1f
        scaleY = scaleX
    }

    fun become(index: Int, shift: Float, held: Boolean, rowPx: Float, moves: Moves) {
        val slots = this.index - index
        val before = this.shift
        val was = this.held
        this.index = index
        this.shift = shift
        this.held = held
        if (before == shift && was == held) return
        if (y == null) {
            y = Glide(0f, REST_PX)
            grown = Glide(1f)
            invalidatePlacement()
        }
        val y = y ?: return
        if (!isAttached) return
        if (held) {
            y.set(shift)
        } else {
            // Its place moved under it: it is drawn where it was, and goes on from there.
            if (slots != 0) y.set(y.value + slots * rowPx)
            y.go(coroutineScope, shift, moves.rows)
        }
        if (held != was) grown?.go(coroutineScope, if (held) moves.dragScale else 1f, moves.rows)
    }

    override fun MeasureScope.measure(measurable: Measurable, constraints: Constraints): MeasureResult {
        val placeable = measurable.measure(constraints)
        return layout(placeable.width, placeable.height) { if (y == null) placeable.place(0, 0) else placeable.placeWithLayer(0, 0, layerBlock = layer) }
    }
}

/** What is left of a way in pixels when it counts as done. */
private const val REST_PX = 0.5f
