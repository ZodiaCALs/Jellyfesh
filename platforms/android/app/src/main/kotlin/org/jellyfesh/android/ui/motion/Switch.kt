package org.jellyfesh.android.ui.motion

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import org.jellyfesh.android.ui.components.Coverable
import org.jellyfesh.logic.motion.Pace
import org.jellyfesh.logic.motion.Passage
import org.jellyfesh.logic.motion.Turn
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import org.jellyfesh.android.ui.theme.Jf
import androidx.compose.ui.unit.Constraints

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

    /** The room it had while it was the one: what leaves is not laid out again. */
    var room: Constraints? = null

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

    /** At the far end of [passage], where it comes from; one that comes at once is there already. */
    fun away(passage: Passage) {
        if (passage.fade == Pace.Now) return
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
        // What goes at once is not drawn once more beside it.
        if (turn.leave.fade == Pace.Now) all.remove(before)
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
 * Shows [shown], and turns to another as [turn] says: the new one is there, takes touches and keys and is read from its
 * first frame, and the one left fades away under it. A change on the way turns it round from where it is. Two values
 * with the same [key] are the same thing, which then only changes.
 *
 * Its size is that of what it shows: what leaves does not hold it. Only opacity and a layer's place move.
 */
@Composable
internal fun <T> Switch(
    shown: T,
    turn: (from: T, to: T) -> Turn,
    modifier: Modifier = Modifier,
    key: (T) -> Any? = { it },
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
                    Box(
                        // Nothing under it hears what is done to it, and what leaves is not read out.
                        Modifier.passes(item, end).then(if (item.here) Modifier.pointerInput(Unit) {} else Modifier.clearAndSetSemantics {}),
                        propagateMinConstraints = true,
                    ) { Coverable(!item.here) { content(item.value) } }
                    LaunchedEffect(item, item.turns) {
                        if (item.turns > 0) item.start(scope) { if (!item.here) state.all.remove(item) }
                    }
                }
            }
        },
        modifier = modifier,
    ) { measurables, constraints ->
        val at = state.all.indexOf(state.current)
        val placeables = measurables.mapIndexed { i, it ->
            val item = state.all.getOrNull(i)
            if (i == at) item?.room = constraints
            it.measure(item?.room ?: constraints)
        }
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

/** Where [item] is on its way. */
private fun Modifier.passes(item: Shown<*>, end: Float, origin: TransformOrigin = TransformOrigin.Center): Modifier = graphicsLayer {
    transformOrigin = origin
    translationX = item.x.value.dp.toPx() * end
    translationY = item.y.value.dp.toPx()
    scaleX = item.scale.value
    scaleY = item.scale.value
    alpha = item.alpha.value.coerceIn(0f, 1f)
}

/** Whether something that opens is there, for who has to know or turns it by hand: a finger that goes back ([peek]). */
@Stable
internal class OpensState(open: Boolean) {
    val item = Shown(Unit, Unit).also { it.here = open }

    /** Any of it shows. */
    var there by mutableStateOf(open)

    /** It is open and at rest: nothing under it is seen. */
    var rests by mutableStateOf(open)

    fun peek(turn: Turn, share: Float) {
        rests = false
        item.x.set(turn.leave.dx * share)
        item.y.set(turn.leave.dy * share)
        item.scale.set(1f - (1f - turn.leave.scale) * share)
        item.alpha.set(1f - share)
    }

    fun release(turn: Turn) = item.turn(turn.enter)
}

/** What opens and closes, as [turn] says: composed while any of it shows. Until it opens it is nothing at all. */
@Composable
internal fun Opens(
    open: Boolean,
    turn: Turn,
    modifier: Modifier = Modifier,
    state: OpensState = remember { OpensState(open) },
    origin: TransformOrigin = TransformOrigin.Center,
    content: @Composable () -> Unit,
) {
    if (!open && !state.there) return
    val scope = rememberCoroutineScope()
    val item = state.item
    if (!state.there) {
        item.away(turn.enter)
        state.there = true
    }
    if (open != item.here) {
        item.here = open
        item.turn(if (open) turn.enter else turn.leave)
        if (!open) state.rests = false
        if (!open && turn.leave.fade == Pace.Now) {
            state.there = false
            return
        }
    }
    LaunchedEffect(item.turns) {
        if (item.turns > 0) item.start(scope) { if (item.here) state.rests = true else state.there = false }
    }
    val end = if (LocalLayoutDirection.current == LayoutDirection.Rtl) -1f else 1f
    Box(modifier.passes(item, end, origin), propagateMinConstraints = true) { Coverable(!open, content) }
}

/**
 * A menu, a popover or a tip in a window of its own at [place]: it grows out of the corner at what opened it ([origin])
 * and fades away again. [focusable]: it has the keys while it is open, and Back or a touch outside asks to close it.
 */
@Composable
internal fun Popover(open: Boolean, place: PopupPositionProvider, origin: TransformOrigin, focusable: Boolean = false, onClose: (() -> Unit)? = null, content: @Composable () -> Unit) {
    val state = remember { OpensState(open = false) }
    if (!open && !state.there) return
    Popup(place, onDismissRequest = onClose, properties = PopupProperties(focusable = focusable && open)) {
        Opens(open, Jf.effects.moves.popup, state = state, origin = origin, content = content)
    }
}
