package org.jellyfesh.logic.motion

import java.io.File
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.double
import kotlinx.serialization.json.float
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.jellyfesh.logic.core.Animations
import org.jellyfesh.logic.core.LookSnapshot
import org.jellyfesh.logic.nav.LibrarySection
import org.jellyfesh.logic.nav.NavState
import org.jellyfesh.logic.nav.Navigator
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.Sidebar
import org.jellyfesh.logic.nav.SidebarPlace
import org.jellyfesh.logic.nav.Tab
import org.jellyfesh.logic.player.CubicBezier
import org.jellyfesh.logic.player.NowPlayingPanel
import org.jellyfesh.logic.theme.LookStyle

/** How much the app moves (ADR-0056): the shared contract, the tokens, and what each level makes of the table in docs/ui.md. */
class MovementTest {
    private fun repository(path: String): File = generateSequence(File("").absoluteFile) { it.parentFile }.map { it.resolve(path) }.first { it.isFile }

    private val contract: JsonObject by lazy { Json.parseToJsonElement(repository("tests/contract/movement.json").readText()).jsonObject }
    private val tokens: JsonObject by lazy { Json.parseToJsonElement(repository("design/tokens.json").readText()).jsonObject }

    private fun token(group: String, key: String): Float {
        val value = tokens.getValue(group).jsonObject.getValue(key).jsonObject.getValue("\$value")
        return if (value is JsonObject) value.getValue("value").jsonPrimitive.float else value.jsonPrimitive.float
    }

    @Test
    fun whatALevelComesToIsTheContract() {
        val cases = contract.getValue("allowed").jsonArray.map { it.jsonObject }
        assertEquals(24, cases.size)
        for (case in cases) {
            fun flag(name: String) = case.getValue(name).jsonPrimitive.boolean
            val level = Animations.entries.single { it.name.lowercase() == case.getValue("animations").jsonPrimitive.content }
            val movement = Movement.entries.single { it.name.lowercase() == case.getValue("movement").jsonPrimitive.content }
            assertEquals(movement, Movement.of(level, flag("system_less"), flag("system_none"), flag("reduce_effects")), case.toString())
        }
    }

    /** Under the choice stands what it does, or why it does not do it; Off is what it says either way. */
    @Test
    fun theNoteSaysWhyTheAppMovesLess() {
        assertEquals(MovementNote.Levels, Movement.note(Animations.Lively, systemNone = false, reduce = false))
        assertEquals(MovementNote.Reduced, Movement.note(Animations.Calm, systemNone = false, reduce = true))
        assertEquals(MovementNote.SystemNone, Movement.note(Animations.Lively, systemNone = true, reduce = true))
        assertEquals(MovementNote.Levels, Movement.note(Animations.Off, systemNone = true, reduce = true))
    }

    @Test
    fun theSpringsAreTheContracts() {
        for (spring in contract.getValue("springs").jsonArray.map { it.jsonObject }) {
            val own = if (spring.getValue("name").jsonPrimitive.content == "standard") Moves.STANDARD else Moves.SNAPPY
            fun number(name: String) = spring.getValue(name).jsonPrimitive.double
            assertEquals(number("response_ms"), own.responseMs.toDouble())
            assertEquals(number("bounce"), own.bounce.toDouble(), 1e-6)
            assertEquals(number("damping_ratio"), own.dampingRatio.toDouble(), 1e-4)
            assertEquals(number("stiffness"), own.stiffness.toDouble(), 0.01)
            assertEquals(spring.getValue("settles_ms").jsonPrimitive.int, own.settlesMs)
            for (sample in spring.getValue("at").jsonArray.map { it.jsonArray }) {
                val ms = sample[0].jsonPrimitive.float
                assertTrue(abs(sample[1].jsonPrimitive.float - own.at(ms)) < 0.002f, "$ms ms: ${own.at(ms)}")
            }
        }
    }

    @Test
    fun theCurvesAreTheTokens() {
        for ((name, curve) in listOf("ease-fluid" to Curve.Fluid, "ease-exit" to Curve.Exit)) {
            val (x1, y1, x2, y2) = tokens.getValue("motion").jsonObject.getValue(name).jsonObject.getValue("\$value").jsonArray.map { it.jsonPrimitive.float }
            val token = CubicBezier(x1, y1, x2, y2)
            for (t in listOf(0f, 0.1f, 0.35f, 0.7f, 1f)) assertEquals(token.ease(t), curve.ease(t), 1e-4f, "$name at $t")
        }
    }

