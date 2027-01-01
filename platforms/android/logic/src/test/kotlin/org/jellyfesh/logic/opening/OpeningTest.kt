package org.jellyfesh.logic.opening

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.float
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.jellyfesh.logic.core.Animations
import org.jellyfesh.logic.core.AppearancePref
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.player.CubicBezier
import org.jellyfesh.logic.settings.AppIcon

/** The opening animation (ADR-0047), by the design's own numbers (design/tokens.json, `opening`). */
class OpeningTest {
    private val repo: File by lazy {
        generateSequence(File("").absoluteFile) { it.parentFile }.first { it.resolve("design/tokens.json").isFile }
    }
    private val tokens: JsonObject by lazy { Json.parseToJsonElement(repo.resolve("design/tokens.json").readText()).jsonObject }

    private fun value(group: String, key: String): JsonElement = tokens.getValue(group).jsonObject.getValue(key).jsonObject.getValue("\$value")

    private fun number(key: String, group: String = "opening"): Float =
        value(group, key).let { if (it is JsonObject) it.getValue("value") else it }.jsonPrimitive.float

    private fun part(name: String) = OpeningPart(if (name == "tile") 0 else number("$name-delay").toInt(), number(name).toInt())

    private fun curve(key: String) = value("motion", key).jsonArray.map { it.jsonPrimitive.float }.let { CubicBezier(it[0], it[1], it[2], it[3]) }

    private val plan: OpeningPlan by lazy {
        OpeningPlan(
            OpeningCurves(curve("ease-fluid"), curve("ease-spring"), curve("ease-exit")),
            totalMs = number("total").toInt(), tile = part("tile"), tileScale = number("tile-scale"), core = part("core"), inner = part("inner"),
            outer = part("outer"), tentacle = part("tentacle"), tentacleStepMs = number("tentacle-step").toInt(), tentacles = 5, name = part("name"),
            nameRise = number("name-rise"), swim = part("swim"), swimRise = number("swim-rise"), swimWidth = number("swim-width"),
            swimTrailMs = number("swim-trail").toInt(), swimTrailStepMs = number("swim-trail-step").toInt(), leave = part("leave"),
            leaveScale = number("leave-scale"), skipMs = number("skip").toInt(), stillMs = number("still").toInt(), fadeMs = number("dur-1", "motion").toInt(),
        )
    }

    private fun moving(ms: Int, fromTile: Boolean = false) = plan.frame(ms.toFloat(), still = false, fromTile = fromTile)

    @Test
    fun itDrawsTheIconPartByPart() {
        val start = moving(0)
        assertEquals(listOf(1f, 0f, 0.9f, 0f, 0f, 0f, 0f, 0f), listOf(start.cover, start.tile, start.tileScale, start.glow, start.core, start.inner, start.outer, start.name))
        assertTrue(start.tentacles.all { it == OpeningFrame.Tentacle(0f, 0f) })
        // At 500 ms the tile is there with the half disc, the arcs are being drawn and the middle tentacle has begun, alone.
        val middle = moving(500)
        assertEquals(listOf(1f, 1f, 1f), listOf(middle.tile, middle.tileScale, middle.core))
        assertTrue(middle.inner in 0.5f..0.999f && middle.outer in 0.3f..middle.inner, "${middle.inner} ${middle.outer}")
        assertEquals(listOf(false, false, true, false, false), middle.tentacles.map { it.drawn > 0f })
        // Before the stroke is over all of it is drawn, and the name stands in its place.
        val drawn = moving(1_100)
        assertEquals(List(6) { 1f }, listOf(drawn.inner, drawn.outer, drawn.name) + drawn.tentacles.map { it.drawn }.distinct() + listOf(drawn.cover, drawn.scale))
        assertEquals(0f, drawn.nameDrop)
    }

    @Test
    fun theHalfDiscSpringsALittlePastItsSize() {
        assertTrue((130..440 step 10).any { moving(it).core > 1.01f })
        assertEquals(1f, moving(440).core)
    }

    @Test
    fun theJellyfishTakesOneStrokeAndItsTentaclesFollow() {
        val swim = part("swim")
        fun at(share: Float, laterMs: Int = 0) = plan.frame(swim.delayMs + laterMs + swim.lengthMs * share, still = false, fromTile = false)
        assertEquals(0f to 1f, at(0f).let { it.bellRise to it.bellWidth })
        assertEquals(0.95f, at(0.35f).bellWidth, 1e-4f)
        assertEquals(0.033f, at(0.55f).bellRise, 1e-5f)
        assertEquals(1f, at(0.55f).bellWidth, 1e-4f)
        assertEquals(0f to 1f, at(1f).let { it.bellRise to it.bellWidth })
        // The middle tentacle is up 40 ms after the bell, and each pair further out 30 ms after that.
        val up = listOf(100, 70, 40, 70, 100).mapIndexed { i, later -> at(0.55f, later).tentacles[i].rise }
        up.forEach { assertEquals(0.033f, it, 1e-5f) }
        assertTrue(at(0.55f).tentacles.map { it.rise }.let { it[2] > it[1] && it[1] > it[0] && it[1] == it[3] && it[0] == it[4] })
    }

