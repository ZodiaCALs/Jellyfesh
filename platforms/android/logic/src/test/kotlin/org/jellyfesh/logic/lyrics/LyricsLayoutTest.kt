package org.jellyfesh.logic.lyrics

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.jellyfesh.logic.core.AuxKind
import org.jellyfesh.logic.core.AuxLine
import org.jellyfesh.logic.core.AuxTrack
import org.jellyfesh.logic.core.LyricDoc
import org.jellyfesh.logic.core.LyricFormat
import org.jellyfesh.logic.core.LyricLine
import org.jellyfesh.logic.core.LyricWord
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.core.Timing
import org.jellyfesh.logic.time.LyricCursor

class LyricsLayoutTest {
    private fun word(text: String, start: Long, end: Long, joins: Boolean = false) = LyricWord(start, end, text, joins)

    private fun line(id: Int, text: String, words: List<LyricWord> = emptyList(), background: List<LyricWord> = emptyList()) =
        LyricLine(id, id * 1_000L, id * 1_000L + 900, null, text, words, background, TextDir.Auto)

    private fun doc(lines: List<LyricLine>, tracks: List<AuxTrack> = emptyList(), timing: Timing = Timing.Word) =
        LyricDoc("en", timing, 0, emptyList(), lines, tracks, LyricFormat.Ttml, null)

    @Test
    fun wordTimedLinesAreBuiltFromTheirWords() {
        val row = LyricsLayout.rows(
            doc(listOf(line(0, "ignored", listOf(word("Every", 0, 100), word("rope", 100, 200), word("and", 200, 300))))),
            showTranslation = true,
            showRomanization = true,
        ).single()
        assertEquals("Every rope and", row.text)
        assertEquals(listOf(0..4, 6..9, 11..13), row.wordRanges)
    }

    @Test
    fun joinedWordsHaveNoSpace() {
        val (text, ranges) = LyricsLayout.displayText(line(0, "", listOf(word("清", 0, 1, joins = true), word("晨", 1, 2))))
        assertEquals("清晨", text)
        assertEquals(listOf(0..0, 1..1), ranges)
    }

    @Test
    fun textWithoutATimeOfItsOwnStaysInTheLine() {
        val (text, ranges) = LyricsLayout.displayText(line(0, "(ooh), yeah !", listOf(word("yeah", 0, 100))))
        assertEquals("(ooh), yeah !", text)
        assertEquals(listOf(7..10), ranges)
        // "at" without a time is in "that" too; the timed one stands alone.
        assertEquals(listOf(5..6), LyricsLayout.displayText(line(0, "that at", listOf(word("at", 0, 100)))).second)
        assertEquals(listOf(0..1, 3..4, 6..7), LyricsLayout.displayText(line(0, "la la la", List(3) { word("la", it * 100L, it * 100L + 90) })).second)
        val syllables = listOf(word("won", 0, 1, joins = true), word("der", 1, 2, joins = true), word("ful", 2, 3), word("night", 3, 4))
        assertEquals(listOf(0..2, 3..5, 6..8, 10..14), LyricsLayout.displayText(line(0, "wonderful night", syllables)).second)
    }

    /** jf-lyrics' own golden documents (core/jf-lyrics/tests/golden): every line keeps its text, with its words in order. */
    @Test
    fun everyLineOfTheGoldenDocumentsKeepsItsText() {
        var dir: File? = File("").absoluteFile
        while (dir != null && !dir.resolve("core/jf-lyrics/tests/golden").isDirectory) dir = dir.parentFile
        val golden = requireNotNull(dir) { "core/jf-lyrics/tests/golden not found" }.resolve("core/jf-lyrics/tests/golden")
        var timed = 0
        for (file in golden.walkTopDown().filter { it.extension == "json" }) {
            val lines = (Json.parseToJsonElement(file.readText()) as? JsonObject)?.get("lines") as? JsonArray ?: continue
            lines.map { it.jsonObject }.forEachIndexed { i, json ->
                val words = json["words"]!!.jsonArray.map { it.jsonObject }.map {
                    word(it["text"]!!.jsonPrimitive.content, it["start_ms"]!!.jsonPrimitive.long, it["end_ms"]!!.jsonPrimitive.long, it["joins_next"]!!.jsonPrimitive.boolean)
                }
                val text = json["text"]!!.jsonPrimitive.content
                val (shown, ranges) = LyricsLayout.displayText(line(i, text, words))
                assertEquals(text, shown, "${file.name}, line $i")
                assertEquals(words.map { it.text }, ranges.map { shown.substring(it) }, "${file.name}, line $i")
                timed += words.size
            }
        }
        assertTrue(timed > 50, "$timed timed words")
    }

