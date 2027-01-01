package org.jellyfesh.logic.lyrics

import kotlin.math.min
import org.jellyfesh.logic.motion.Moves
import org.jellyfesh.logic.motion.Pace

/**
 * The lines on their way to the next one (docs/ui.md, "The lines glide"). The list itself is at its new place at once,
 * and each line is drawn as much further down as it still has to go: no line is laid out for it, and where each is
 * follows from the time alone. A step taken while the one before is still on its way adds to it, which is how a spring
 * goes on without a jump.
 *
 * Times are nanoseconds of any one clock, ways are pixels (or whatever they are given in).
 */
class LineGlide {
    private class Step(val way: Float, val line: Int, val pace: Pace, val laterMs: Int, val atNs: Long) {
        /** How much of it a line has left whose turn comes [delayMs] after the first's. */
        fun left(delayMs: Int, nowNs: Long): Float = way * (1f - pace.at((nowNs - atNs) / NS_PER_MS - delayMs))

        val endsNs: Long get() = atNs + ((lengthMs(pace) + laterMs * MAX_LATER) * NS_PER_MS).toLong()
    }

    private val steps = ArrayList<Step>()

    /** The list went [way] further down its lines, to line [line] of it, at [nowNs]: the lines follow as [moves] says. */
    fun go(way: Float, line: Int, moves: Moves, nowNs: Long) {
        if (way == 0f || moves.lines == Pace.Now) return
        steps += Step(way, line, moves.lines, moves.lineStep, nowNs)
    }

    /** How much further down than its place line [line] of the list is at [nowNs]. Those after the current one go one after another. */
    fun offset(line: Int, nowNs: Long): Float {
        var sum = 0f
        for (i in steps.indices) {
            val step = steps[i]
            sum += step.left(step.laterMs * min((line - step.line).coerceAtLeast(0), MAX_LATER), nowNs)
        }
        return sum
    }

    /** Whether a line is still on its way at [nowNs]; the steps that are over are forgotten. */
    fun goesOn(nowNs: Long): Boolean {
        steps.removeAll { nowNs >= it.endsNs }
        return steps.isNotEmpty()
    }

    /** Every line is at its place: another song's lyrics. */
    fun stop() = steps.clear()

    companion object {
        /** Lines further down than this start together, so the last of them never lags behind the song. */
        const val MAX_LATER = 8

        private const val NS_PER_MS = 1_000_000f

        /** How long a move lasts for as long as anyone could see it: on a spring, until it is within a few thousandths of a hundredth. */
        private fun lengthMs(pace: Pace): Int = pace.delayMs + when (pace) {
            Pace.Now -> 0
            is Pace.Over -> pace.ms
            is Pace.Spring -> pace.responseMs * 2
        }
    }
}
