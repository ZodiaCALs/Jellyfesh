package org.jellyfesh.logic.lyrics

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.LyricDoc
import org.jellyfesh.logic.core.LyricFormat
import org.jellyfesh.logic.core.LyricLine
import org.jellyfesh.logic.core.LyricWord
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.core.Timing
import org.jellyfesh.logic.player.LyricLineRole
import org.jellyfesh.logic.timelineOf

/**
 * The current line between two lines ([LyricPlaces]), on invented lyrics as the core reads them:
 * a line's missing end is the next one's start, a blank timed line stays as an empty one. The
 * same cases as Jellyfesh Web's (platforms/web/tests/unit/lyricPlace.test.ts).
 */
class LyricPlacesTest {
    /** A line from [start] to [end] (null: it never ends), in seconds; words share its time evenly. */
    private class Sung(val start: Double, val end: Double?, val text: String, val words: Boolean = false, val background: String? = null)

    private class Views(lines: List<Sung>, songEnd: Double?) {
        private val doc = LyricDoc(
            language = "en",
            timing = if (lines.any { it.words }) Timing.Word else Timing.Line,
            offsetMs = 0,
            agents = emptyList(),
            lines = lines.mapIndexed { i, line ->
                val start = ms(line.start)
                val end = line.end?.let(::ms)
                val texts = if (line.words) line.text.split(' ') else emptyList()
                val each = if (texts.isEmpty()) 0 else (end!! - start) / texts.size
                LyricLine(
                    id = i,
                    startMs = start,
                    endMs = end,
                    agent = null,
                    text = line.text,
                    words = texts.mapIndexed { w, text -> LyricWord(start + w * each, start + (w + 1) * each, text, joinsNext = false) },
                    background = listOfNotNull(line.background?.let { LyricWord(start, start, it, joinsNext = false) }),
                    direction = TextDir.Ltr,
                )
            },
            tracks = emptyList(),
            format = LyricFormat.Ttml,
            origin = null,
        )
        val timeline = timelineOf(doc.lines)
        val places = LyricPlaces.of(LyricsLayout.rows(doc, showTranslation = true, showRomanization = true), timeline, songEnd?.let(::ms))

        fun at(seconds: Double): Pair<Int?, Boolean> = places.at(ms(seconds)).let { it.line to it.current }

        /** The lines' looks: + the current one, - sung, . to come. */
        fun look(seconds: Double): String {
            val place = places.at(ms(seconds))
            return places.kinds.indices.joinToString("") {
                when (place.role(it)) {
                    LyricLineRole.Active -> "+"
                    LyricLineRole.Sung -> "-"
                    LyricLineRole.Upcoming -> "."
                }
            }
        }

        fun bar(seconds: Double): LyricsBar = places.bar(ms(seconds))
    }

    private fun views(vararg lines: Sung, songEnd: Double? = null) = Views(lines.toList(), songEnd)

    @Test
    fun theLineJustSungStaysTheCurrentOneUntilTheNextBegins() {
        val v = views(Sung(1.0, 3.0, "Morning light"), Sung(5.0, 7.0, "Evening tide"), Sung(7.0, 9.0, "Night"))
        assertEquals(null to false, v.at(0.999))
        assertEquals("...", v.look(0.999))
        assertEquals("+..", v.look(1.0))
        assertEquals("+..", v.look(2.999))
        // The gap from 3 s to 5 s changes nothing: the line stays lit, those to come stay as they are.
        assertEquals("+..", v.look(3.0))
        assertEquals("+..", v.look(4.999))
        assertEquals("-+.", v.look(5.0))
        assertEquals("--+", v.look(7.0))
    }

    @Test
    fun itDimsInAGapOfAboutEightSecondsAndTheLyricsStayWhereTheyAre() {
        val v = views(Sung(1.0, 3.0, "Morning light"), Sung(11.0, 13.0, "Evening tide"))
        assertEquals("+.", v.look(2.999))
        assertEquals(0 to false, v.at(3.0))
        assertEquals("-.", v.look(3.0))
        assertEquals("-.", v.look(10.999))
        assertEquals("-+", v.look(11.0))
        assertEquals("+.", views(Sung(1.0, 3.0, "Morning light"), Sung(10.999, 13.0, "Evening tide")).look(10.998))
    }

    @Test
    fun anInstrumentalTheLyricsMarkIsTheCurrentLineAsDots() {
        val v = views(Sung(1.0, 3.0, "Morning light"), Sung(3.0, 7.0, ""), Sung(7.0, null, "Evening tide"))
        assertEquals(listOf(LyricLineKind.Words, LyricLineKind.Dots, LyricLineKind.Words), v.places.kinds)
        assertEquals("+..", v.look(2.999))
        assertEquals("-+.", v.look(3.0))
        assertEquals("--+", v.look(7.0))
    }

