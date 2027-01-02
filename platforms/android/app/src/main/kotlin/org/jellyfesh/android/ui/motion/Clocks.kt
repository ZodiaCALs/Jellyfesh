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
import org.jellyfesh.logic.motion.Passage
import org.jellyfesh.logic.motion.Side
import org.jellyfesh.logic.motion.Turn

// What comes in one after another: the first rows and covers of a page, and the parts of a page or of Now Playing that
// opens. One clock runs for all of them, and each reads it while drawing, so a frame composes nothing.

/** How long ago something started, in milliseconds, until it is over. [fade]: all of it only fades in, together. */
@Stable
internal class MoveClock(private val endsMs: Int, internal val fade: Pace? = null, over: Boolean = false) {
    var ms by mutableFloatStateOf(if (over) endsMs.toFloat() else 0f)
        private set

    /** Whether nothing moves by it any more: what is composed from now on is simply there. Not followed. */
    var over = over
        private set

    /** Runs it, from [waitMs] later on. */
    suspend fun run(waitMs: Float = 0f) {
        if (over) return
        val start = withFrameNanos { it } - LEAD_NANOS + (waitMs * 1_000_000).toLong()
        while (ms < endsMs) withFrameNanos { ms = ((it - start) / 1_000_000f).coerceIn(0f, endsMs.toFloat()) }
        over = true
    }

    private companion object {
        /** As every movement, it has begun in its first frame (Paces.kt). */
        const val LEAD_NANOS = 16_000_000L
    }
}

/**
 * The clock of a page's first rows. It starts when they are there ([ready]) and runs once: the first time the page
 * shows they come one after another, where the level has that. Else they come with the page, and when they had to be read
 * first they fade in where the page said so. A list that is read again only changes.
 */
@Composable
internal fun rememberCascade(ready: Boolean): MoveClock {
    val moves = Jf.effects.moves
    var done by rememberSaveable { mutableStateOf(false) }
    val clock = remember {
        val loaded = moves.loaded
        when {
            !done && moves.cascade != null -> MoveClock(Moves.CascadePlan.ENDS_MS)
            !ready && loaded is Pace.Over -> MoveClock(loaded.ms, loaded)
            else -> MoveClock(0, over = true)
        }
    }
    // On a page whose parts rise (its title, its buttons) the rows follow them.
    val parts = LocalParts.current
    LaunchedEffect(ready) {
        if (!ready) return@LaunchedEffect
        done = true
        clock.run(parts?.let { (Moves.PARTS_MS - it.ms).coerceAtLeast(0f) } ?: 0f)
    }
    return clock
}

/** Row or [cover] number [index] of a page that comes in by [clock]: it rises and fades in after the one before it. */
internal fun Modifier.cascades(clock: MoveClock?, index: Int, cover: Boolean = false): Modifier {
    if (clock == null || clock.over) return this
    val fade = clock.fade
    if (fade != null) return graphicsLayer { alpha = fade.at(clock.ms) }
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

/** Something that was loading, which fades in over what stood for it; what was there at once is simply there. */
@Composable
internal fun Loads(waiting: Boolean, placeholder: @Composable () -> Unit, content: @Composable () -> Unit) {
    val waited = remember { waiting }
    if (!waited) {
        content()
        return
    }
    val loaded = Jf.effects.moves.loaded
    val turn = Turn(Passage(Pace.Now, loaded), Passage(Pace.Now, loaded))
    Switch(waiting, { _, _ -> turn }) { if (it) placeholder() else content() }
}

/** The clock of what opens now, for its parts ([part]); null where they come with it. */
internal val LocalParts = staticCompositionLocalOf<MoveClock?> { null }

/** The clock of a page or of Now Playing that [opens] with its parts one after another. */
@Composable
internal fun rememberParts(opens: Boolean): MoveClock? {
    val last = Jf.effects.moves.part(PARTS - 1)?.travel?.let { it as? Pace.Spring }?.settlesMs
    val clock = remember { if (last == null || !opens) null else MoveClock(last) }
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
