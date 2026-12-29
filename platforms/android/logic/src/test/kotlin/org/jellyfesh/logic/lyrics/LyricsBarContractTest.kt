package org.jellyfesh.logic.lyrics

import java.io.File
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.double
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.jellyfesh.logic.core.LyricLine
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.time.LyricLineKind
import org.jellyfesh.logic.time.LyricPlace
import org.jellyfesh.logic.timelineOf

/**
 * The lyrics bar port against tests/contract/lyrics-bar.json, recorded from the core's
 * `lyrics_bar`: the line, the next line and what the line is exactly, each word's progress and the
 * line's progress within 1e-6 (the file rounds them to millionths). Where the lyrics stay is
 * replayed from lyrics-cursor.json too, which has more pauses.
 */
class LyricsBarContractTest {
    private val contract: JsonObject by lazy { read("lyrics-bar.json") }

    private fun read(name: String): JsonObject {
        var dir: File? = File("").absoluteFile
        while (dir != null && !dir.resolve("tests/contract/$name").isFile) dir = dir.parentFile
        val file = requireNotNull(dir) { "tests/contract/$name not found" }.resolve("tests/contract/$name")
        return Json.parseToJsonElement(file.readText()).jsonObject.also { assertEquals(2, it["version"]!!.jsonPrimitive.int, name) }
    }

    private fun longs(o: JsonObject, name: String): LongArray =
        (o[name] as JsonArray).map { it.jsonPrimitive.long }.toLongArray()

    private fun timeline(o: JsonObject) = TimelineArrays(
        lineStarts = longs(o, "line_starts"),
        lineEnds = longs(o, "line_ends"),
        segmentStarts = longs(o, "segment_starts"),
        segmentLines = longs(o, "segment_lines"),
        wordOffsets = longs(o, "word_offsets"),
        wordStarts = longs(o, "word_starts"),
        wordEnds = longs(o, "word_ends"),
        lineKinds = o["line_kinds"]!!.jsonArray.map { LyricLineKind.valueOf(it.jsonPrimitive.content) },
        placeStarts = longs(o, "place_starts"),
        placeLines = longs(o, "place_lines"),
        placeCurrent = o["place_current"]!!.jsonArray.map { it.jsonPrimitive.boolean },
    )

    private fun JsonObject.line(name: String): Int? = this[name].let { if (it == null || it is JsonNull) null else it.jsonPrimitive.int }

    /** The other tests' own timelines ([timelineOf]) are built as the core builds these. */
    @Test
    fun theTestsTimelinesAreTheCores() {
        for (case in contract["cases"]!!.jsonArray) {
            val t = timeline(case.jsonObject["timeline"]!!.jsonObject)
            val lines = t.lineStarts.indices.map { i ->
                val end = t.lineEnds[i].takeIf { it != TimelineArrays.NONE }
                LyricLine(i, t.lineStarts[i], end, null, "", emptyList(), emptyList(), TextDir.Auto)
            }
            val built = timelineOf(lines)
            assertEquals(t.segmentStarts.toList(), built.segmentStarts.toList())
            assertEquals(t.segmentLines.toList(), built.segmentLines.toList())
        }
    }

    @Test
    fun replaysTheContract() {
        val cases = contract["cases"]!!.jsonArray
        assertTrue(cases.isNotEmpty())
        var checked = 0
        for (case in cases) {
            val c = case.jsonObject
            val name = c["name"]!!.jsonPrimitive.content
            val t = timeline(c["timeline"]!!.jsonObject)
            for (q in c["queries"]!!.jsonArray) {
                val query = q.jsonObject
                val at = query["t"]!!.jsonPrimitive.long
                val bar = LyricsBars.bar(t, at)
                val where = "$name at $at"
                assertEquals(query.line("line"), bar.line, "$where: line")
                assertEquals(query.line("next"), bar.next, "$where: next")
                assertEquals(query["current"]!!.jsonPrimitive.boolean, bar.current, "$where: current")
                assertEquals(query["dots"]!!.jsonPrimitive.boolean, bar.dots, "$where: dots")
                // The one-line views' line says the same, and before the first line the one to come.
                val line = LyricsBarLine(bar.line ?: bar.next, bar.dots, dim = bar.line != null && !bar.current)
                assertEquals(line, LyricsBars.line(t, at), "$where: the line shown")
                val words = query["words"]!!.jsonArray.map { it.jsonPrimitive.double }
                assertEquals(words.size, bar.words.size, "$where: words")
                words.zip(bar.words).forEachIndexed { i, (want, got) ->
                    assertTrue(abs(want - got) <= 1e-6, "$where: word $i is $got, not $want")
                }
                val progress = query["line_progress"]!!.jsonPrimitive.double
                assertTrue(abs(progress - bar.lineProgress) <= 1e-6, "$where: line progress is ${bar.lineProgress}, not $progress")
                checked++
            }
        }
        assertTrue(checked > 20, "only $checked queries")
    }

    @Test
    fun theLyricsStayWhereTheCoreSays() {
        var checked = 0
        for (case in read("lyrics-cursor.json")["cases"]!!.jsonArray) {
            val c = case.jsonObject
            val t = timeline(c["timeline"]!!.jsonObject)
            for (q in c["queries"]!!.jsonArray) {
                val query = q.jsonObject
                val at = query["t"]!!.jsonPrimitive.long
                val where = "${c["name"]!!.jsonPrimitive.content} at $at"
                assertEquals(LyricPlace(query.line("place"), query["current"]!!.jsonPrimitive.boolean), LyricsBars.place(t, at), where)
                assertEquals(query.line("line"), LyricsBars.activeLine(t, at), where)
                checked++
            }
        }
        assertTrue(checked > 100, "only $checked queries")
    }
}
