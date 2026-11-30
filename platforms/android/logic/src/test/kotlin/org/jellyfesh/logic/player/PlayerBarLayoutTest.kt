package org.jellyfesh.logic.player

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The full player bar's room, by its own width, as Jellyfesh Web's container queries decide. */
class PlayerBarLayoutTest {
    @Test
    fun aNarrowerBarFoldsTheSliderThenTheMiniPlayerButtonThenLyricsAndQueue() {
        fun tools(slider: Boolean, mini: Boolean, panes: Boolean, volume: Boolean) =
            PlayerBarTools(volumeLine = slider, paneButtons = panes, volume = volume, miniPlayerButton = mini)
        assertEquals(tools(slider = true, mini = true, panes = true, volume = true), PlayerBarLayout.tools(1_100f))
        // 1. Under 1,100 dp the slider folds into its button, which opens it in a popover.
        assertEquals(tools(slider = false, mini = true, panes = true, volume = true), PlayerBarLayout.tools(1_099f))
        // 2. Then the mini player button moves into More.
        assertEquals(tools(slider = false, mini = true, panes = true, volume = true), PlayerBarLayout.tools(1_000f))
        assertEquals(tools(slider = false, mini = false, panes = true, volume = true), PlayerBarLayout.tools(999f))
        // 3. Only then Lyrics and Queue, where v0.0.9 folded them; then the volume's button.
        assertEquals(tools(slider = false, mini = false, panes = true, volume = true), PlayerBarLayout.tools(760f))
        assertEquals(tools(slider = false, mini = false, panes = false, volume = true), PlayerBarLayout.tools(759f))
        assertEquals(tools(slider = false, mini = false, panes = false, volume = true), PlayerBarLayout.tools(640f))
        // The full bar beside the sidebar in a 900 dp window is about 588 dp wide.
        assertEquals(tools(slider = false, mini = false, panes = false, volume = false), PlayerBarLayout.tools(588f))
    }

    @Test
    fun theColumnsShareTheWidthTitleFirstAfterTheHeartsPlace() {
        val heart = PlayerBarLayout.HEART_DP
        // The heart keeps its place; of the rest, both at their least: 112 and 232.
        assertEquals(BarColumnWidths(112f + heart, 232f), PlayerBarLayout.columns(344f + heart))
        assertEquals(112f, PlayerBarLayout.columns(344f + heart).lines)
        // More room goes to the artwork and lines first, up to 280...
        assertEquals(BarColumnWidths(200f + heart, 232f), PlayerBarLayout.columns(432f + heart))
        assertEquals(BarColumnWidths(280f + heart, 232f), PlayerBarLayout.columns(512f + heart))
        // ...then to the transport, up to 340...
        assertEquals(BarColumnWidths(280f + heart, 300f), PlayerBarLayout.columns(580f + heart))
        assertEquals(BarColumnWidths(280f + heart, 340f), PlayerBarLayout.columns(620f + heart))
        // ...then to the artwork and lines again.
        assertEquals(BarColumnWidths(380f + heart, 340f), PlayerBarLayout.columns(720f + heart))
        // With less than both least widths the transport keeps its least; nothing goes negative.
        assertEquals(BarColumnWidths(68f + heart, 232f), PlayerBarLayout.columns(300f + heart))
        assertEquals(BarColumnWidths(heart, 200f), PlayerBarLayout.columns(200f + heart))
        assertEquals(BarColumnWidths(30f, 0f), PlayerBarLayout.columns(30f))
        assertEquals(BarColumnWidths(0f, 0f), PlayerBarLayout.columns(-5f))
        assertEquals(0f, PlayerBarLayout.columns(-5f).lines)
    }

    /** v0.0.9's share, before the heart: what the title had then. */
    private fun v009(free: Float): BarColumnWidths {
        if (free <= 344f) return BarColumnWidths(free - free.coerceAtMost(232f), free.coerceAtMost(232f))
        var more = free - 344f
        val start = minOf(168f, more)
        more -= start
        val middle = minOf(108f, more)
        more -= middle
        return BarColumnWidths(112f + start + more, 232f + middle)
    }

    /**
     * What the tools leave of a bar [bar] dp wide: the quality badge, Lyrics and Queue, the volume
     * (its button, with its slider), the mini player button and More, as the bar draws them.
     */
    private fun free(bar: Float, slider: Boolean, panes: Boolean, volume: Boolean, mini: Boolean): Float {
        val badge = 84f
        val button = 48f
        val tools = badge + (if (panes) 2 * button else 0f) +
            (if (!volume) 0f else if (slider) PlayerBarLayout.VOLUME_DP else button) +
            (if (mini) button else 0f) + button + 8f
        // The bar's sides (8 and 16 dp) and the two gaps between its columns (16 dp each).
        return bar - 24f - tools - 32f
    }

    /** v0.0.9's tools: the slider from 1,000 dp, Lyrics and Queue from 760, the mute button from 640, the mini player button always. */
    private fun freeThen(bar: Float): Float = free(bar, slider = bar >= 1_000f, panes = bar >= 760f, volume = bar >= 640f, mini = true)

    private fun freeNow(bar: Float): Float = PlayerBarLayout.tools(bar).let {
        free(bar, slider = it.volumeLine, panes = it.paneButtons, volume = it.volume, mini = it.miniPlayerButton)
    }

    @Test
    fun theTitleKeepsItsV009RoomWithTheHeart() {
        // A 1,000 dp window with the sidebar (248 dp) and its 32 dp sides: a bar 688 dp wide.
        val bar1000 = 1_000f - 248f - 2 * 32f
        assertEquals(688f, bar1000)
        val now = PlayerBarLayout.columns(freeNow(bar1000))
        val then = v009(freeThen(bar1000))
        assertTrue(now.lines >= then.start, "a 1,000 dp window: ${now.lines} < ${then.start}")
        assertTrue(now.lines >= PlayerBarLayout.START_MIN_DP)
        // And at every width the full bar has, from a 900 dp window to its widest, up to the
        // 280 dp the title grows to first.
        var bar = 588f
        while (bar <= 1_280f) {
            val lines = PlayerBarLayout.columns(freeNow(bar)).lines
            val before = minOf(v009(freeThen(bar)).start, PlayerBarLayout.START_FIRST_DP)
            assertTrue(lines >= before, "a $bar dp bar: $lines < $before")
            bar += 4f
        }
    }

    @Test
    fun scrollingOverTheFoldedVolumeStepsIt() {
        assertEquals(0.55f, VolumeScroll.next(0.5f, deltaY = -1f)!!, 0.0001f)
        assertEquals(0.45f, VolumeScroll.next(0.5f, deltaY = 3f)!!, 0.0001f)
        assertEquals(1f, VolumeScroll.next(0.98f, deltaY = -1f))
        assertEquals(0f, VolumeScroll.next(0.02f, deltaY = 1f))
        assertEquals(null, VolumeScroll.next(0.5f, deltaY = 0f))
    }
}