    @Test
    fun itLeavesAtItsTime() {
        assertEquals(1f, moving(1_240).cover)
        assertTrue(moving(1_400).cover in 0.05f..0.95f)
        assertEquals(0f to 1.06f, moving(1_500).let { it.cover to it.scale })
        assertEquals(1_500, plan.endMs(still = false))
    }

    @Test
    fun fromAndroidsSplashScreenTheTileIsThereAlready() {
        val start = moving(0, fromTile = true)
        assertEquals(listOf(1f, 1f, 0f, 0f), listOf(start.tile, start.tileScale, start.glow, start.core))
        // The rest is as ever.
        assertEquals(moving(700).copy(tile = 1f, tileScale = 1f), moving(700, fromTile = true))
    }

    @Test
    fun underReduceMotionTheFinishedIconFadesInAndOutAndNothingMoves() {
        fun still(ms: Int, fromTile: Boolean = false) = plan.frame(ms.toFloat(), still = true, fromTile = fromTile)
        val moments = (0..plan.endMs(still = true) step 20).map { still(it) }
        assertEquals(1, moments.map { listOf(it.scale, it.tileScale, it.glowScale, it.core, it.inner, it.outer, it.bellWidth, it.bellRise, it.nameDrop, it.tentacles) }.distinct().size)
        assertEquals(listOf(0f, 0f, 0f), still(0).let { listOf(it.tile, it.glyph, it.name) })
        assertEquals(listOf(1f, 0f, 0f), still(0, fromTile = true).let { listOf(it.tile, it.glyph, it.name) })
        assertEquals(listOf(1f, 1f, 1f, 1f), still(160).let { listOf(it.tile, it.glyph, it.name, it.cover) })
        assertEquals(1f, still(800).cover)
        assertEquals(0f, still(960).cover)
        assertEquals(960, plan.endMs(still = true))
    }

    @Test
    fun aLateFrameHoldsItUpALittleAndNoMore() {
        fun ms(n: Int) = n * 1_000_000L
        val clock = OpeningClock(endMs = 1_500, skipMs = 140)
        clock.frame(ms(5_000), skipped = false)
        assertEquals(0f, clock.ms)
        clock.frame(ms(5_016), skipped = false)
        assertEquals(16f, clock.ms)
        // The pages were made for 200 ms: it goes on from where it was, one long frame further.
        clock.frame(ms(5_216), skipped = false)
        assertEquals(50f, clock.ms)
        // Of another 500 ms only what is left of 300 is made up for.
        clock.frame(ms(5_716), skipped = false)
        assertEquals(50f + 500f - (300f - 166f), clock.ms)
        assertFalse(clock.over)
        // So it is over 1.8 s after it began at the latest, however busy the app is.
        clock.frame(ms(6_800), skipped = false)
        assertTrue(clock.over)
    }

    @Test
    fun aTouchEndsItInAShortFade() {
        val clock = OpeningClock(endMs = 1_500, skipMs = 140)
        clock.frame(0, skipped = false)
        clock.frame(16_000_000, skipped = false)
        assertNull(clock.skippedMs)
        clock.frame(32_000_000, skipped = true)
        assertEquals(0f, clock.skippedMs)
        assertEquals(1f, plan.skipped(0f))
        repeat(9) { clock.frame(48_000_000L + it * 16_000_000L, skipped = true) }
        assertTrue(clock.over)
        assertEquals(0f, plan.skipped(clock.skippedMs!!))
    }

    @Test
    fun itPlaysAtAColdStartByWhatTheLastStartKept() {
        val opening = Opening()
        opening.start(OpeningCopy(plays = false), systemNone = false, splash = false)
        assertNull(opening.run.value)
        opening.start(OpeningCopy(icon = "royal"), systemNone = false, splash = false)
        assertEquals(OpeningRun(1, "royal", still = false), opening.run.value)
        opening.skip()
        assertTrue(assertNotNull(opening.run.value).skipped)
        opening.ended(1)
        assertNull(opening.run.value)
        // Nothing to end or to skip.
        opening.skip()
        opening.uncovered(tile = true)
        assertNull(opening.run.value)
        // Android's Remove Animations is none at all, as Off is (ADR-0056); Reduce Motion and Transparency keeps the fade.
        opening.start(OpeningCopy(), systemNone = true, splash = false)
        assertNull(opening.run.value)
        opening.start(OpeningCopy(animations = Animations.Off), systemNone = false, splash = false)
        assertNull(opening.run.value)
        opening.start(OpeningCopy(reduceEffects = true, animations = Animations.Calm), systemNone = false, splash = false)
        assertTrue(assertNotNull(opening.run.value).still)
    }

