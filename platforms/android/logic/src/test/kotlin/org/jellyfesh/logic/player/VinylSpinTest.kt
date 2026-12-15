package org.jellyfesh.logic.player

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The vinyl record's motion (ADR-0038 §4). */
class VinylSpinTest {
    @Test
    fun itTurnsOnlyWhileShownPlayingAndMotionIsAllowed() {
        assertTrue(VinylSpin.turns(vinyl = true, playing = true, reduceMotion = false))
        assertFalse(VinylSpin.turns(vinyl = false, playing = true, reduceMotion = false))
        assertFalse(VinylSpin.turns(vinyl = true, playing = false, reduceMotion = false))
        assertFalse(VinylSpin.turns(vinyl = true, playing = true, reduceMotion = true))
    }

    @Test
    fun oneTurnEveryTenSeconds() {
        val spin = VinylSpin().turning(true, nowMs = 5_000)
        assertTrue(spin.turning)
        assertEquals(90f, spin.angle(7_500), 1e-3f)
        assertEquals(0f, spin.angle(15_000), 1e-3f)
        assertEquals(90f, spin.angle(17_500), 1e-3f)
    }

    @Test
    fun pausedItKeepsItsAngleAndGoesOnFromThere() {
        var spin = VinylSpin().turning(true, nowMs = 0).turning(false, nowMs = 5_000)
        assertFalse(spin.turning)
        assertEquals(180f, spin.angle(60_000), 1e-3f)
        spin = spin.turning(true, nowMs = 60_000)
        assertEquals(270f, spin.angle(62_500), 1e-3f)
        assertEquals(spin, spin.turning(true, nowMs = 61_000), "asking again changes nothing")
        assertEquals(180f, spin.angle(59_000), 1e-3f)
    }

    @Test
    fun theGroovesRunFromTheLabelToTheRimAtLeastTheGapApart() {
        val radii = VinylSpin.grooveRadii(500f, minGap = 2f)
        assertEquals(500f * (VinylSpin.LABEL / 2f + 0.02f), radii.first(), 1e-3f)
        assertTrue(radii.last() <= 240f)
        assertEquals(6f, radii[1] - radii[0], 1e-3f) // 1.2 % of 500
        val small = VinylSpin.grooveRadii(72f, minGap = 2f)
        assertEquals(2f, small[1] - small[0], 1e-3f)
        assertTrue(VinylSpin.grooveRadii(0f, minGap = 2f).isEmpty())
    }
}
