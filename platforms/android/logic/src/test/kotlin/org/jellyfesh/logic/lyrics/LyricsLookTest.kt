package org.jellyfesh.logic.lyrics

import kotlin.test.Test
import kotlin.test.assertEquals

class LyricsLookTest {
    @Test
    fun theSizeGoesInStepsOfFivePerCent() {
        assertEquals(100, LyricsLook.percent(1f))
        // What had been Small and Large until v0.1.2.
        assertEquals(80, LyricsLook.percent(0.8f))
        assertEquals(120, LyricsLook.percent(1.2f))
        assertEquals(1.15f, LyricsLook.scale(113.4f))
        assertEquals(0.6f, LyricsLook.scale(0f))
        assertEquals(2f, LyricsLook.scale(500f))
        assertEquals(100, LyricsLook.percent(Float.NaN))
        for (percent in LyricsLook.SIZES step LyricsLook.SIZE_STEP) assertEquals(percent, LyricsLook.percent(LyricsLook.scale(percent.toFloat())))
    }
}
