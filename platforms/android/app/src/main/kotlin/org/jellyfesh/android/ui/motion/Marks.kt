package org.jellyfesh.android.ui.motion

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.shadowOf
import org.jellyfesh.logic.motion.Pace

/**
 * The mark of what is chosen in a row or a list: one thing behind the choices that glides from the last one to the next
 * (docs/ui.md, "Movement"). The chosen one says where it is ([marked]), and what the choices are in draws the mark
 * there ([marks], [MarkThumb]). Only drawing follows it: a choice composes the choices once and lays nothing out again.
 */
@Stable
internal class MarkState(private val scope: CoroutineScope) {
    var pace: Pace = Pace.Now

    private var track: LayoutCoordinates? = null
    private var chosen: LayoutCoordinates? = null
    private var key: Any? = null

    /** Where the mark set out from, how much of its way is done, and where it was drawn last. */
    private var from = Rect.Zero
    private val way = Glide(1f)
    private var last = Rect.Zero

    /** Counts what was laid out, which the drawing follows. */
    private var laid by mutableIntStateOf(0)

    // These two are told while the choices are being placed, and read nothing for that: a count that is read there would
    // have them placed again for its own change, in every frame and for good.

    /** What the mark is drawn in. */
    fun track(at: LayoutCoordinates) {
        track = at
        Snapshot.withoutReadObservation { laid++ }
    }

    /** The choice [key] is the one, and is here. */
    fun placed(key: Any?, at: LayoutCoordinates) {
        Snapshot.withoutReadObservation {
            if (chosen != null && this.key != key && !last.isEmpty) {
                from = last
                way.set(0f)
                way.go(scope, 1f, pace)
            }
            laid++
        }
        this.key = key
        chosen = at
    }

    /** None of the choices is the one: the next that is has its mark at once. */
    fun clear() {
        if (chosen == null) return
        chosen = null
        last = Rect.Zero
        laid++
    }

    /** Where the mark is now: nowhere while nothing is chosen. For drawing, which then follows it. */
    fun rect(): Rect {
        laid
        val track = track?.takeIf { it.isAttached } ?: return Rect.Zero
        val chosen = chosen?.takeIf { it.isAttached } ?: return Rect.Zero
        val to = track.localBoundingBoxOf(chosen, clipBounds = false)
        last = way.value.let { if (it == 1f) to else lerp(from, to, it) }
        return last
    }

    /** What of the chosen one its list shows, at rest: a mark is cut with what it marks. */
    fun seen(): Rect? {
        val track = track?.takeIf { it.isAttached } ?: return null
        return if (way.value != 1f) null else chosen?.takeIf { it.isAttached }?.let { track.localBoundingBoxOf(it) }
    }
}

@Composable
internal fun rememberMark(): MarkState {
    val scope = rememberCoroutineScope()
    val mark = remember { MarkState(scope) }
    val pace = Jf.effects.moves.mark
    SideEffect { mark.pace = pace }
    return mark
}

/** The choice [key], which is the one: the mark goes where this is. */
internal fun Modifier.marked(mark: MarkState, key: Any?): Modifier = onPlaced { mark.placed(key, it) }

/**
 * Draws the mark behind the choices in this, [radius] round at its corners (half its height where null). [shows] is
 * false while none of them is chosen. A list that scrolls in it says how far ([scrolled]), and its mark is cut with its rows.
 */
internal fun Modifier.marks(mark: MarkState, color: Color, radius: Dp? = null, shows: Boolean = true, scrolled: (() -> Int)? = null): Modifier =
    onPlaced { mark.track(it) }.drawBehind {
        if (!shows) {
            mark.clear()
            return@drawBehind
        }
        scrolled?.invoke()
        val at = mark.rect()
        if (at.isEmpty) return@drawBehind
        val round = CornerRadius(minOf(radius?.toPx() ?: Float.MAX_VALUE, at.height / 2f))
        val seen = (if (scrolled == null) null else mark.seen()) ?: size.toRect()
        clipRect(seen.left, seen.top, seen.right, seen.bottom) { drawRoundRect(color, at.topLeft, at.size, round) }
    }

private fun Size.toRect() = Rect(Offset.Zero, this)

/**
 * The raised mark of a track of choices: a capsule of [fill] with its [edge] and its shadow. It is as large as the
 * track and draws in it where the chosen one is.
 */
@Composable
internal fun MarkThumb(mark: MarkState, fill: Color, edge: Color, modifier: Modifier = Modifier) {
    val shadow = shadowOf(1)
    Box(
        modifier
            .onPlaced { mark.track(it) }
            .graphicsLayer {
                shape = Capsule(mark.rect())
                shadowElevation = shadow.elevation.toPx()
                ambientShadowColor = shadow.ambient
                spotShadowColor = shadow.spot
            }
            .drawBehind {
                val at = mark.rect()
                if (at.isEmpty) return@drawBehind
                drawRoundRect(fill, at.topLeft, at.size, CornerRadius(at.height / 2f))
                val line = 1.dp.toPx()
                val inner = at.deflate(line / 2f)
                drawRoundRect(edge, inner.topLeft, inner.size, CornerRadius(inner.height / 2f), style = Stroke(line))
            },
    )
}

/** A capsule somewhere in what it is the shape of. */
private data class Capsule(val at: Rect) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline =
        Outline.Rounded(RoundRect(at, CornerRadius(at.height / 2f)))
}
