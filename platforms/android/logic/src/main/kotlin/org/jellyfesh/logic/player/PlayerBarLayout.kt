package org.jellyfesh.logic.player

/** What the full player bar shows besides the quality badge, the mini player button and More. */
data class PlayerBarTools(
    /** The volume's line beside its mute button. */
    val volumeLine: Boolean,
    /** Lyrics and Queue (Now Playing has both). */
    val paneButtons: Boolean,
    /** The mute button, with its line when [volumeLine]. */
    val volume: Boolean,
)

/** The widths of the full bar's artwork-and-lines column ([start]) and its transport ([middle]), in dp. */
data class BarColumnWidths(val start: Float, val middle: Float)

/**
 * The full player bar's measures (docs/ui.md, "The player bar and the mini player"), as Jellyfesh
 * Web sets them: the tools as wide as they need, then the artwork and lines and the transport
 * sharing the rest title-first ([columns]). A narrower bar keeps the mute button and drops the
 * volume's line (under 1000 dp), then Lyrics and Queue (under 760), then the mute button (under
 * 640), so the title keeps room to be read.
 */
object PlayerBarLayout {
    const val START_MIN_DP = 112f

    /** The artwork and lines grow to this before the transport grows. */
    const val START_FIRST_DP = 280f
    const val MIDDLE_MIN_DP = 232f
    const val MIDDLE_MAX_DP = 340f

    /** The volume with its line, as wide as the web's. */
    const val VOLUME_DP = 132f
    const val VOLUME_LINE_MIN_DP = 1000f
    const val PANE_BUTTONS_MIN_DP = 760f
    const val VOLUME_MIN_DP = 640f

    /** What a bar [barWidthDp] wide shows. */
    fun tools(barWidthDp: Float): PlayerBarTools = PlayerBarTools(
        volumeLine = barWidthDp >= VOLUME_LINE_MIN_DP,
        paneButtons = barWidthDp >= PANE_BUTTONS_MIN_DP,
        volume = barWidthDp >= VOLUME_MIN_DP,
    )

    /**
     * The artwork and lines and the transport, from what the tools leave of the bar ([freeDp]),
     * title-first (docs/ui.md, v0.0.9): at least 112 and 232 dp; more room goes to the artwork and
     * lines up to 280 dp, then to the transport up to 340 dp, then to the artwork and lines again.
     * So a window about 1000 dp wide still shows some 14 characters of the title. With less than
     * both least widths, the transport keeps its least and the title has what is left.
     */
    fun columns(freeDp: Float): BarColumnWidths {
        val free = freeDp.coerceAtLeast(0f)
        if (free <= START_MIN_DP + MIDDLE_MIN_DP) {
            val middle = free.coerceAtMost(MIDDLE_MIN_DP)
            return BarColumnWidths(free - middle, middle)
        }
        var more = free - START_MIN_DP - MIDDLE_MIN_DP
        val start = (START_FIRST_DP - START_MIN_DP).coerceAtMost(more)
        more -= start
        val middle = (MIDDLE_MAX_DP - MIDDLE_MIN_DP).coerceAtMost(more)
        more -= middle
        return BarColumnWidths(START_MIN_DP + start + more, MIDDLE_MIN_DP + middle)
    }
}
