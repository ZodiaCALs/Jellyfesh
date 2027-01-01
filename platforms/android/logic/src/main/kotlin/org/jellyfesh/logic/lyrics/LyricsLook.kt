package org.jellyfesh.logic.lyrics

import kotlin.math.roundToInt

/**
 * The lyrics' own look (ADR-0059), as Settings › Appearance › Lyrics shows and changes it. What is drawn, what is
 * free and what a value may be are the core's.
 */
object LyricsLook {
    /** Lyrics Size in per cent, 100 as designed. */
    val SIZES = 60..200
    const val SIZE_STEP = 5
    const val NORMAL_SIZE = 100

    /** `Settings.lyrics_scale` in per cent, on the slider's steps. */
    fun percent(scale: Float): Int = onStep(if (scale.isFinite()) scale * 100 else NORMAL_SIZE.toFloat())

    /** What the slider's [percent] is as `Settings.lyrics_scale`. */
    fun scale(percent: Float): Float = onStep(percent) / 100f

    private fun onStep(percent: Float): Int = ((percent / SIZE_STEP).roundToInt() * SIZE_STEP).coerceIn(SIZES)
}