    @Test
    fun aShortMarkOnlyEndsTheLineBeforeIt() {
        val v = views(Sung(1.0, 3.0, "Morning light"), Sung(3.0, 6.9, ""), Sung(6.9, null, "Evening tide"))
        assertEquals(listOf(LyricLineKind.Words, LyricLineKind.End, LyricLineKind.Words), v.places.kinds)
        assertEquals(0 to true, v.at(3.0))
        assertEquals(0 to true, v.at(6.899))
        assertEquals(2 to true, v.at(6.9))
        assertEquals(LyricLineRole.Upcoming, v.places.at(5_000).role(2))
    }

    @Test
    fun anInstrumentalStartsWhereTheLyricsPutIt() {
        // The line ends at 2 s, the mark comes at 5 s: until then the line stays.
        val v = views(Sung(1.0, 2.0, "Morning light", words = true), Sung(5.0, 12.0, ""), Sung(12.0, null, "Evening tide"))
        assertEquals(0 to true, v.at(2.0))
        assertEquals(0 to true, v.at(4.999))
        assertEquals(1 to true, v.at(5.0))
        assertEquals(2 to true, v.at(12.0))
    }

    @Test
    fun oneRowOfDotsHoweverManyMarksAGapHas() {
        val v = views(Sung(1.0, 3.0, "Morning light"), Sung(3.0, 6.0, ""), Sung(6.0, 12.0, ""), Sung(12.0, null, "Evening tide"))
        assertEquals(listOf(LyricLineKind.Words, LyricLineKind.Dots, LyricLineKind.End, LyricLineKind.Words), v.places.kinds)
        assertEquals(1 to true, v.at(6.0))
        assertEquals(1 to true, v.at(11.999))
    }

    @Test
    fun anInstrumentalMayComeBeforeTheFirstLine() {
        val v = views(Sung(0.0, 9.0, ""), Sung(9.0, null, "Morning light"))
        assertEquals(listOf(LyricLineKind.Dots, LyricLineKind.Words), v.places.kinds)
        assertEquals("+.", v.look(0.0))
        val short = views(Sung(0.0, 2.0, ""), Sung(2.0, null, "Morning light"))
        assertEquals(LyricLineKind.End, short.places.kinds[0])
        assertEquals(null to false, short.at(0.0))
        assertEquals(LyricLineRole.Upcoming, short.places.at(0).role(1))
    }

    @Test
    fun aLineOfBackgroundVocalsAloneIsNoGap() {
        val v = views(Sung(1.0, 3.0, "Morning light"), Sung(3.0, 9.0, "", background = "ooh"), Sung(9.0, 11.0, "Evening tide"))
        assertEquals(List(3) { LyricLineKind.Words }, v.places.kinds)
        assertEquals("-+.", v.look(5.0))
    }

    @Test
    fun afterTheLastLineTheSongsEndClosesTheGap() {
        val lines = arrayOf(Sung(1.0, 3.0, "Morning light"), Sung(4.0, 6.0, "Evening tide"))
        assertEquals("-+", views(*lines, songEnd = 13.999).look(13.998))
        assertEquals("--", views(*lines, songEnd = 14.0).look(6.0))
        assertEquals(1 to false, views(*lines, songEnd = 14.0).at(14.0))
        assertEquals("--", views(*lines).look(6.0), "an end that is not known is far")
        // A last line without an end is sung to the end of the song.
        assertEquals("-+", views(Sung(1.0, 3.0, "Morning light"), Sung(3.0, null, "Evening tide"), songEnd = 60.0).look(59.999))
    }

    @Test
    fun thereAreNoDotsAfterTheLastLine() {
        val v = views(Sung(1.0, 3.0, "Morning light"), Sung(3.0, null, ""), songEnd = 60.0)
        assertEquals(listOf(LyricLineKind.Words, LyricLineKind.End), v.places.kinds)
        assertEquals(0 to true, v.at(2.999))
        assertEquals(0 to false, v.at(3.0))
    }

    @Test
    fun theShorterOfTwoVoicesStaysDimWhenTheLongerOneGoesOn() {
        val v = views(Sung(1.0, 9.0, "Morning light, morning light"), Sung(3.0, 5.0, "and evening"), Sung(12.0, 14.0, "Night"))
        assertEquals("+..", v.look(2.0))
        assertEquals("-+.", v.look(4.0))
        // The second voice is over: it does not turn bright again.
        assertEquals("+-.", v.look(6.0))
        assertEquals("+-.", v.look(9.5))
        assertEquals(0, v.bar(9.5).line)
        assertEquals("--+", v.look(12.0))
    }

