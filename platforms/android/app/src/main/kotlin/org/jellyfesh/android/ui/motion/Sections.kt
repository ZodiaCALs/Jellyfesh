package org.jellyfesh.android.ui.motion

import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.Constraints
import kotlinx.coroutines.launch
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.logic.motion.PageTurns
import kotlinx.coroutines.CoroutineScope
import org.jellyfesh.logic.motion.Pace

/**
 * The top of a panel whose sections change under it: its title and its tabs. It is there once, over the lists of the
 * sections, and scrolls away with the list that is shown, which leaves room for it ([SectionRoom]) and says how far it
 * is ([follow]).
 */
@Stable
internal class SectionTop(private val scope: CoroutineScope) {
    /** How high it is, in pixels. */
    var height by mutableIntStateOf(0)

    private var list by mutableStateOf<ScrollableState?>(null)
    private var offset: () -> Int = { 0 }

    /** How far up the last section left it, and how much of the way to where the new one wants it is done. */
    private var from = 0
    private val way = Glide(1f)

    /** What it scrolls with. */
    val scrolls: ScrollableState? get() = list

    /** Where the top of it is: 0, or so far above the panel's top. */
    fun place(): Int {
        val to = offset().coerceIn(-height, 0)
        val share = way.value
        return if (share == 1f) to else (from + (to - from) * share).toInt()
    }

    /** The list of the section that is shown now: the top goes to where it is scrolled to, at [pace] when another's was before. */
    fun follow(list: ScrollableState, pace: Pace, offset: () -> Int) {
        if (this.list === list) return
        val first = this.list == null
        from = place()
        this.offset = offset
        this.list = list
        way.set(1f)
        if (!first && place() != from) {
            way.set(0f)
            way.go(scope, 1f, pace)
        }
    }

    /**
     * How far a section that shows for the first time is scrolled: the top stays where it is. Asked while composing, which
     * must not follow the list for it: the whole section would be composed again for every row that goes by.
     */
    val startOffset: Int get() = Snapshot.withoutReadObservation { -place() }
}

/** This is the list of the section that is shown, if it [shows]; its first thing is the [SectionRoom]. */
@Composable
internal fun SectionTop.follows(list: LazyListState, shows: Boolean) =
    follows(list, shows) { if (list.firstVisibleItemIndex > 0) Int.MIN_VALUE else -list.firstVisibleItemScrollOffset }

@Composable
internal fun SectionTop.follows(grid: LazyGridState, shows: Boolean) =
    follows(grid, shows) { if (grid.firstVisibleItemIndex > 0) Int.MIN_VALUE else -grid.firstVisibleItemScrollOffset }

@Composable
private fun SectionTop.follows(list: ScrollableState, shows: Boolean, offset: () -> Int) {
    val pace = Jf.effects.moves.mark
    SideEffect { if (shows) follow(list, pace, offset) }
}

/** The room a section's list leaves at its top for what stands over it. */
@Composable
internal fun SectionRoom(top: SectionTop) {
    // Read while laying out, when the top has been measured: there is no frame without it.
    Spacer(
        Modifier.layout { measurable, constraints ->
            val room = measurable.measure(Constraints.fixed(constraints.minWidth, top.height))
            layout(room.width, room.height) { room.place(0, 0) }
        },
    )
}

/**
 * A panel with its [top] and the [section] under it, each of [all] on its side (docs/ui.md, "Movement"): the section
 * chosen comes from the side its tab is on, the one left goes the other way, and the top stays.
 */
@Composable
internal fun <T> Sections(
    section: T,
    all: List<T>,
    modifier: Modifier = Modifier,
    key: (T) -> Any? = { it },
    top: @Composable () -> Unit,
    content: @Composable (section: T, shows: Boolean, top: SectionTop) -> Unit,
) {
    val moves = Jf.effects.moves
    val scope = rememberCoroutineScope()
    val state = remember { SectionTop(scope) }
    val list = state.scrolls
    Layout(
        content = {
            Box(
                Modifier
                    .then(if (list != null) Modifier.scrollable(list, Orientation.Vertical, reverseDirection = true) else Modifier)
                    // Keys bring it back into sight, as anything else that has scrolled away.
                    .onFocusChanged { if (it.hasFocus && state.place() < 0) scope.launch { list.toTop() } },
            ) { top() }
            Switch(section, { from, to -> moves.section(PageTurns.side(all, from, to)) }, key = key) { content(it, key(it) == key(section), state) }
        },
        modifier = modifier,
    ) { (over, under), constraints ->
        val head = over.measure(constraints.copy(minWidth = 0, minHeight = 0))
        state.height = head.height
        val body = under.measure(constraints)
        layout(body.width, body.height) {
            // Over the lists, and before them for the keys and for TalkBack.
            head.placeWithLayer(0, 0, zIndex = 1f) { translationY = state.place().toFloat() }
            body.place(0, 0)
        }
    }
}

private suspend fun ScrollableState?.toTop() {
    when (this) {
        is LazyListState -> animateScrollToItem(0)
        is LazyGridState -> animateScrollToItem(0)
        else -> Unit
    }
}
