package org.jellyfesh.logic.player

import kotlin.test.Test
import kotlin.test.assertEquals

/** The full player bar's room, by its own width, as Jellyfesh Web's container queries decide. */
class PlayerBarLayoutTest {
    @Test
    fun aNarrowerBarDropsTheVolumeLineThenLyricsAndQueueThenTheMuteButton() {
        assertEquals(PlayerBarTools(volumeLine = true, paneButtons = true, volume = true), PlayerBarLayout.tools(1_000f))
        assertEquals(PlayerBarTools(volumeLine = false, paneButtons = true, volume = true), PlayerBarLayout.tools(999f))
        assertEquals(PlayerBarTools(volumeLine = false, paneButtons = true, volume = true), PlayerBarLayout.tools(760f))
        assertEquals(PlayerBarTools(volumeLine = false, paneButtons = false, volume = true), PlayerBarLayout.tools(759f))
        assertEquals(PlayerBarTools(volumeLine = false, paneButtons = false, volume = true), PlayerBarLayout.tools(640f))
        // The full bar beside the sidebar in a 900 dp window is about 588 dp wide.
        assertEquals(PlayerBarTools(volumeLine = false, paneButtons = false, volume = false), PlayerBarLayout.tools(588f))
    }

    @Test
    fun theColumnsShareTheWidthTitleFirst() {
        // Both at their least: 112 and 232.
        assertEquals(BarColumnWidths(112f, 232f), PlayerBarLayout.columns(344f))
        // More room goes to the artwork and lines first, up to 280...
        assertEquals(BarColumnWidths(200f, 232f), PlayerBarLayout.columns(432f))
        assertEquals(BarColumnWidths(280f, 232f), PlayerBarLayout.columns(512f))
        // ...then to the transport, up to 340...
        assertEquals(BarColumnWidths(280f, 300f), PlayerBarLayout.columns(580f))
        assertEquals(BarColumnWidths(280f, 340f), PlayerBarLayout.columns(620f))
        // ...then to the artwork and lines again.
        assertEquals(BarColumnWidths(380f, 340f), PlayerBarLayout.columns(720f))
        // A bar about 1000 dp wide (the tools taking some 330) leaves the title far more than 112.
        assertEquals(BarColumnWidths(280f, 326f), PlayerBarLayout.columns(606f))
        // With less than both least widths the transport keeps its least; nothing goes negative.
        assertEquals(BarColumnWidths(68f, 232f), PlayerBarLayout.columns(300f))
        assertEquals(BarColumnWidths(0f, 200f), PlayerBarLayout.columns(200f))
        assertEquals(BarColumnWidths(0f, 0f), PlayerBarLayout.columns(-5f))
    }
}
