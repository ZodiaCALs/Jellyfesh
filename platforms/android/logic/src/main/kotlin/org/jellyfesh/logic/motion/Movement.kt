package org.jellyfesh.logic.motion

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.sin
import kotlin.math.sqrt
import org.jellyfesh.logic.core.Animations
import org.jellyfesh.logic.player.CubicBezier

/**
 * How much the app moves, once everything that has a say is heard (ADR-0056; the port of the core's
 * `jf_tokens::moving`, held to tests/contract/movement.json).
 */
enum class Movement {
    /** Springs, and lists that come in one after another. */
    Lively,

    /** Short, soft movements on Misty's curves. */
    Calm,

    /** Less movement was asked for: short fades, and nothing travels. */
    Fades,

    /** Every change shows at once. */
    None;

    /** Whether anything travels or changes its size. */
    val travels: Boolean get() = this == Lively || this == Calm

    companion object {
        /**
         * What the setting [level] comes to. [systemLess]: the system asks for less movement; [systemNone]: its
         * animations are turned off altogether, which Android's "Remove animations" is; [reduce]: Reduce Motion and
         * Transparency is on.
         */
        fun of(level: Animations, systemLess: Boolean, systemNone: Boolean, reduce: Boolean): Movement = when {
            level == Animations.Off || systemNone -> None
            systemLess || reduce -> Fades
            level == Animations.Lively -> Lively
            else -> Calm
        }

        /** What the sentence under the choice [level] says: what the three do, or why the app moves less than it. */
        fun note(level: Animations, systemNone: Boolean, reduce: Boolean): MovementNote = when {
            level == Animations.Off -> MovementNote.Levels
            systemNone -> MovementNote.SystemNone
            reduce -> MovementNote.Reduced
            else -> MovementNote.Levels
        }
    }
}

/** The sentence under Settings › Appearance › Animations. */
enum class MovementNote { Levels, SystemNone, Reduced }

/** One of Misty's curves (motion.ease-fluid and motion.ease-exit). */
enum class Curve(private val bezier: CubicBezier) {
    Fluid(CubicBezier(0.22f, 1f, 0.36f, 1f)),
    Exit(CubicBezier(0.4f, 0f, 1f, 1f));

    /** How much of a way is done at [t] of its time, 0 to 1. */
    fun ease(t: Float): Float = bezier.ease(t)
}

/** How a value gets from where it is to where it shall be, [delayMs] after it was told to. */
sealed interface Pace {
    val delayMs: Int

    /** How much of the way is done [ms] after it was told to: 0 to 1, and past it where a spring bounces. */
    fun at(ms: Float): Float

    /** At once. */
    data object Now : Pace {
        override val delayMs: Int get() = 0

        override fun at(ms: Float): Float = 1f
    }

    /** Over [ms] on a [curve]. */
    data class Over(val ms: Int, val curve: Curve = Curve.Fluid, override val delayMs: Int = 0) : Pace {
        override fun at(ms: Float): Float = when {
            ms < delayMs -> 0f
            this.ms == 0 -> 1f
            else -> curve.ease((ms - delayMs) / this.ms)
        }
    }

    /**
     * On a spring, written as Apple writes one: how long it takes to answer, and how much it bounces (0 to 1). It can
     * be turned round at any moment without a jump.
     */
    data class Spring(val responseMs: Int, val bounce: Float, override val delayMs: Int = 0) : Pace {
        /** 1 comes to rest without passing its end. */
        val dampingRatio: Float get() = 1f - bounce

        /** With a mass of 1, in 1/s². */
        val stiffness: Float get() = (2 * PI / (responseMs / 1000.0)).let { (it * it).toFloat() }

        /** From rest at 0 towards 1. */
        override fun at(ms: Float): Float {
            val t = (ms - delayMs) / 1000.0
            if (t <= 0) return 0f
            val omega = 2 * PI / (responseMs / 1000.0)
            val zeta = dampingRatio.toDouble().coerceIn(0.05, 1.0)
            val left = if (zeta < 1) {
                val damped = omega * sqrt(1 - zeta * zeta)
                exp(-zeta * omega * t) * (cos(damped * t) + zeta / sqrt(1 - zeta * zeta) * sin(damped * t))
            } else {
                exp(-omega * t) * (1 + omega * t)
            }
            return (1 - left).toFloat()
        }

        /** When it has come to rest: from then on it is never further than a thousandth from its end. */
        val settlesMs: Int get() = delayMs + (0 until 3_000).last { kotlin.math.abs(copy(delayMs = 0).at(it.toFloat()) - 1f) > 0.001f } + 1
    }

    /** The same, [ms] later. */
    fun later(ms: Int): Pace = if (ms == 0) this else when (this) {
        Now -> Over(0, Curve.Fluid, ms)
        is Over -> copy(delayMs = delayMs + ms)
        is Spring -> copy(delayMs = delayMs + ms)
    }
}

/**
 * How something comes or goes: [dx] and [dy] (dp, x towards the end of the line) from where it rests and at [scale] at
 * the far end, and how it gets there and fades on the way.
 */
data class Passage(val travel: Pace, val fade: Pace, val dx: Float = 0f, val dy: Float = 0f, val scale: Float = 1f) {
    companion object {
        /** At once. */
        val Now = Passage(Pace.Now, Pace.Now)
    }
}

/** What a change is made of: how the new thing comes and the old one goes. */
data class Turn(val enter: Passage, val leave: Passage) {
    companion object {
        val Now = Turn(Passage.Now, Passage.Now)
    }
}

/** Where something new comes from: further down the list of places (or further right in a bar), or further up. */
enum class Way { Below, Above }

/** The side a section's tab is on, seen from the one left: towards the end of the row, or its start. */
enum class Side { End, Start }