    @Test
    fun placesChangeOnlyWhereTheTimelineDoes() {
        val songs = listOf(
            views(Sung(0.0, 9.0, ""), Sung(9.0, 10.0, "One"), Sung(10.0, 11.0, ""), Sung(11.0, 20.0, "Two"), Sung(20.0, 31.0, ""), Sung(31.0, 33.0, "Three"), Sung(33.0, null, "")),
            views(Sung(1.0, 9.0, "One"), Sung(3.0, 5.0, "two"), Sung(12.0, 14.0, "Three"), Sung(30.0, 31.0, "Four")),
            views(Sung(1.0, 2.0, "one two", words = true), Sung(4.0, 5.0, "three four", words = true), Sung(20.0, null, "five six")),
        )
        for (v in songs) {
            var last = v.places.at(-1)
            for (t in 0L..40_000L) {
                val now = v.places.at(t)
                if (now != last) assertTrue(t in v.timeline.segmentStarts, "the place changes at $t")
                last = now
            }
        }
    }

    @Test
    fun aOneLineViewShowsWhatTheCoresBarShowsWhileALineIsSung() {
        val v = views(Sung(1.0, 2.0, "one two", words = true), Sung(4.0, 5.0, "three four", words = true), Sung(8.0, null, "five six"))
        for (t in 0L..9_000L step 125) {
            assertEquals(LyricsBars.bar(v.timeline, t), v.places.bar(t), "$t")
            assertEquals(t >= 1_000, v.places.at(t).current, "$t")
        }
        // Before the first line, the one to come.
        assertEquals(0, v.places.shownLine(v.places.at(500)))
        assertEquals(0, v.places.shownLine(v.places.at(3_000)))
        assertEquals(1, v.places.shownLine(v.places.at(4_000)))
    }

    @Test
    fun aOneLineViewKeepsTheLineThroughTheLyricsMarkForItsEnd() {
        val v = views(Sung(1.0, 2.0, "one two", words = true), Sung(2.0, 4.0, ""), Sung(4.0, null, "three"))
        assertEquals(LyricsBar(0, 2, listOf(1f, 0.5f), 0.75f), v.bar(1.75))
        assertEquals(LyricsBar(0, 2, listOf(1f, 1f), 1f), v.bar(3.0))
        assertEquals(LyricsBar(2, null, emptyList(), 0f), v.bar(4.0))
    }

    @Test
    fun aLineWithoutWordTimesStaysWholeInAGapToo() {
        // The core's own answer there is 0 (nothing to fill); a view would let the line go dark.
        val v = views(Sung(1.0, 3.0, "Morning light"), Sung(5.0, 7.0, "Evening tide"))
        assertEquals(LyricsBar(0, 1, emptyList(), 0.5f), v.bar(2.0))
        assertEquals(LyricsBar(0, 1, emptyList(), 1f), v.bar(4.0))
    }

    @Test
    fun aOneLineViewShowsAnInstrumentalsDotsAndTheNextLineWithWords() {
        val v = views(Sung(1.0, 3.0, "One"), Sung(3.0, 12.0, ""), Sung(12.0, null, "Two"))
        val place = v.places.at(5_000)
        assertEquals(1, v.places.shownLine(place))
        assertEquals(LyricLineKind.Dots, v.places.kinds[1])
        assertTrue(place.current)
        assertEquals(2, v.bar(5.0).next)
        // In a long gap without a mark the line stays, and has dimmed.
        val long = views(Sung(1.0, 3.0, "One"), Sung(20.0, 22.0, "Two"))
        assertEquals(0, long.places.shownLine(long.places.at(5_000)))
        assertFalse(long.places.at(5_000).current)
    }

    @Test
    fun lyricsWithoutTimesHaveNoPlaces() {
        val none = TimelineArrays(LongArray(0), LongArray(0), LongArray(0), LongArray(0), LongArray(0), LongArray(0), LongArray(0))
        val places = LyricPlaces.of(emptyList(), none, null)
        assertEquals(LyricPlace.Nowhere, places.at(10_000))
        assertNull(places.shownLine(places.at(10_000)))
        assertEquals(LyricsBar.Empty, places.bar(10_000))
    }

    private companion object {
        fun ms(seconds: Double): Long = Math.round(seconds * 1_000)
    }
}