    @Test
    fun aPaceStartsLaterAndEndsAtItsEnd() {
        val slow = Pace.Over(100, Curve.Fluid, delayMs = 40)
        assertEquals(0f, slow.at(39f))
        assertTrue(slow.at(60f) > 0.4f)
        assertEquals(1f, slow.at(140f))
        assertEquals(0f, Moves.STANDARD.later(40).at(40f))
        assertEquals(Moves.STANDARD.at(100f), Moves.STANDARD.later(40).at(140f))
        assertEquals(1f, Pace.Now.at(0f))
    }

    @Test
    fun theNumbersAreTheTokens() {
        val movement = mapOf(
            "response" to Moves.RESPONSE, "bounce" to Moves.BOUNCE, "snappy-response" to Moves.SNAPPY_RESPONSE, "snappy-bounce" to Moves.SNAPPY_BOUNCE,
            "fade" to Moves.FADE, "fade-out" to Moves.FADE_OUT, "page-rise" to Moves.PAGE_RISE, "section-shift" to Moves.SECTION_SHIFT,
            "section-shift-calm" to Moves.SECTION_SHIFT_CALM, "cascade-step" to Moves.CascadePlan.STEP, "cascade-rows" to Moves.CascadePlan.ROWS,
            "cascade-rise" to Moves.CascadePlan.RISE, "cascade-scale" to Moves.CascadePlan.COVER_SCALE, "press-scale" to Moves.PRESS_SCALE,
            "press-scale-calm" to Moves.PRESS_SCALE_CALM, "hover-lift" to Moves.HOVER_LIFT, "hover-scale" to Moves.HOVER_SCALE,
            "hover-lift-calm" to Moves.HOVER_LIFT_CALM, "pop-scale" to Moves.POP_SCALE, "sheet-scale" to Moves.SHEET_SCALE, "sheet-rise" to Moves.SHEET_RISE,
            "stage-step" to Moves.STAGE_STEP, "stage-rise" to Moves.STAGE_RISE, "song-shift" to Moves.SONG_SHIFT, "song-scale" to Moves.SONG_SCALE,
            "notice-shift" to Moves.NOTICE_SHIFT, "drag-scale" to Moves.DRAG_SCALE,
        )
        // Every token of the group has its number here, and the other way round.
        assertEquals(movement.keys, tokens.getValue("movement").jsonObject.keys.filter { !it.startsWith("$") }.toSet())
        for ((key, value) in movement) assertEquals(token("movement", key), value.toFloat(), 1e-6f, key)
        val switching = mapOf(
            "page-in" to Moves.PAGE_IN, "page-back" to Moves.PAGE_BACK, "now-playing-open" to Moves.OPEN, "now-playing-close" to Moves.CLOSE,
            "popup" to Moves.POPUP, "pane" to Moves.PANE,
        )
        for ((key, value) in switching) assertEquals(token("switching", key), value.toFloat(), key)
        // What the player's own tokens say of them in words.
        fun says(key: String) = tokens.getValue("player").jsonObject.getValue(key).jsonObject.getValue("\$value").jsonPrimitive.content
        assertEquals("Deeper ${Moves.OPEN} ms", says("open-now-playing"))
        assertEquals("Back ${Moves.CLOSE} ms", says("close-now-playing"))
        listOf(Moves.DUR_0, Moves.DUR_1, Moves.DUR_2, Moves.DUR_3, Moves.DUR_4).forEachIndexed { i, ms -> assertEquals(token("motion", "dur-$i"), ms.toFloat()) }
        assertEquals(token("lyrics", "stagger"), Moves.LINE_STEP.toFloat())
        assertEquals(token("lyrics", "change-gradual"), Moves.LINE_GRADUAL.toFloat())
    }

    private val lively = Moves(Movement.Lively)
    private val calm = Moves(Movement.Calm)
    private val fades = Moves(Movement.Fades)
    private val none = Moves(Movement.None)