    @Test
    fun auxiliaryTracksFollowTheSettings() {
        val tracks = listOf(
            AuxTrack(AuxKind.Translation, "zh-Hans", mapOf(0 to AuxLine("清晨", emptyList()))),
            AuxTrack(AuxKind.Romanization, "ja-Latn", mapOf(0 to AuxLine("asa", emptyList()), 1 to AuxLine(" ", emptyList()))),
        )
        val d = doc(listOf(line(0, "Morning"), line(1, "Night")), tracks)
        val shown = LyricsLayout.rows(d, showTranslation = true, showRomanization = true)
        assertEquals("清晨", shown[0].translation)
        assertEquals("asa", shown[0].romanization)
        assertNull(shown[1].romanization, "blank lines are dropped")
        val hidden = LyricsLayout.rows(d, showTranslation = false, showRomanization = false)
        assertNull(hidden[0].translation)
        assertNull(hidden[0].romanization)
    }

    @Test
    fun backgroundVocalsAndGaps() {
        val rows = LyricsLayout.rows(doc(listOf(line(0, "Main", background = listOf(word("ooh", 0, 1))), line(1, ""))), true, true)
        assertEquals("ooh", rows[0].background)
        assertTrue(rows[1].isGap)
        // Background vocals alone are something to sing.
        assertFalse(LyricsLayout.rows(doc(listOf(line(0, "", background = listOf(word("ooh", 0, 1))))), true, true)[0].isGap)
        assertFalse(LyricsLayout.rows(doc(listOf(line(0, "")), timing = Timing.Unsynced), true, true)[0].isGap)
    }

    @Test
    fun theSweepFollowsTheCursor() {
        val row = LyricsLayout.rows(doc(listOf(line(0, "", listOf(word("Every", 0, 100), word("rope", 100, 200))))), true, true)[0]
        assertEquals(Sweep.NoneSung, LyricsLayout.sweep(row, LyricCursor(0, null, 0f), reduceMotion = false))
        assertEquals(Sweep(0, 0..4, 0.5f), LyricsLayout.sweep(row, LyricCursor(0, 0, 0.5f), reduceMotion = false))
        // A finished word lights the space after it too.
        assertEquals(Sweep(6, null, 0f), LyricsLayout.sweep(row, LyricCursor(0, 0, 1f), reduceMotion = false))
        assertEquals(Sweep(10, null, 0f), LyricsLayout.sweep(row, LyricCursor(0, 1, 1f), reduceMotion = false))
        // Between two lines, when the cursor has left it, all of the line is sung.
        assertEquals(Sweep.allSung(row), LyricsLayout.sweep(row, LyricCursor.None, reduceMotion = false))
        assertEquals(Sweep.allSung(row), LyricsLayout.sweep(row, LyricCursor(1, null, 0f), reduceMotion = false))
        // Reduced motion lights the whole active line at once.
        assertEquals(Sweep.allSung(row), LyricsLayout.sweep(row, LyricCursor(0, 0, 0.1f), reduceMotion = true))
    }

    @Test
    fun lineTimedLinesLightWhole() {
        val row = LyricsLayout.rows(doc(listOf(line(0, "Hold still")), timing = Timing.Line), true, true)[0]
        assertEquals(Sweep(10, null, 0f), LyricsLayout.sweep(row, LyricCursor(0, null, 0f), reduceMotion = false))
    }

