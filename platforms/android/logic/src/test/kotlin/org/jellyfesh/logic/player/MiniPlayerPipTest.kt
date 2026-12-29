package org.jellyfesh.logic.player

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.MiniPlayerLayout
import org.jellyfesh.logic.core.MiniPlayerSettings
import org.jellyfesh.logic.core.MiniPlayerShape
import org.jellyfesh.logic.core.MiniWindow
import org.jellyfesh.logic.core.MiniWindowLines
import org.jellyfesh.logic.core.NowPlaying
import org.jellyfesh.logic.core.Status
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.state.CoreState

class MiniPlayerPipTest {
    private val song = NowPlaying(7, TrackRef.Library(7), "/m/7.flac", "Morning Harbour", "Glass Harbour", "Slow Tide", 200_000, null, null)
    private val playing = CoreState(ready = true, nowPlaying = song).let { it.copy(playback = it.playback.copy(status = Status.Playing)) }

    @Test
    fun leavingOpensTheMiniPlayerOnlyWithTheSettingWhileMusicPlays() {
        assertTrue(MiniPlayerPip.opensOnLeave(playing, settingOn = true, supported = true))
        // Off by default: Android documents picture-in-picture for video, calls and navigation.
        assertFalse(MiniPlayerPip.opensOnLeave(playing, settingOn = false, supported = true))
        // Low-RAM devices have no picture-in-picture.
        assertFalse(MiniPlayerPip.opensOnLeave(playing, settingOn = true, supported = false))
        val paused = playing.copy(playback = playing.playback.copy(status = Status.Paused))
        assertFalse(MiniPlayerPip.opensOnLeave(paused, settingOn = true, supported = true))
        assertFalse(MiniPlayerPip.opensOnLeave(CoreState(ready = true), settingOn = true, supported = true))
    }

    @Test
    fun theFullBarShowsTheMiniPlayerButtonOnlyWhereTheMiniPlayerExists() {
        // Paused too: the button opens the window at once.
        val paused = playing.copy(playback = playing.playback.copy(status = Status.Paused))
        assertTrue(MiniPlayerPip.showsButton(paused, settingOn = true, supported = true))
        assertFalse(MiniPlayerPip.showsButton(playing, settingOn = false, supported = true))
        assertFalse(MiniPlayerPip.showsButton(playing, settingOn = true, supported = false))
        assertFalse(MiniPlayerPip.showsButton(CoreState(ready = true), settingOn = true, supported = true))
    }

    @Test
    fun theWindowCarriesTheTitleAndArtist() {
        assertEquals(PipCaption("Morning Harbour", "Glass Harbour"), MiniPlayerPip.caption(playing))
        assertNull(MiniPlayerPip.caption(CoreState(ready = true)))
    }

    @Test
    fun theLayoutsAreTheWindowsProportions() {
        assertEquals(listOf(MiniPlayerLayout.Card, MiniPlayerLayout.Cover), MiniPlayerPip.LAYOUTS)
        assertEquals(PipAspect(1, 1), MiniPlayerPip.aspect(MiniPlayerLayout.Cover))
        // Android refuses a window wider than 2.39 to 1, and the core's Card is.
        val card = MiniPlayerPip.aspect(MiniPlayerLayout.Card).let { it.width.toFloat() / it.height }
        assertEquals(2.39f, card)
        assertTrue(card < MiniWindow.Default.width / MiniWindow.Default.height)
        assertEquals(MiniPlayerLayout.Cover, MiniPlayerPip.layout(MiniPlayerSettings(layout = MiniPlayerLayout.Cover)))
        // Android has no Bar: one chosen elsewhere is the Card.
        assertEquals(MiniPlayerLayout.Card, MiniPlayerPip.layout(MiniPlayerSettings(layout = MiniPlayerLayout.Bar)))
    }

    /** The core's answer at a size it can have, with its Card's lengths as they are. */
    private fun sized(asked: MutableList<MiniWindow>? = null) = { window: MiniWindow, width: Float, height: Float ->
        asked?.add(window)
        window.copy(width = width.coerceAtLeast(260f), height = height.coerceAtLeast(92f), cover = 74f, title = 12f, second = 11f, lyric = 12f)
    }

    @Test
    fun theCoreLaysTheWindowOutAtTheSizeAndroidGivesIt() {
        val asked = mutableListOf<MiniWindow>()
        val look = MiniWindow.Default.copy(layout = MiniPlayerLayout.Bar, shape = MiniPlayerShape.Capsule)
        val fits = MiniPlayerPip.window(look, MiniPlayerLayout.Card, 300f, 125f, 1f, sized(asked))
        // The layout is Android's own answer, and the outline the system's.
        assertEquals(MiniPlayerLayout.Card to MiniPlayerShape.Rounded, asked.single().let { it.layout to it.shape })
        assertEquals(1f, fits.scale)
        // Smaller than the layout can be: all of it is drawn smaller.
        assertEquals(0.5f, MiniPlayerPip.window(look, MiniPlayerLayout.Card, 130f, 54f, 1f, sized()).scale)
        assertEquals(1f, MiniPlayerPip.window(look, MiniPlayerLayout.Card, 0f, 0f, 1f, sized()).scale)
    }

    @Test
    fun theLinesHaveTheButtonsRoomAndLargeTextStaysBesideTheCover() {
        fun lines(wanted: Float, look: MiniWindow = MiniWindow.Default) =
            MiniPlayerPip.window(look, MiniPlayerLayout.Card, 300f, 125f, wanted, sized()).let { it.window.lines to it.fontScale }
        // The three lines are 43.8 high beside a cover of 74: room enough, where the core has two over its buttons.
        assertEquals(MiniWindowLines.Three to 1f, lines(1f, MiniWindow.Default.copy(lines = MiniWindowLines.Two)))
        assertEquals(MiniWindowLines.Three to 1.3f, lines(1.3f))
        // Twice as large they are not, and the line being sung takes the artist's place: 30.6 high.
        assertEquals(MiniWindowLines.Two to 2f, lines(2f))
        val (two, scale) = lines(3f)
        assertEquals(MiniWindowLines.Two, two)
        assertEquals(74f / 30.6f, scale, 1e-4f)
        // Without the line being sung there are the title and the artist: 27.6 high.
        assertEquals(74f / 27.6f, lines(3f, MiniWindow.Default.copy(lyrics = false)).second, 1e-4f)
    }
}
