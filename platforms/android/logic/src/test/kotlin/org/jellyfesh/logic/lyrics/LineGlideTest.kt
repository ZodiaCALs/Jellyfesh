package org.jellyfesh.logic.lyrics

import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.jellyfesh.logic.motion.Movement
import org.jellyfesh.logic.motion.Moves

class LineGlideTest {
    private val lively = Moves(Movement.Lively)
    private val calm = Moves(Movement.Calm)
    private fun ns(ms: Number): Long = (ms.toDouble() * 1e6).toLong()

    @Test
    fun everyLineStartsWhereItWasAndEndsAtItsPlace() {
        for (moves in listOf(lively, calm)) {
            val lines = LineGlide()
            lines.go(120f, line = 4, moves, ns(0))
            for (line in 0..20) assertEquals(120f, lines.offset(line, ns(0)), 1e-3f)
            assertTrue(lines.goesOn(ns(200)))
            for (line in 0..20) assertEquals(0f, lines.offset(line, ns(1_100)), 0.05f)
            assertFalse(lines.goesOn(ns(1_100)))
            assertEquals(0f, lines.offset(3, ns(1_100)))
        }
    }

    @Test
    fun inLivelyEachLineFurtherDownStarts40MsLater() {
        val lines = LineGlide()
        lines.go(100f, line = 4, lively, ns(0))
        // The current line and those above it go at once.
        assertEquals(lines.offset(4, ns(100)), lines.offset(0, ns(100)))
        for (after in 1..8) {
            assertEquals(lines.offset(4, ns(100)), lines.offset(4 + after, ns(100 + 40 * after)), 0.01f)
            assertEquals(100f, lines.offset(4 + after, ns(40 * after)), 1e-3f)
        }
        // From the eighth on they go together.
        assertEquals(lines.offset(12, ns(400)), lines.offset(40, ns(400)))
    }

    @Test
    fun inCalmTheyGoTogetherAndOtherwiseTheyAreThereAtOnce() {
        val lines = LineGlide()
        lines.go(100f, line = 4, calm, ns(0))
        for (line in 0..20) assertEquals(lines.offset(4, ns(150)), lines.offset(line, ns(150)))
        assertFalse(lines.goesOn(ns(700)))
        for (movement in listOf(Movement.Fades, Movement.None)) {
            lines.go(100f, line = 4, Moves(movement), ns(700))
            assertEquals(0f, lines.offset(4, ns(700)))
            assertFalse(lines.goesOn(ns(700)))
        }
    }

    /** A step on the way: where a line is drawn, which is its place and what it still has to go, never jumps, and neither does its speed. */
    @Test
    fun anotherStepOnTheWayGoesOnFromWhereTheLinesAre() {
        val lines = LineGlide()
        lines.go(100f, line = 4, lively, ns(0))
        val before = lines.offset(7, ns(200))
        val speed = lines.offset(7, ns(200)) - lines.offset(7, ns(199))
        // The list went 60 further, so the place of every line is 60 further up.
        lines.go(60f, line = 5, lively, ns(200))
        assertEquals(before + 60f, lines.offset(7, ns(200)), 1e-3f)
        assertEquals(speed, lines.offset(7, ns(201)) - lines.offset(7, ns(200)), 0.3f)
        assertTrue(abs(lines.offset(7, ns(1_500))) < 0.05f)
    }

    @Test
    fun anotherSongsLinesAreInTheirPlace() {
        val lines = LineGlide()
        lines.go(100f, line = 4, lively, ns(0))
        lines.stop()
        assertEquals(0f, lines.offset(7, ns(10)))
        assertFalse(lines.goesOn(ns(10)))
    }
}