    @Test
    fun cjkDetection() {
        assertTrue(LyricsLayout.isCjk("清晨把港湾"))
        assertTrue(LyricsLayout.isCjk("あさ"))
        assertTrue(LyricsLayout.isCjk("아침"))
        assertFalse(LyricsLayout.isCjk("Morning folds the harbour"))
        assertFalse(LyricsLayout.isCjk("صباح"))
    }

    @Test
    fun anchorOffsetCentresTheLine() {
        assertEquals(354, LyricsLayout.anchorOffsetPx(1_000, 52, 0.38f))
        assertEquals(0, LyricsLayout.anchorOffsetPx(100, 400, 0.38f))
    }

    @Test
    fun followModePausesForFourSeconds() {
        val follow = LyricsFollow()
        assertTrue(follow.isFollowing(0))
        follow.userScrolled(10_000)
        assertFalse(follow.isFollowing(13_999))
        assertEquals(1, follow.resumesInMs(13_999))
        assertTrue(follow.isFollowing(14_000))
    }

    @Test
    fun sweepGeometryLightsRowsInReadingOrder() {
        val boxes = listOf(Box(0f, 0f, 10f, 20f), Box(10f, 0f, 20f, 20f), Box(0f, 30f, 10f, 50f))
        val rows = SweepGeometry.rows(boxes)
        assertEquals(listOf(Box(0f, 0f, 20f, 20f), Box(0f, 30f, 10f, 50f)), rows)
        // Half of 30 px of width: the whole first row's 15 px.
        assertEquals(listOf(Box(0f, 0f, 15f, 20f)), SweepGeometry.lit(rows, 0.5f, rtl = false))
        assertEquals(listOf(Box(0f, 0f, 20f, 20f), Box(0f, 30f, 5f, 50f)), SweepGeometry.lit(rows, 25f / 30f, rtl = false))
        // Right to left lights from the right edge.
        assertEquals(listOf(Box(5f, 0f, 20f, 20f)), SweepGeometry.lit(rows, 0.5f, rtl = true))
        assertEquals(emptyList(), SweepGeometry.lit(rows, 0f, rtl = false))
    }

    @Test
    fun theLyricsBarFillsWordsByTheCoresProgress() {
        val row = LyricRow(0, "one two three", listOf(0..2, 4..6, 8..12), 0, null, null, null, org.jellyfesh.logic.core.TextDir.Ltr, cjk = false, isGap = false)
        // The first word sung, the second half-way.
        assertEquals(Sweep(4, 4..6, 0.5f), LyricsLayout.barSweep(row, LyricsBar(0, 1, listOf(1f, 0.5f, 0f), 0.4f), reduceMotion = false))
        // Every word sung: the whole line, with the gap after it.
        assertEquals(Sweep(13, null, 0f), LyricsLayout.barSweep(row, LyricsBar(0, 1, listOf(1f, 1f, 1f), 1f), reduceMotion = false))
        // Before the first word.
        assertEquals(Sweep(0, null, 0f), LyricsLayout.barSweep(row, LyricsBar(0, 1, listOf(0f, 0f, 0f), 0f), reduceMotion = false))
        // Reduced motion lights the line whole.
        assertEquals(Sweep.allSung(row), LyricsLayout.barSweep(row, LyricsBar(0, 1, listOf(0.2f, 0f, 0f), 0.1f), reduceMotion = true))
    }

    @Test
    fun aLineWithoutWordTimingFillsByItsProgress() {
        val row = LyricRow(0, "a timed line", emptyList(), 0, null, null, null, org.jellyfesh.logic.core.TextDir.Ltr, cjk = false, isGap = false)
        assertEquals(Sweep(0, 0 until 12, 0.25f), LyricsLayout.barSweep(row, LyricsBar(0, null, emptyList(), 0.25f), reduceMotion = false))
        assertEquals(Sweep.NoneSung, LyricsLayout.barSweep(row, LyricsBar(0, null, emptyList(), 0f), reduceMotion = false))
        assertEquals(Sweep.allSung(row), LyricsLayout.barSweep(row, LyricsBar(0, null, emptyList(), 1f), reduceMotion = false))
    }
}
