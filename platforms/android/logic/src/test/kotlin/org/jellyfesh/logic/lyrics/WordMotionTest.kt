package org.jellyfesh.logic.lyrics

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.motion.Curve
import org.jellyfesh.logic.motion.Movement
import org.jellyfesh.logic.time.LyricCursor
import org.jellyfesh.logic.time.LyricLineKind

class WordMotionTest {
    /** One line: a word of 200 ms, one right after it of 1 s that is held, and one after a pause. */
    private val timeline = TimelineArrays(
        lineStarts = longArrayOf(1_000), lineEnds = longArrayOf(4_000),
        segmentStarts = longArrayOf(1_000), segmentLines = longArrayOf(0),
        wordOffsets = longArrayOf(0, 3),
        wordStarts = longArrayOf(1_000, 1_200, 3_000), wordEnds = longArrayOf(1_200, 2_200, 3_400),
        lineKinds = listOf(LyricLineKind.Words), placeStarts = longArrayOf(1_000), placeLines = longArrayOf(0), placeCurrent = listOf(true),
        wordHeld = listOf(false, true, false),
    )
    private val all = WordEffects(WordLight.Fill, rises = true, grows = true)
    private val motion = WordMotion(timeline, 0, all)

    @Test
    fun whatTheWordsDoFollowsTheSettingsAndTheMovement() {
        val on = Settings()
        assertEquals(all, WordEffects.of(on, Movement.Lively))
        assertEquals(WordEffects(WordLight.Fill), WordEffects.of(on, Movement.Calm))
        assertEquals(WordEffects(WordLight.Line), WordEffects.of(on, Movement.Fades))
        assertEquals(WordEffects(WordLight.Step), WordEffects.of(on, Movement.None))
        for (movement in Movement.entries) assertEquals(WordEffects(WordLight.Line), WordEffects.of(on.copy(wordByWord = false), movement))
        assertEquals(WordEffects(WordLight.Fill, rises = false, grows = true), WordEffects.of(on.copy(wordRise = false), Movement.Lively))
        assertEquals(WordEffects(WordLight.Fill, rises = true, grows = false), WordEffects.of(on.copy(wordGrow = false), Movement.Lively))
    }

    @Test
    fun aWordRisesFromItsStartOverItsLengthAndAtLeast300Ms() {
        assertEquals(0f, motion.risen(0, 999f))
        assertEquals(0f, motion.risen(0, 1_000f))
        // The short word takes 300 ms, and is still on its way when it is sung.
        assertEquals(Curve.Fluid.ease(200f / 300f), motion.risen(0, 1_200f), 1e-5f)
        assertEquals(1f, motion.risen(0, 1_300f))
        // The long one takes its own length.
        assertEquals(Curve.Fluid.ease(0.5f), motion.risen(1, 1_700f), 1e-5f)
        assertEquals(1f, motion.risen(1, 2_200f))
        assertEquals(1f, motion.risen(0, 99_000f), "it stays up while the line is the current one")
        assertEquals(0f, WordMotion(timeline, 0, all.copy(rises = false)).risen(0, 1_250f))
        assertEquals(0f, motion.risen(7, 1_250f), "no such word")
    }

    @Test
    fun theWordsThatAreThereAreCountedTogether() {
        assertEquals(0, motion.settled(1_250f))
        assertEquals(1, motion.settled(1_300f))
        assertEquals(2, motion.settled(2_200f))
        assertEquals(3, motion.settled(3_400f))
    }

    @Test
    fun aLongNoteSwellsLetterByLetterAndIsBackAtItsEnd() {
        assertTrue(motion.swells(1) && !motion.swells(0) && !motion.swells(2))
        assertFalse(WordMotion(timeline, 0, all.copy(grows = false)).swells(1))
        // Five letters over a second: each has a third of it, the next one a sixth later.
        fun at(letter: Int, ms: Float) = motion.swell(1, letter, 5, 1_200f + ms)
        assertEquals(1f, at(0, 0f))
        assertEquals(1f + WordMotion.SWELL, at(0, 1_000f / 6f), 1e-4f)
        assertEquals(1f, at(0, 1_000f / 3f), 1e-4f)
        assertEquals(1f + WordMotion.SWELL, at(4, 5_000f / 6f), 1e-4f)
        assertEquals(1f, at(4, 1_000f), 1e-4f)
        // One after another: the wave never stands at two that are not neighbours.
        for (ms in 0..1_000 step 20) {
            val sizes = (0 until 5).map { at(it, ms.toFloat()) }
            assertTrue(sizes.all { it in 1f..1f + WordMotion.SWELL + 1e-5f })
            assertTrue(sizes.withIndex().filter { it.value > 1f }.map { it.index }.let { it.isEmpty() || it.last() - it.first() < 2 }, "$ms: $sizes")
        }
        // A single character has the whole note.
        assertEquals(1f + WordMotion.SWELL, motion.swell(1, 0, 1, 1_700f), 1e-4f)
        assertEquals(1f, motion.swell(1, 0, 1, 2_200f), 1e-4f)
    }

    @Test
    fun framesAreWantedWhileAWordIsOnItsWayUp() {
        fun rising(word: Int?, tMs: Long) = WordMotion.rising(timeline, LyricCursor(0, word, 1f), tMs)
        assertTrue(rising(0, 1_100))
        assertTrue(rising(1, 1_250), "the one before still rises")
        assertTrue(rising(1, 2_100))
        assertFalse(rising(1, 2_300), "a pause between two words")
        assertTrue(rising(2, 3_100))
        assertFalse(rising(2, 3_500))
        assertFalse(WordMotion.rising(timeline, LyricCursor.None, 500))
        assertFalse(rising(null, 900))
    }

    @Test
    fun aLineWithoutWordsNeverMoves() {
        val lines = TimelineArrays(
            longArrayOf(1_000), longArrayOf(4_000), longArrayOf(1_000), longArrayOf(0), longArrayOf(0, 0), longArrayOf(), longArrayOf(),
            listOf(LyricLineKind.Words), longArrayOf(1_000), longArrayOf(0), listOf(true),
        )
        val still = WordMotion(lines, 0, all)
        assertEquals(0, still.words)
        assertFalse(still.moves)
        assertEquals(0, still.settled(9_000f))
        assertTrue(motion.moves)
        assertTrue(WordMotion(timeline, 0, all.copy(rises = false)).moves, "it has a long note")
        assertFalse(WordMotion(timeline, 0, WordEffects(WordLight.Fill)).moves)
    }
}
