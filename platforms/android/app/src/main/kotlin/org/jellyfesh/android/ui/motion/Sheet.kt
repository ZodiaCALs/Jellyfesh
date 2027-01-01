package org.jellyfesh.android.ui.motion

import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import java.util.concurrent.CancellationException
import kotlinx.coroutines.CoroutineScope
import org.jellyfesh.android.ui.components.Coverable
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.logic.motion.Moves
import org.jellyfesh.logic.motion.SheetDrag

/**
 * A sheet at the window's lower edge: how far down it is, which its movement sets, or the finger that holds it. Where
 * nothing travels it stays where it rests and fades.
 */
@Stable
internal class SheetState(private val scope: CoroutineScope, open: Boolean) {
    var moves: Moves? = null

    /** 0 where it rests, 1 below the edge. */
    val down = Glide(if (open) 0f else 1f)

    /** How much of it shows; always all of it where it travels. */
    val alpha = Glide(if (open) 1f else 0f)
    var height by mutableIntStateOf(0)
    var there by mutableStateOf(open)
    private var open = open

    /** Whether it has only just come up: what is in it came with it. */
    fun fresh(): Boolean = down.running || down.value > 0f || !alpha.running && alpha.value < 1f

    fun show(open: Boolean) {
        val moves = moves ?: return
        if (open == this.open) return
        this.open = open
        if (moves.travels) {
            alpha.set(1f)
            if (open) up(moves) else down.go(scope, 1f, moves.sheetOut) { there = false }
        } else {
            down.set(0f)
            alpha.go(scope, if (open) 1f else 0f, if (open) moves.dim else moves.undim) { if (!open) there = false }
        }
    }

    private fun up(moves: Moves) = down.go(scope, 0f, moves.sheet)

    /** The finger moved it by [pixels], down being more than 0: how much of that it took. */
    fun drag(pixels: Float): Float {
        if (height == 0 || moves?.travels != true || !open) return 0f
        val before = down.value
        down.set(SheetDrag.at(before, pixels / height))
        return (down.value - before) * height
    }

    /** The finger let go, at [velocity] in pixels a second: it goes down, which [onDown] hears, or comes back up. */
    fun letGo(velocity: Float, onDown: () -> Unit) {
        val moves = moves ?: return
        if (down.value == 0f || !open) return
        if (SheetDrag.closes(down.value, if (height == 0) 0f else velocity / height)) onDown() else up(moves)
    }

    fun letGo(onDown: () -> Unit) = letGo(0f, onDown)
}

@Composable
internal fun rememberSheetState(open: Boolean): SheetState {
    val scope = rememberCoroutineScope()
    return remember { SheetState(scope, open) }
}

/** What comes up from the lower edge while it is [open]; [onDown]: a finger took it down. */
@Composable
internal fun Sheet(open: Boolean, state: SheetState, onDown: () -> Unit, content: @Composable () -> Unit) {
    state.moves = Jf.effects.moves
    if (open) state.there = true
    LaunchedEffect(open) { state.show(open) }
    if (!state.there) return
    val closed by rememberUpdatedState(onDown)
    val drags = remember(state) { SheetDrags(state) { closed() } }
    Box(
        Modifier
            .onSizeChanged { state.height = it.height }
            .graphicsLayer {
                // Until it has been laid out nobody knows how far down below the edge is.
                translationY = state.down.value * size.height
                alpha = if (size.height == 0f) 0f else state.alpha.value
            }
            .nestedScroll(drags)
            .draggable(rememberDraggableState { state.drag(it) }, Orientation.Vertical, onDragStopped = { state.letGo(it) { closed() } }),
    ) { Coverable(!open, content) }
}

/** What is in a sheet scrolls first; past its top the finger has the sheet itself, and gives it back before it scrolls again. */
private class SheetDrags(private val state: SheetState, private val onDown: () -> Unit) : NestedScrollConnection {
    override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset =
        if (available.y < 0f && state.down.value > 0f && source == NestedScrollSource.UserInput) Offset(0f, state.drag(available.y)) else Offset.Zero

    override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset =
        if (available.y > 0f && source == NestedScrollSource.UserInput) Offset(0f, state.drag(available.y)) else Offset.Zero

    override suspend fun onPreFling(available: Velocity): Velocity {
        if (state.down.value == 0f || state.down.running) return Velocity.Zero
        state.letGo(available.y, onDown)
        return available
    }
}

/** Back closes the sheet: a gesture takes it along (Android 14 and later), a button sends it down. */
@Composable
internal fun SheetBack(enabled: Boolean, state: SheetState, onBack: () -> Unit) {
    val back by rememberUpdatedState(onBack)
    PredictiveBackHandler(enabled) { progress ->
        try {
            var last = 0f
            progress.collect { event ->
                state.drag((event.progress - last) * SheetDrag.BACK * state.height)
                last = event.progress
            }
            back()
        } catch (stopped: CancellationException) {
            state.letGo(0f) {}
            throw stopped
        }
    }
}
