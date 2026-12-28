package org.jellyfesh.logic.lyrics

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.SpanTimeline
import org.jellyfesh.logic.Stay
import org.jellyfesh.logic.core.LyricDoc
import org.jellyfesh.logic.core.LyricFormat
import org.jellyfesh.logic.core.LyricLine
import org.jellyfesh.logic.core.LyricWord
import org.jellyfesh.logic.core.LyricsSnapshot
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.core.Timing
import org.jellyfesh.logic.time.LyricLineKind
import org.jellyfesh.logic.timelineOf

class LyricsBarTest {
    private fun doc(timing: Timing) = LyricDoc(
        language = "en",
        timing = timing,
        offsetMs = 0,
        agents = emptyList(),
        lines = listOf(LyricLine(0, 1_000, 2_000, null, "one two", listOf(LyricWord(1_000, 1_500, "one", false), LyricWord(1_500, 2_000, "two", false)), emptyList(), TextDir.Ltr)),
        tracks = emptyList(),
        format = LyricFormat.EnhancedLrc,
        origin = null,
    )

    private val timeline = SpanTimeline(listOf(SpanTimeline.Span(0, 0, 1_000, 1_500), SpanTimeline.Span(0, 1, 1_500, 2_000)))

    @Test
    fun theBarShowsTimedLyricsOfTheSongPlayingHere() {
        val lyrics = LyricsSnapshot(1, doc(Timing.Word), timeline, null)
        assertTrue(LyricsBars.shows(showLyricsBar = true, lyrics = lyrics, remote = false))
        assertFalse(LyricsBars.shows(showLyricsBar = false, lyrics = lyrics, remote = false), "Show Lyrics Bar is off")
        assertFalse(LyricsBars.shows(true, lyrics, remote = true), "a remote session's song has no lyrics here")
        assertFalse(LyricsBars.shows(true, lyrics.copy(doc = doc(Timing.Unsynced)), false), "unsynced lyrics have no line to follow")
        assertFalse(LyricsBars.shows(true, lyrics.copy(timeline = null), false))
        assertFalse(LyricsBars.shows(true, null, false))
        assertTrue(LyricsBars.shows(true, lyrics.copy(doc = doc(Timing.Line)), false), "line-timed lyrics show too")
    }

    @Test
    fun beforeTheFirstLineTheBarShowsTheOneToCome() {
        val row = LyricsLayout.rows(doc(Timing.Word), showTranslation = true, showRomanization = true)[0]
        assertEquals(LyricsBarLine(0, dots = false, dim = false), LyricsBars.line(timeline.arrays, 500))
        assertEquals(LyricsBarLine(0, dots = false, dim = false), LyricsBars.line(timeline.arrays, 1_200))
        assertNull(LyricsBars.line(timelineOf(emptyList()), 500).line)
        // It is not lit before it is sung, whatever the timing and with reduced motion too.
        assertEquals(Sweep.NoneSung, LyricsLayout.barSweep(row, LyricsBars.bar(timeline.arrays, 500), reduceMotion = true))
        assertEquals(Sweep(0, 0..2, 0.4f), LyricsLayout.barSweep(row, LyricsBars.bar(timeline.arrays, 1_200), reduceMotion = false))
    }

    @Test
    fun aOneLineViewKeepsTheLineInAPauseAndShowsAnInstrumentalsDots() {
        fun line(id: Int, startMs: Long, endMs: Long) = LyricLine(id, startMs, endMs, null, "", emptyList(), emptyList(), TextDir.Ltr)
        val lines = listOf(line(0, 1_000, 3_000), line(1, 5_000, 5_500), line(2, 5_500, 12_000), line(3, 12_000, 14_000), line(4, 30_000, 32_000))
        val timeline = timelineOf(
            lines,
            stays = listOf(Stay(1_000, 0), Stay(5_500, 2), Stay(12_000, 3), Stay(14_000, 3, current = false), Stay(30_000, 4)),
            kinds = listOf(LyricLineKind.Words, LyricLineKind.End, LyricLineKind.Dots, LyricLineKind.Words, LyricLineKind.Words),
        )
        // In the pause the line is all sung, though it has no word times; the next one has words.
        assertEquals(LyricsBar(0, 3, emptyList(), 0.5f, current = true), LyricsBars.bar(timeline, 2_000))
        assertEquals(LyricsBar(0, 3, emptyList(), 1f, current = true), LyricsBars.bar(timeline, 4_000))
        assertEquals(LyricsBarLine(0, dots = false, dim = false), LyricsBars.line(timeline, 5_200))
        assertEquals(LyricsBarLine(2, dots = true, dim = false), LyricsBars.line(timeline, 6_000))
        assertEquals(LyricsBarLine(3, dots = false, dim = true), LyricsBars.line(timeline, 20_000))
    }
}
