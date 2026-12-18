package org.jellyfesh.logic.nav

/**
 * Switching places, pages and Now Playing (ADR-0045, the `switching` tokens of design/tokens.json):
 * quicker than Misty's dur-2 and dur-3 they replace, on the same curves (Fluid in, Exit out), with
 * only opacity and offsets moving. Under reduced motion each is a fade of its own length, at most
 * dur-1, and nothing moves.
 */
object SwitchMotion {
    /** motion.dur-1: the longest a switch takes under reduced motion. */
    const val REDUCED_MAX_MS = 160

    /** switching.page-in: a place or page appearing, fading in and rising [PAGE_RISE_DP]. */
    const val PAGE_IN_MS = 180

    /** switching.page-back: the page underneath fading in when you go back, and the page left fading out. */
    const val PAGE_BACK_MS = 120

    /** switching.now-playing-open: Now Playing rising out of the player (Misty's Deeper), on Fluid. */
    const val NOW_PLAYING_OPEN_MS = 240

    /** switching.now-playing-close: Now Playing sinking back (Misty's Back), on Exit. */
    const val NOW_PLAYING_CLOSE_MS = 200

    /** switching.popup: sheets and dialogs growing from 96 % and fading in. */
    const val POPUP_MS = 180

    /** How far a page rises as it appears. */
    const val PAGE_RISE_DP = 8

    /** A switch under reduced motion: a fade of its own length, at most dur-1. */
    fun reduced(ms: Int): Int = minOf(ms, REDUCED_MAX_MS)

    /** How long a page takes to appear: [PAGE_BACK_MS] going back, else [PAGE_IN_MS]. */
    fun pageMs(back: Boolean, reduceMotion: Boolean): Int {
        val ms = if (back) PAGE_BACK_MS else PAGE_IN_MS
        return if (reduceMotion) reduced(ms) else ms
    }

    /** How long Now Playing takes to open or close. */
    fun nowPlayingMs(opening: Boolean, reduceMotion: Boolean): Int {
        val ms = if (opening) NOW_PLAYING_OPEN_MS else NOW_PLAYING_CLOSE_MS
        return if (reduceMotion) reduced(ms) else ms
    }
}
