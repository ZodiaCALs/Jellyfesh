package org.jellyfesh.logic.nav

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** Faster switching (ADR-0045): the switching tokens and what reduced motion makes of them. */
class SwitchMotionTest {
    private val tokens: JsonObject by lazy {
        var dir: File? = File("").absoluteFile
        while (dir != null && !dir.resolve("design/tokens.json").isFile) dir = dir.parentFile
        Json.parseToJsonElement(requireNotNull(dir) { "design/tokens.json not found" }.resolve("design/tokens.json").readText()).jsonObject
    }

    private fun ms(group: String, key: String): Int =
        tokens.getValue(group).jsonObject.getValue(key).jsonObject.getValue("\$value").jsonObject.getValue("value").jsonPrimitive.double.toInt()

    private fun text(group: String, key: String): String =
        tokens.getValue(group).jsonObject.getValue(key).jsonObject.getValue("\$value").jsonPrimitive.content

    @Test
    fun lengthsAreTheSwitchingTokens() {
        assertEquals(ms("switching", "page-in"), SwitchMotion.PAGE_IN_MS)
        assertEquals(ms("switching", "page-back"), SwitchMotion.PAGE_BACK_MS)
        assertEquals(ms("switching", "now-playing-open"), SwitchMotion.NOW_PLAYING_OPEN_MS)
        assertEquals(ms("switching", "now-playing-close"), SwitchMotion.NOW_PLAYING_CLOSE_MS)
        assertEquals(ms("switching", "popup"), SwitchMotion.POPUP_MS)
        assertEquals(ms("motion", "dur-1"), SwitchMotion.REDUCED_MAX_MS)
        assertEquals("Deeper ${SwitchMotion.NOW_PLAYING_OPEN_MS} ms", text("player", "open-now-playing"))
        assertEquals("Back ${SwitchMotion.NOW_PLAYING_CLOSE_MS} ms", text("player", "close-now-playing"))
    }

    @Test
    fun switchesAreQuickerThanTheMistyDurationsTheyReplace() {
        assertTrue(SwitchMotion.PAGE_IN_MS < ms("motion", "dur-2"))
        assertTrue(SwitchMotion.PAGE_BACK_MS < ms("motion", "dur-1"))
        assertTrue(SwitchMotion.POPUP_MS < ms("motion", "dur-2"))
        assertTrue(SwitchMotion.NOW_PLAYING_OPEN_MS < 320, "Misty's Deeper was 320 ms")
        assertTrue(SwitchMotion.NOW_PLAYING_CLOSE_MS < SwitchMotion.NOW_PLAYING_OPEN_MS, "closing is quicker than opening")
    }

    @Test
    fun reducedMotionFadesForAtMostDur1() {
        assertEquals(180, SwitchMotion.pageMs(back = false, reduceMotion = false))
        assertEquals(120, SwitchMotion.pageMs(back = true, reduceMotion = false))
        assertEquals(160, SwitchMotion.pageMs(back = false, reduceMotion = true))
        assertEquals(120, SwitchMotion.pageMs(back = true, reduceMotion = true))
        assertEquals(240, SwitchMotion.nowPlayingMs(opening = true, reduceMotion = false))
        assertEquals(200, SwitchMotion.nowPlayingMs(opening = false, reduceMotion = false))
        assertEquals(160, SwitchMotion.nowPlayingMs(opening = true, reduceMotion = true))
        assertEquals(160, SwitchMotion.nowPlayingMs(opening = false, reduceMotion = true))
    }
}
