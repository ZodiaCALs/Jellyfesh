package org.jellyfesh.android.ui.motion

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.logic.motion.Moves
import org.jellyfesh.logic.motion.Pace
import org.jellyfesh.logic.motion.Side

// What comes in one after another: the first rows and covers of a page, and the parts of a page or of Now Playing that
// opens. One clock runs for all of them, and each reads it while drawing, so a frame composes nothing.

/** How long ago something started, in milliseconds, until it is over. */
@Stable
internal class MoveClock(private val endsMs: Int, over: Boolean) {
    var ms by mutableFloatStateOf(if (over) endsMs.toFloat() else 0f)
        private set

    /** Whether nothing moves by it any more: what is composed from now on is simply there. Not followed. */
    var over = over
        private set

    suspend fun run() {
        if (over) return
        val start = withFrameNanos { it } - LEAD_NANOS
        while (ms < endsMs) withFrameNanos { ms = ((it - start) / 1_000_000f).coerceAtMost(endsMs.toFloat()) }
        over = true
    }

    private companion object {
        /** As every movement, it has begun in its first frame (Paces.kt). */
        const val LEAD_NANOS = 16_000_000L
    }
}

/**
 * The clock of a page's first rows, or null where they come with their page. It starts when they are there ([ready])
 * and runs once: a page that was left and comes back has its rows at once, and so does a list that is read again.
 */
@Composable
internal fun rememberCascade(ready: Boolean): MoveClock? {
    val plan = Jf.effects.moves.cascade
    var done by rememberSaveable { mutableStateOf(false) }
    val clock = remember { MoveClock(Moves.CascadePlan.ENDS_MS, over = done || plan == null) }
    LaunchedEffect(ready) {
        if (!ready) return@LaunchedEffect
        done = true
        clock.run()
    }
    return if (plan == null) null else clock
}

/** Row or [cover] number [index] of a page that comes in by [clock]: it rises and fades in after the one before it. */
internal fun Modifier.cascades(clock: MoveClock?, index: Int, cover: Boolean = false): Modifier {
    if (clock == null || clock.over) return this
    return graphicsLayer {
        val plan = Moves.CascadePlan
        val way = plan.travelled(index, clock.ms)
        translationY = (1f - way) * plan.RISE.dp.toPx()
        alpha = plan.shown(index, clock.ms)
        if (cover) {
            scaleX = 1f - (1f - plan.COVER_SCALE) * (1f - way)
            scaleY = scaleX
        }
    }
}

/** The clock of what opens now, for its parts ([part]); null where they come with it. */
internal val LocalParts = staticCompositionLocalOf<MoveClock?> { null }

/** The clock of a page or of Now Playing that [opens] with its parts one after another. */
@Composable
internal fun rememberParts(opens: Boolean): MoveClock? {
    val last = Jf.effects.moves.part(PARTS - 1)?.travel?.let { it as? Pace.Spring }?.settlesMs
    val clock = remember { if (last == null || !opens) null else MoveClock(last, over = false) }
    LaunchedEffect(clock) { clock?.run() }
    return clock
}

/** How many parts there are at the most: the names, the buttons or controls, and the pane. */
private const val PARTS = 3

/** The [n]th part, from 0, of what opens: it rises a little later than the one before it. */
@Composable
internal fun Modifier.part(n: Int): Modifier {
    val clock = LocalParts.current ?: return this
    val passage = Jf.effects.moves.part(n) ?: return this
    return graphicsLayer {
        alpha = passage.fade.at(clock.ms)
        translationY = passage.dy.dp.toPx() * (1f - passage.travel.at(clock.ms))
    }
}

/** The side the song on screen came from: the next one from the end, the one before from the start. */
internal val LocalSongSide = compositionLocalOf { Side.End }
