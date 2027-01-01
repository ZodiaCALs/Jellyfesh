package org.jellyfesh.android.ui.motion

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import org.jellyfesh.android.ui.components.Coverable
import org.jellyfesh.logic.motion.Passage
import org.jellyfesh.logic.motion.Turn

/** One of the things a [Switch] has on screen: the one there is, or one on its way out. */
@Stable
internal class Shown<T>(val id: Any, value: T) {
    var value by mutableStateOf(value)
    val x = Glide(0f, REST_DP)
    val y = Glide(0f, REST_DP)
    val scale = Glide(1f)
    val alpha = Glide(1f)

    /** The one the switch shows; the others leave. */
    var here by mutableStateOf(true)

    /** How it comes or goes now, and a count that tells one turn from the next. */
    var passage = Passage.Now
        private set
    var turns by mutableIntStateOf(0)
        private set

    /** Another turn for it, from wherever it is. */
    fun turn(passage: Passage) {
        this.passage = passage
        turns++
    }

    /** At the far end of [passage], where it comes from. */
    fun away(passage: Passage) {
        x.set(passage.dx)
        y.set(passage.dy)
        scale.set(passage.scale)
        alpha.set(0f)
    }

    /** From wherever it is to its place, or to the far end of its passage. */
    fun start(scope: CoroutineScope, there: () -> Unit) {
        val p = passage
        x.go(scope, if (here) 0f else p.dx, p.travel)
        y.go(scope, if (here) 0f else p.dy, p.travel)
        scale.go(scope, if (here) 1f else p.scale, p.travel)
        alpha.go(scope, if (here) 1f else 0f, p.fade, then = there)
    }
}

/** What a [Switch] shows, for who turns it by hand: a finger that goes back ([peek]). */
@Stable
internal class SwitchState<T>(first: T, id: Any) {
    val all = mutableStateListOf(Shown(id, first))
    var current by mutableStateOf(all.first())
        private set
    private var peeked: Shown<T>? = null

    /** Something else is there from now on. While composing. */
    fun change(value: T, id: Any, turn: Turn) {
        val before = current
        before.here = false
        before.turn(turn.leave)
        // One still on its way out turns round from where it is, and one a finger brought goes on from there.
        val next = all.firstOrNull { it.id == id } ?: Shown(id, value).also {
            it.away(turn.enter)
            all += it
        }
        next.value = value
        next.here = true
        next.turn(turn.enter)
        current = next
        peeked = null
    }

    /** What lies underneath, [share] of the way in: the finger has it. */
    fun peek(value: T, id: Any, turn: Turn, share: Float) {
        val under = peeked ?: (all.firstOrNull { it.id == id } ?: Shown(id, value).also { all.add(0, it) }).also {
            it.here = false
            peeked = it
        }
        val left = 1f - share
        under.x.set(turn.enter.dx * left)
        under.y.set(turn.enter.dy * left)
        under.scale.set(1f - (1f - turn.enter.scale) * left)
        under.alpha.set(share)
        with(current) {
            x.set(turn.leave.dx * share)
            y.set(turn.leave.dy * share)
            scale.set(1f - (1f - turn.leave.scale) * share)
            alpha.set(left)
        }
    }

    /** The finger let go without going back: everything is where it was. */
    fun release(turn: Turn) {
        peeked?.turn(turn.leave)
        peeked = null
        current.turn(turn.enter)
    }
}

/**
 * What stands over the sections of a panel (its tabs) and stays while the section under it changes: everything down to
 * the lower edge of the thing that [stays].
 */
internal class Stays {
    /** What the tabs are in, and the last of what stays. */
    var panel: LayoutCoordinates? = null
    var edge: LayoutCoordinates? = null
    val paint = Paint()
}

private val LocalStays = staticCompositionLocalOf<Stays?> { null }

/** Down to its lower edge nothing moves when the section of this panel changes ([Switch]'s `tabs`). */
@Composable
internal fun Modifier.stays(): Modifier {
    val stays = LocalStays.current ?: return this
    return onPlaced { stays.edge = it }
}

/**
 * Shows [shown], and turns to another as [turn] says: the new one is there, takes touches and keys and is read from its
 * first frame, and the one left fades away under it. A change on the way turns it round from where it is. Two values
 * with the same [key] are the same thing, which then only changes.
 *
 * Its size is that of what it shows: what leaves does not hold it. Only opacity and a place while drawing move. With
 * [tabs], each of them has the panel's tabs at its top, where [stays] marks them: those of the new one are there at
 * once, and only what is under them comes and goes.
 */
