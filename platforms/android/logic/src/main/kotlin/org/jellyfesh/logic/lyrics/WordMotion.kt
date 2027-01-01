package org.jellyfesh.logic.lyrics

import kotlin.math.PI
import kotlin.math.sin
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.motion.Curve
import org.jellyfesh.logic.motion.Movement
import org.jellyfesh.logic.time.LyricCursor

/** How the words of the line being sung light up (ADR-0059). */
enum class WordLight {
    /** The whole line at once, when it begins. */
    Line,

    /** Each word at once, when it begins. */
    Step,

    /** Each word from its start to its end, as it is sung. */
    Fill,
}

/**
 * A line's words at one moment, for who draws them: how much is sung, how far each is up at [tMs] by [motion], and how
 * much of that [height] the line has, which goes with its colours when it stops being the current one.
 */
class WordsNow(val sweep: Sweep, val motion: WordMotion? = null, val tMs: Float = 0f, val height: Float = 1f) {
    companion object {
        /** None of it is sung, and nothing is up. */
        val None = WordsNow(Sweep.NoneSung)
    }
}

/** What the words of the line being sung do: what the person chose, as far as the app moves. */
data class WordEffects(val light: WordLight, val rises: Boolean = false, val grows: Boolean = false) {
    companion object {
        /**
         * With Word by Word off the line lights as one, and so it does where less movement is asked for. Lively has all
         * of it, Calm only fills, and without any movement a word lights when it begins.
         */
        fun of(settings: Settings, movement: Movement): WordEffects = when {
            !settings.wordByWord || movement == Movement.Fades -> WordEffects(WordLight.Line)
            movement == Movement.None -> WordEffects(WordLight.Step)
            movement == Movement.Calm -> WordEffects(WordLight.Fill)
            else -> WordEffects(WordLight.Fill, settings.wordRise, settings.wordGrow)
        }
    }
}

/**
 * Where the words of one [line] of [timeline] are while it is sung (docs/ui.md, "The lyrics' menu, and words one by
 * one"): worked out from the time alone, so a seek finds each where it belongs. Nothing here is a length: a rise is a
 * share of [RISE] of the text's size, a letter's swell a factor of its own.
 */
class WordMotion(private val timeline: TimelineArrays, line: Int, private val effects: WordEffects) {
    private val from = timeline.wordOffsets.getOrElse(line) { 0L }.toInt()

    /** How many words the line has. */
    val words: Int = (timeline.wordOffsets.getOrElse(line + 1) { from.toLong() }.toInt() - from).coerceAtLeast(0)

    /** Whether any word of it ever moves. */
    val moves: Boolean = words > 0 && (effects.rises || effects.grows && (0 until words).any(::held))

    /** How far up word [word] is at [tMs]: 0 before it begins, 1 from when it is there, for as long as the line is the current one. */
    fun risen(word: Int, tMs: Float): Float {
        if (!effects.rises || word !in 0 until words) return 0f
        return Curve.Fluid.ease((tMs - start(word)) / riseMs(word))
    }

    /** Whether the line was going on already at [tMs]: who comes to it then finds words that are up. */
    fun begun(tMs: Float): Boolean = words > 0 && tMs - start(0) >= RISE_MS / 3

    /** How many of the first words have risen as far as they go at [tMs]. */
    fun settled(tMs: Float): Int {
        var word = 0
        while (word < words && tMs - start(word) >= riseMs(word)) word++
        return word
    }

    /** Whether word [word] swells letter by letter: a long note. */
    fun swells(word: Int): Boolean = effects.grows && word in 0 until words && held(word)

    /**
     * How large letter [letter] of word [word], which has [letters], is at [tMs]: each grows to [SWELL] more and back,
     * one after another from the first to the last, and no two parts of the word are ever far apart in size.
     */
    fun swell(word: Int, letter: Int, letters: Int, tMs: Float): Float {
        val start = start(word)
        val length = (timeline.wordEnds[from + word] - start).toFloat()
        if (length <= 0f || letters <= 0) return 1f
        val wave = ((tMs - start) / length * (letters + 1) - letter) / 2f
        if (wave <= 0f || wave >= 1f) return 1f
        val up = sin(PI * wave).toFloat()
        return 1f + SWELL * up * up
    }

    private fun held(word: Int): Boolean = timeline.wordHeld.getOrElse(from + word) { false }

    private fun start(word: Int): Long = timeline.wordStarts[from + word]

    private fun riseMs(word: Int): Float = riseMs(timeline, from + word)

    companion object {
        /** How far a word goes up, in text sizes. */
        const val RISE = 0.06f

        /** The least a rise takes: a short word is still on its way when the next begins. */
        const val RISE_MS = 300f

        /** How much larger a letter of a long note gets. */
        const val SWELL = 0.08f

        private fun riseMs(timeline: TimelineArrays, word: Int): Float = maxOf((timeline.wordEnds[word] - timeline.wordStarts[word]).toFloat(), RISE_MS)

        /** Whether a word is still on its way up at [tMs], where [cursor] is: also after it is sung, when it was a short one. */
        fun rising(timeline: TimelineArrays, cursor: LyricCursor, tMs: Long): Boolean {
            val first = timeline.wordOffsets.getOrNull(cursor.line ?: return false)?.toInt() ?: return false
            var word = first + (cursor.word ?: return false)
            while (word >= first && word < timeline.wordStarts.size) {
                val since = tMs - timeline.wordStarts[word]
                if (since < riseMs(timeline, word)) return true
                if (since >= RISE_MS) return false
                word--
            }
            return false
        }
    }
}
