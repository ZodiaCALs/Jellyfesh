package org.jellyfesh.logic.lyrics

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.LyricDoc
import org.jellyfesh.logic.core.LyricFormat
import org.jellyfesh.logic.core.LyricsAlign
import org.jellyfesh.logic.core.LyricsHighlight
import org.jellyfesh.logic.core.LyricsSnapshot
import org.jellyfesh.logic.core.LyricsWeight
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.LyricLine
import org.jellyfesh.logic.core.NowPlaying
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.logic.core.Timing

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

    @Test
    fun theFirstFontIsTheAppsOwn() {
        assertEquals(null, LyricsLook.font(LyricsLook.Face.App.value))
        assertEquals("serif", LyricsLook.font(LyricsLook.Face.Serif.value))
        assertEquals("Noto Serif", LyricsLook.font(" Noto Serif "))
    }

    @Test
    fun aColourOfOnesOwnIsNoneOfTheSwatches() {
        assertTrue(LyricsLook.isCustom(LyricsHighlight.Custom(0x123456)))
        assertFalse(LyricsLook.isCustom(LyricsLook.Swatch.Orange.highlight))
        assertFalse(LyricsLook.isCustom(LyricsHighlight.Accent))
        // The swatches of docs/ui.md, in its order.
        assertEquals(
            listOf("FFFFFF", "FF5A5F", "FF9F0A", "FFD60A", "30D158", "64D2FF", "5E9EFF", "BF5AF2"),
            LyricsLook.Swatch.entries.map { "%06X".format(it.rgb) },
        )
    }

    @Test
    fun resettingTakesBackWhatTheMenuHoldsAndNothingElse() {
        val first = Settings(appIcon = "royal", showLyricsBar = false)
        assertFalse(LyricsLook.differs(first))
        val changed = first.copy(
            lyricsScale = 1.5f, lyricsFont = "serif", lyricsWeight = LyricsWeight.Heavy, lyricsColour = LyricsHighlight.Accent, wordByWord = false, wordRise = false,
            wordGrow = false, wordEstimate = true, lyricsAlign = LyricsAlign.Center, showTranslation = !first.showTranslation, showRomanization = !first.showRomanization, lyricsGradual = false,
        )
        assertTrue(LyricsLook.differs(changed))
        assertEquals(first, LyricsLook.reset(changed))
        // Each of them alone is a difference.
        assertTrue(LyricsLook.differs(first.copy(lyricsGradual = false)) && LyricsLook.differs(first.copy(wordEstimate = true)))
    }

    @Test
    fun theMenuIsThereWhileTheSongsOwnLyricsAre() {
        val playing = CoreState(nowPlaying = NowPlaying(7, TrackRef.Library(1), null, "Morning Harbour", "Glass Harbour", "Slow Tide", 180_000, null, null))
        fun lyrics(uid: Long, lines: List<LyricLine>) = LyricsSnapshot(uid, LyricDoc("en", Timing.Line, 0, emptyList(), lines, emptyList(), LyricFormat.Lrc, null), null, null)
        val line = LyricLine(0, 0, 1_000, null, "Slow tide, carry me", emptyList(), emptyList(), TextDir.Ltr)
        assertFalse(LyricsLook.offered(playing))
        assertTrue(LyricsLook.offered(playing.copy(lyrics = lyrics(7, listOf(line)))))
        assertFalse(LyricsLook.offered(playing.copy(lyrics = lyrics(7, emptyList()))), "the song has none")
        assertFalse(LyricsLook.offered(playing.copy(lyrics = lyrics(6, listOf(line)))), "the last song's")
    }

    @Test
    fun itSaysWhenTheSongsLyricsHaveNoTimesForWords() {
        fun lyrics(timing: Timing) = LyricsSnapshot(1, LyricDoc("en", timing, 0, emptyList(), emptyList(), emptyList(), LyricFormat.Lrc, null), null, null)
        assertTrue(LyricsLook.saysLinesOnly(Settings(), lyrics(Timing.Line)))
        assertFalse(LyricsLook.saysLinesOnly(Settings(), lyrics(Timing.Word)))
        assertFalse(LyricsLook.saysLinesOnly(Settings(), lyrics(Timing.Unsynced)))
        assertFalse(LyricsLook.saysLinesOnly(Settings(), null))
        assertFalse(LyricsLook.saysLinesOnly(Settings(wordEstimate = true), lyrics(Timing.Line)))
        assertFalse(LyricsLook.saysLinesOnly(Settings(wordByWord = false), lyrics(Timing.Line)))
    }
}