    private fun turns(moves: Moves): Map<String, Turn> = buildMap {
        for (way in Way.entries) put("place $way", moves.place(way))
        for (side in Side.entries) {
            put("section $side", moves.section(side))
            put("song $side", moves.song(side))
            put("names $side", moves.names(side))
            put("bar $side", moves.barSong(side))
        }
        put("opened", moves.opened)
        put("back", moves.back(cover = false))
        put("back with its cover", moves.back(cover = true))
        put("a cover's button", moves.hoverButton)
        put("popup", moves.popup)
        put("dialog", moves.dialog)
        put("notice", moves.notice)
        put("now playing", moves.nowPlaying)
        put("player", moves.player(80f))
    }

    private fun paces(moves: Moves): List<Pace> = with(moves) {
        listOf(mark, rows, rowIn, rowOut, press, pressBack, slide, swell, hover, sheet, sheetOut, dim, undim, rest, lines, value, loaded, colours, tint, fillIn, fillOut) +
            listOf(morph, morphOut, fade).flatMap { listOf(it.travel, it.fade) } + turns(moves).values.flatMap { listOf(it.enter, it.leave) }.flatMap { listOf(it.travel, it.fade) }
    }

    /** Off: every change shows at once. */
    @Test
    fun nothingMovesWhenOff() {
        assertTrue(paces(none).all { it == Pace.Now }, paces(none).toString())
        assertEquals(1f, none.pressScale)
        assertEquals(1f, none.dragScale)
        assertNull(none.flight)
        assertNull(none.cascade)
        assertNull(none.pop)
        assertNull(none.part(0))
    }

    /** Less movement: fades of at most dur-1, and nothing travels or changes its size. */
    @Test
    fun lessMovementIsShortFadesAlone() {
        for ((name, turn) in turns(fades)) for (passage in listOf(turn.enter, turn.leave)) {
            assertEquals(Pace.Now, passage.travel, name)
            val fade = passage.fade
            assertTrue(fade is Pace.Over && fade.ms in 1..Moves.DUR_1 && fade.delayMs == 0, "$name: $fade")
        }
        assertTrue(paces(fades).all { it == Pace.Now || it is Pace.Over && it.ms <= Moves.DUR_1 })
        assertEquals(listOf(1f, 1f, 1f, 0f), listOf(fades.pressScale, fades.dragScale, fades.hoverScale, fades.hoverLift))
        assertNull(fades.cascade)
        assertNull(fades.flight)
    }

    /** ADR-0056 §4: most of the way is done in 200 ms, all of it in about half a second, in either level. */
    @Test
    fun everythingIsQuick() {
        for (moves in listOf(lively, calm)) for ((name, turn) in turns(moves)) for (passage in listOf(turn.enter, turn.leave)) for (pace in listOf(passage.travel, passage.fade)) {
            when (pace) {
                Pace.Now -> Unit
                is Pace.Over -> assertTrue(pace.ms + pace.delayMs <= Moves.DUR_3, "$name: $pace")
                is Pace.Spring -> {
                    assertTrue(pace.at(200f + pace.delayMs) > 0.9f, "$name: $pace")
                    assertTrue(pace.settlesMs <= 560, "$name: $pace")
                }
            }
        }
        // A list is there within what a page takes to come, and a little more.
        assertTrue(Moves.CascadePlan.ENDS_MS < 800, "${Moves.CascadePlan.ENDS_MS}")
    }

    /** Calm is what v0.1.2 did, and the same soft way for what had no movement. */
    @Test
    fun calmIsTheSwitchingLengths() {
        assertEquals(Passage(Pace.Over(180), Pace.Over(180), dy = 8f), calm.place(Way.Above).enter)
        assertEquals(calm.place(Way.Below), calm.opened)
        assertEquals(Pace.Over(120), calm.back(cover = true).enter.fade)
        assertEquals(8f, calm.section(Side.End).enter.dx)
        assertEquals(-8f, calm.section(Side.Start).enter.dx)
        assertEquals(Pace.Over(240), calm.nowPlaying.enter.travel)
        assertEquals(Pace.Over(200, Curve.Exit), calm.nowPlaying.leave.travel)
        assertEquals(Pace.Over(380), calm.song(Side.End).enter.fade)
        assertNull(calm.flight)
        assertNull(calm.cascade)
        assertEquals(0, calm.lineStep)
    }

