package org.jellyfesh.logic.player

/** What the full player bar shows besides the quality badge, the mini player button and More. */
data class PlayerBarTools(
    /**
     * The volume's slider beside its button; else the slider folds into the button, which opens
     * it in a popover on the Panel Material (v0.0.10).
     */
    val volumeLine: Boolean,
    /** Lyrics and Queue (Now Playing has both). */
    val paneButtons: Boolean,
    /** The volume's button, with its slider beside it when [volumeLine]. */
    val volume: Boolean,
    /** The mini player button (where the device has one); else More holds Open Mini Player. */
    val miniPlayerButton: Boolean = true,
)

/**
 * The widths of the full bar's first column ([start]: the artwork and lines, then the heart) and its
 * transport ([middle]), in dp.
 */
data class BarColumnWidths(val start: Float, val middle: Float) {
    /** The artwork and lines: the first column less the heart's place. */
    val lines: Float get() = (start - PlayerBarLayout.HEART_DP).coerceAtLeast(0f)
}

/**
 * The full player bar's measures (docs/ui.md, "The player bar and the mini player"), as Jellyfesh
 * Web sets them: the tools as wide as they need, then the artwork and lines and the transport
 * sharing the rest title-first ([columns]), with the heart after the lines (v0.0.10). The title
 * keeps at least its v0.0.9 room, heart included ("Room for the title"): a bar short of room folds
 * its tools in this order. The volume's slider folds into its button (under 1,100 dp); then the
 * mini player button moves into More (under 1,000 dp, where v0.0.9 had no slider left to fold, so
 * it makes the heart's room); only then Lyrics and Queue go (under 760, as in v0.0.9), then the
 * volume's button (under 640). The volume keys and scrolling over the button still change the
 * volume; Now Playing and the keyboard shortcuts still have Lyrics and Queue.
 */
object PlayerBarLayout {
    const val START_MIN_DP = 112f

    /** The artwork and lines grow to this before the transport grows. */
    const val START_FIRST_DP = 280f
    const val MIDDLE_MIN_DP = 232f
    const val MIDDLE_MAX_DP = 340f

    /**
     * The heart after the two lines (docs/ui.md, "The player bar takes the rows' heart and links"):
     * its place at every width, outside the lines' 112–280 dp, as a row's heart (the web's 32 px
     * glyph button, in Android's 48 dp touch target, PLT-09).
     */
    const val HEART_DP = 48f

    /** The volume with its slider, as wide as the web's. */
    const val VOLUME_DP = 132f

    /** The narrowest bar that shows the volume's slider beside its button (1,100 px from v0.0.10). */
    const val VOLUME_LINE_MIN_DP = 1100f
    /** The narrowest bar that keeps the mini player button out of More. */
    const val MINI_PLAYER_MIN_DP = 1000f
    const val PANE_BUTTONS_MIN_DP = 760f
    const val VOLUME_MIN_DP = 640f

    /** What a bar [barWidthDp] wide shows. */
    fun tools(barWidthDp: Float): PlayerBarTools = PlayerBarTools(
        volumeLine = barWidthDp >= VOLUME_LINE_MIN_DP,
        paneButtons = barWidthDp >= PANE_BUTTONS_MIN_DP,
        volume = barWidthDp >= VOLUME_MIN_DP,
        miniPlayerButton = barWidthDp >= MINI_PLAYER_MIN_DP,
    )

    /**
     * The first column and the transport, from what the tools leave of the bar ([freeDp]),
     * title-first (docs/ui.md, v0.0.9): the heart keeps its [HEART_DP] (v0.0.10); of the rest, the
     * artwork and lines take at least 112 dp and the transport 232; more room goes to the artwork
     * and lines up to 280 dp, then to the transport up to 340 dp, then to the artwork and lines
     * again. So a window about 1000 dp wide still shows some 14 characters of the title. With less
     * than both least widths, the transport keeps its least and the title has what is left.
     */
    fun columns(freeDp: Float): BarColumnWidths {
        if (freeDp <= HEART_DP) return BarColumnWidths(freeDp.coerceAtLeast(0f), 0f)
        val free = freeDp - HEART_DP
        if (free <= START_MIN_DP + MIDDLE_MIN_DP) {
            val middle = free.coerceAtMost(MIDDLE_MIN_DP)
            return BarColumnWidths(free - middle + HEART_DP, middle)
        }
        var more = free - START_MIN_DP - MIDDLE_MIN_DP
        val start = (START_FIRST_DP - START_MIN_DP).coerceAtMost(more)
        more -= start
        val middle = (MIDDLE_MAX_DP - MIDDLE_MIN_DP).coerceAtMost(more)
        more -= middle
        return BarColumnWidths(START_MIN_DP + start + more + HEART_DP, MIDDLE_MIN_DP + middle)
    }
}

/**
 * Scrolling over the folded volume's button (docs/ui.md, "Room for the title", v0.0.10): each
 * notch away from the person raises the volume a step, each notch toward them lowers it.
 */
object VolumeScroll {
    const val STEP = 0.05f

    /** The volume after a scroll of [deltaY] (positive toward the person) from [volume]; null for no scroll. */
    fun next(volume: Float, deltaY: Float): Float? = when {
        deltaY > 0f -> (volume - STEP).coerceIn(0f, 1f)
        deltaY < 0f -> (volume + STEP).coerceIn(0f, 1f)
        else -> null
    }
}
