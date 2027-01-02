package org.jellyfesh.logic.lyrics

import kotlin.math.roundToInt
import org.jellyfesh.logic.core.LyricsHighlight
import org.jellyfesh.logic.core.LyricsSnapshot
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.Timing
import org.jellyfesh.logic.player.PlayerModel
import org.jellyfesh.logic.state.CoreState

/**
 * The lyrics' own look (ADR-0059), as Settings › Appearance › Lyrics and the lyrics' menu show and change it. What is
 * drawn, what is free and what a value may be are the core's.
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

    /** The fonts every device has, before those of this one: the app's own (empty: `Settings.lyrics_font` is none), and the system's faces. */
    enum class Face(val value: String) { App(""), System("system"), Rounded("rounded"), Serif("serif"), Mono("mono") }

    /** What `Settings.lyrics_font` is for a font chosen from the list. */
    fun font(chosen: String): String? = chosen.trim().ifEmpty { null }

    /** The swatches of Colour after Artwork and Accent Colour: `0xRRGGBB`, and what each is called. */
    enum class Swatch(val rgb: Int) {
        White(0xFFFFFF), Red(0xFF5A5F), Orange(0xFF9F0A), Yellow(0xFFD60A), Green(0x30D158), Cyan(0x64D2FF), Blue(0x5E9EFF), Violet(0xBF5AF2);

        val highlight: LyricsHighlight get() = LyricsHighlight.Custom(rgb)
    }

    /** Whether [highlight] is a colour of the person's own, and none of the swatches. */
    fun isCustom(highlight: LyricsHighlight): Boolean = highlight is LyricsHighlight.Custom && Swatch.entries.none { it.rgb == highlight.rgb }

    /** Whether anything the menu holds is not as it was at first. */
    fun differs(settings: Settings): Boolean = reset(settings) != settings

    /** Everything the menu holds as it was at first; the rest of the settings stays. */
    fun reset(settings: Settings): Settings {
        val first = Settings()
        return settings.copy(
            lyricsScale = first.lyricsScale,
            lyricsFont = first.lyricsFont,
            lyricsWeight = first.lyricsWeight,
            lyricsColour = first.lyricsColour,
            wordByWord = first.wordByWord,
            wordRise = first.wordRise,
            wordGrow = first.wordGrow,
            wordEstimate = first.wordEstimate,
            lyricsAlign = first.lyricsAlign,
            showTranslation = first.showTranslation,
            showRomanization = first.showRomanization,
            lyricsGradual = first.lyricsGradual,
        )
    }

    /** Whether there are lyrics for the menu to be beside: the song's own, while it plays here. */
    fun offered(state: CoreState): Boolean = !PlayerModel.isRemote(state) && !state.lyricsPending && state.currentLyrics?.doc?.lines?.isNotEmpty() == true

    /** Whether the menu says that the song's lyrics have times for lines only: Word by Word is on and does nothing for them. */
    fun saysLinesOnly(settings: Settings, lyrics: LyricsSnapshot?): Boolean =
        settings.wordByWord && !settings.wordEstimate && lyrics?.doc?.timing == Timing.Line
}