    @Test
    fun itWaitsUnderAndroidsSplashScreenAndStartsFromItsTile() {
        val opening = Opening()
        opening.start(OpeningCopy(), systemNone = false, splash = true)
        val under = assertNotNull(opening.run.value)
        assertTrue(under.waits && under.fromTile)
        opening.uncovered(tile = true)
        val seen = assertNotNull(opening.run.value)
        assertEquals(under.copy(id = seen.id, waits = false), seen)
        // Another run: one that began under the splash screen starts again, and its end is not this one's.
        assertTrue(seen.id != under.id)
        opening.ended(under.id)
        assertEquals(seen, opening.run.value)
        // A splash screen without the icon (Jellyfesh was opened by another app): the tile fades in, as in every app.
        opening.start(OpeningCopy(), systemNone = false, splash = true)
        opening.uncovered(tile = false)
        assertFalse(assertNotNull(opening.run.value).fromTile)
        // Turned on in Settings: nothing lies over it.
        opening.play("ice", still = false)
        opening.uncovered(tile = true)
        assertFalse(assertNotNull(opening.run.value).fromTile)
    }

    @Test
    fun theCopyKeepsWhatTheNextStartNeeds() {
        val kept = OpeningCopy(Settings(openingAnimation = false, appIcon = "sea-glass", reduceEffects = true, appearance = AppearancePref.Dark, animations = Animations.Calm))
        assertEquals(OpeningCopy(plays = false, icon = "sea-glass", reduceEffects = true, appearance = AppearancePref.Dark, animations = Animations.Calm), kept)
        assertEquals(kept, OpeningCopy.of(kept.entries()::get))
        assertEquals(OpeningCopy(), OpeningCopy.of { null })
        assertEquals(OpeningCopy(), OpeningCopy.of { "?" }.copy(icon = "automatic"))
        // Automatic is Ice in the light appearance and Steel in the dark one; so is an icon this version does not know.
        assertEquals(listOf(AppIcon.Ice, AppIcon.Steel), listOf(false, true).map { OpeningCopy.palette("automatic", it) })
        assertEquals(AppIcon.Steel, OpeningCopy.palette("?", dark = true))
        assertEquals(AppIcon.Royal, OpeningCopy.palette("royal", dark = true))
    }

    @Test
    fun aPaletteIsFiveCssColours() {
        assertEquals(
            OpeningPalette(0xFFE7F9FD.toInt(), 0xFFA4DCEA.toInt(), 0xFF0058A3.toInt(), 0xFF032E84.toInt(), 0x99FFFFFF.toInt()),
            OpeningPalette.of("#e7f9fd #a4dcea #0058a3 #032e84 #ffffff99"),
        )
        // Every icon has one.
        AppIcon.entries.forEach { OpeningPalette.of(value("opening", "icon-${it.id}").jsonPrimitive.content) }
    }

    /** scripts/gen_opening.py wrote these from the tokens: the splash screen's tile is the one the cover starts with. */
    @Test
    fun androidsSplashScreenHasTheOpeningsTile() {
        val res = repo.resolve("platforms/android/app/src/main/res")
        fun hex(argb: Int) = "#%08X".format(argb)
        for (icon in AppIcon.entries) {
            val name = "splash_${icon.id.replace('-', '_')}.xml"
            val palette = OpeningPalette.of(value("opening", "icon-${icon.id}").jsonPrimitive.content)
            for ((folder, side) in listOf("drawable" to number("icon-compact"), "drawable-w761dp" to number("icon"))) {
                val file = res.resolve("$folder/$name").readText()
                assertEquals(listOf(palette.tileTop, palette.tileBottom, palette.light).map(::hex), Regex("android:color=\"(#[0-9A-F]{8})\"").findAll(file).map { it.groupValues[1] }.take(3).toList(), "$folder/$name")
                // The system draws the drawable 288 dp wide, whatever its own size is.
                val view = Regex("android:viewportWidth=\"([0-9.]+)\"").find(file)!!.groupValues[1].toFloat()
                assertEquals(side, 288f * number("canvas") / view, 0.01f)
                val left = Regex("android:translateX=\"([0-9.]+)\"").find(file)!!.groupValues[1].toFloat()
                assertEquals((view - number("canvas")) / 2, left, 0.01f)
                assertTrue("M${"%.2f".format(java.util.Locale.ROOT, number("corner") * number("canvas"))},0h" in file)
            }
            // A theme for each: in the system's appearance, and for Theme › Light and Dark.
            val themes = res.resolve("values-v31/splash.xml").readText()
            for (theme in listOf("Splash", "Splash.Light", "Splash.Dark")) assertTrue("<style name=\"$theme.${icon.aliasName}\"" in themes, "$theme.${icon.aliasName}")
        }
    }
}