    @Test
    fun livelyComesFromWhereThingsAre() {
        assertEquals(24f, lively.place(Way.Below).enter.dy)
        assertEquals(-24f, lively.place(Way.Above).enter.dy)
        // The section comes from the side of its tab, and the one left goes half as far the other way.
        assertEquals(32f to -16f, lively.section(Side.End).let { it.enter.dx to it.leave.dx })
        assertEquals(-32f to 16f, lively.section(Side.Start).let { it.enter.dx to it.leave.dx })
        assertEquals(72f to -72f, lively.song(Side.End).let { it.enter.dx to it.leave.dx })
        assertEquals(-12f, lively.names(Side.Start).enter.dx)
        assertEquals(30, lively.names(Side.Start).enter.travel.delayMs)
        assertEquals(-24f, lively.back(cover = false).enter.dy)
        // With its cover back on its way, the page underneath only fades in.
        assertEquals(0f, lively.back(cover = true).enter.dy)
        assertEquals(listOf(40, 80, 120), (0..2).map { lively.part(it)!!.travel.delayMs })
    }

    @Test
    fun aListComesInOneAfterAnother() {
        val plan = assertNotNull(lively.cascade)
        assertEquals(listOf(0, 24, 312, 312, 312), listOf(0, 1, 13, 14, 400).map(plan::delayMs))
        assertEquals(0f, plan.travelled(3, 72f))
        assertEquals(0f, plan.shown(3, 72f))
        assertEquals(1f, plan.shown(3, 72f + Moves.FADE))
        assertTrue(plan.travelled(3, 272f) > 0.9f)
        assertEquals(1f, plan.travelled(13, plan.ENDS_MS.toFloat()), 0.002f)
    }

    private val look = LookStyle(LookSnapshot.Default)

    @Test
    fun aPageComesFromWhereItsPlaceIs() {
        val home = NavState()
        val search = Navigator.select(home, Tab.Search)
        assertEquals(PageTurn.Place(Way.Below), PageTurns.of(home, search, look, phone = true))
        assertEquals(PageTurn.Place(Way.Above), PageTurns.of(search, home, look, phone = true))
        // A phone's library switches its sections sideways; a wide window has them as places.
        val albums = Navigator.openLibrary(home, LibrarySection.Albums)
        val songs = Navigator.openLibrary(home, LibrarySection.Songs)
        assertEquals(PageTurn.Section(Side.End), PageTurns.of(albums, songs, look, phone = true))
        assertEquals(PageTurn.Section(Side.Start), PageTurns.of(songs, albums, look, phone = true))
        assertEquals(PageTurn.Place(Way.Below), PageTurns.of(albums, songs, look, phone = false))
        assertEquals(PageTurn.Place(Way.Above), PageTurns.of(songs, albums, look, phone = false))
        val settings = Sidebar.select(home, SidebarPlace.Settings)
        assertEquals(PageTurn.Place(Way.Below), PageTurns.of(songs, settings, look, phone = false))
    }

    @Test
    fun aPageOverAnotherOpensAndGoesBack() {
        val albums = Navigator.openLibrary(NavState(), LibrarySection.Albums)
        val album = Navigator.push(albums, Screen.Album(1, "Slow Tide"))
        assertEquals(PageTurn.Open, PageTurns.of(albums, album, look, phone = true))
        assertEquals(PageTurn.Back, PageTurns.of(album, albums, look, phone = true))
        // From an album's page to another place of a wide window.
        assertEquals(PageTurn.Place(Way.Below), PageTurns.of(album, Navigator.openLibrary(album, LibrarySection.Songs), look, phone = false))
    }

    @Test
    fun aTabsSideIsWhereItStandsInItsRow() {
        val panes = NowPlayingPanel.entries
        assertEquals(Side.End, PageTurns.side(panes, panes[0], panes[2]))
        assertEquals(Side.Start, PageTurns.side(panes, panes[2], panes[1]))
        assertFalse(Movement.Fades.travels || Movement.None.travels)
    }
}
