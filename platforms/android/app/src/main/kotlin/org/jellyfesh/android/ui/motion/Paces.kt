package org.jellyfesh.android.ui.motion

import androidx.compose.animation.core.AnimationVector
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.TwoWayConverter
import androidx.compose.animation.core.VectorizedFiniteAnimationSpec
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.jellyfesh.android.ui.theme.JfMotion
import org.jellyfesh.logic.motion.Curve
import org.jellyfesh.logic.motion.Pace

// The moves of `:logic` (org.jellyfesh.logic.motion.Moves, the table of docs/ui.md "Movement") as Compose's own
// springs and curves. Nothing here knows how long or how far anything moves.

/**
 * A movement shows in the first frame after the one that started it, rather than one later, which only says that
 * nothing has moved yet: it begins this far in.
 */
internal const val LEAD_MS = 16

/** What is left of a way when a spring counts as at rest: of a share, and of a way in dp (a third of a pixel). */
internal const val REST_SHARE = 0.001f
internal const val REST_DP = 0.1f

/** How a value of any kind gets to its end at this pace. */
fun <T> Pace.spec(): FiniteAnimationSpec<T> = inner<T>(null)

/** The same for a number, which is at rest this close to its end. */
internal fun Pace.floats(rest: Float = REST_SHARE): FiniteAnimationSpec<Float> = inner(rest)

private fun <T> Pace.inner(threshold: T?): FiniteAnimationSpec<T> = when (this) {
    Pace.Now -> snap()
    is Pace.Over -> Shifted(tween(ms, easing = if (curve == Curve.Exit) JfMotion.Exit else JfMotion.Fluid), LEAD_MS - delayMs)
    is Pace.Spring -> Shifted(spring(dampingRatio, stiffness, threshold), LEAD_MS - delayMs)
}

/** [inner] that has begun [byMs] before it starts, or starts so much later. */
private class Shifted<T>(private val inner: FiniteAnimationSpec<T>, byMs: Int) : FiniteAnimationSpec<T> {
    private val by = byMs * 1_000_000L

    override fun <V : AnimationVector> vectorize(converter: TwoWayConverter<T, V>): VectorizedFiniteAnimationSpec<V> {
        val spec = inner.vectorize(converter)
        return object : VectorizedFiniteAnimationSpec<V> {
            override fun getDurationNanos(initialValue: V, targetValue: V, initialVelocity: V): Long =
                (spec.getDurationNanos(initialValue, targetValue, initialVelocity) - by).coerceAtLeast(0)

            override fun getValueFromNanos(playTimeNanos: Long, initialValue: V, targetValue: V, initialVelocity: V): V =
                spec.getValueFromNanos((playTimeNanos + by).coerceAtLeast(0), initialValue, targetValue, initialVelocity)

            override fun getVelocityFromNanos(playTimeNanos: Long, initialValue: V, targetValue: V, initialVelocity: V): V =
                spec.getVelocityFromNanos((playTimeNanos + by).coerceAtLeast(0), initialValue, targetValue, initialVelocity)
        }
    }
}

/**
 * A value on its way, which whoever holds it can set, send on and turn round at any moment, also while composing or
 * laying out. It goes on as fast as it went, so turning it round has no jump. Read [value] while drawing: a frame of it
 * composes nothing.
 */
@Stable
internal class Glide(initial: Float, private val rest: Float = REST_SHARE) {
    var value by mutableFloatStateOf(initial)
        private set

    /** Where it is going, or is. */
    var goal = initial
        private set
    var velocity = 0f
        private set
    private var job: Job? = null

    /** Whether it is on its way. Not followed: what draws follows [value]. */
    val running: Boolean get() = job?.isActive == true

    /** At [to], now. */
    fun set(to: Float) {
        job?.cancel()
        job = null
        velocity = 0f
        goal = to
        value = to
    }

    /** On its way to [to]; [then] hears when it is there, not when it was turned round before. */
    fun go(scope: CoroutineScope, to: Float, pace: Pace, then: () -> Unit = {}) {
        job?.cancel()
        goal = to
        if (pace == Pace.Now) {
            set(to)
            then()
            return
        }
        job = scope.launch {
            animate(value, to, velocity, pace.floats(rest)) { at, speed ->
                value = at
                velocity = speed
            }
            velocity = 0f
            then()
        }
    }
}

/** A value that follows [target] at [pace], for reading while drawing. It is there at first, or comes [from] elsewhere. */
@Composable
internal fun rememberGlide(target: Float, pace: Pace, rest: Float = REST_SHARE, from: Float = target): Glide {
    val scope = rememberCoroutineScope()
    val glide = remember { Glide(from, rest) }
    LaunchedEffect(target) { if (glide.goal != target) glide.go(scope, target, pace) }
    return glide
}