@Composable
internal fun <T> Switch(
    shown: T,
    turn: (from: T, to: T) -> Turn,
    modifier: Modifier = Modifier,
    key: (T) -> Any? = { it },
    tabs: Boolean = false,
    alignment: Alignment = Alignment.TopStart,
    state: SwitchState<T> = remember { SwitchState(shown, key(shown) ?: Unit) },
    content: @Composable (T) -> Unit,
) {
    val id = key(shown) ?: Unit
    if (state.current.id == id) {
        state.current.value = shown
    } else {
        state.change(shown, id, turn(state.current.value, shown))
    }
    val scope = rememberCoroutineScope()
    val end = if (LocalLayoutDirection.current == LayoutDirection.Rtl) -1f else 1f
    Layout(
        content = {
            state.all.forEach { item ->
                key(item.id) {
                    val stays = remember { if (tabs) Stays() else null }
                    Box(
                        (if (stays != null) Modifier.passesUnder(item, stays, end) else Modifier.passes(item, end))
                            // Nothing under it hears what is done to it, and what leaves is not read out.
                            .then(if (item.here) Modifier.pointerInput(Unit) {} else Modifier.clearAndSetSemantics {}),
                        propagateMinConstraints = true,
                    ) {
                        Coverable(!item.here) { CompositionLocalProvider(LocalStays provides stays) { content(item.value) } }
                    }
                    LaunchedEffect(item, item.turns) {
                        if (item.turns > 0) item.start(scope) { if (!item.here) state.all.remove(item) }
                    }
                }
            }
        },
        modifier = modifier,
    ) { measurables, constraints ->
        val placeables = measurables.map { it.measure(constraints) }
        val at = state.all.indexOf(state.current)
        val there = placeables.getOrNull(at) ?: placeables.lastOrNull()
        val size = IntSize(there?.width ?: constraints.minWidth, there?.height ?: constraints.minHeight)
        layout(size.width, size.height) {
            placeables.forEachIndexed { i, item ->
                // What is there has the touches, also where what leaves was composed after it.
                item.place(alignment.align(IntSize(item.width, item.height), size, layoutDirection), if (i == at) 1f else 0f)
            }
        }
    }
}

/** Where [item] is on its way, as a layer: the whole of it moves. */
private fun Modifier.passes(item: Shown<*>, end: Float): Modifier = graphicsLayer {
    translationX = item.x.value.dp.toPx() * end
    translationY = item.y.value.dp.toPx()
    scaleX = item.scale.value
    scaleY = item.scale.value
    alpha = item.alpha.value.coerceIn(0f, 1f)
}

/** The same for what is under the edge that [stays]; what is above it is the new one's alone, at rest. */
private fun Modifier.passesUnder(item: Shown<*>, stays: Stays, end: Float): Modifier = onPlaced { stays.panel = it }.drawWithContent {
    val x = item.x.value.dp.toPx() * end
    val y = item.y.value.dp.toPx()
    val alpha = item.alpha.value.coerceIn(0f, 1f)
    if (item.here && x == 0f && y == 0f && alpha == 1f) {
        drawContent()
        return@drawWithContent
    }
    val panel = stays.panel?.takeIf { it.isAttached }
    val tabs = stays.edge?.takeIf { it.isAttached }
    val edge = if (panel == null || tabs == null) 0f else panel.localPositionOf(tabs, Offset(0f, tabs.size.height.toFloat())).y.coerceIn(0f, size.height)
    if (item.here && edge > 0f) clipRect(bottom = edge) { this@drawWithContent.drawContent() }
    if (alpha <= 0f) return@drawWithContent
    stays.paint.alpha = alpha
    if (alpha < 1f) drawIntoCanvas { it.saveLayer(Rect(0f, edge, size.width, size.height), stays.paint) }
    clipRect(top = edge) { translate(x, y) { this@drawWithContent.drawContent() } }
    if (alpha < 1f) drawIntoCanvas { it.restore() }
}

/** What opens and closes, as [turn] says: composed while any of it shows. */
@Composable
internal fun Opens(open: Boolean, turn: Turn, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val scope = rememberCoroutineScope()
    val item = remember { Shown(Unit, Unit).also { it.here = open } }
    var there by remember { mutableStateOf(open) }
    if (open && !there) {
        item.away(turn.enter)
        there = true
    }
    if (open != item.here) {
        item.here = open
        item.turn(if (open) turn.enter else turn.leave)
    }
    LaunchedEffect(item.turns) { if (item.turns > 0) item.start(scope) { if (!item.here) there = false } }
    if (!there) return
    val end = if (LocalLayoutDirection.current == LayoutDirection.Rtl) -1f else 1f
    Box(modifier.passes(item, end), propagateMinConstraints = true) { Coverable(!open, content) }
}
