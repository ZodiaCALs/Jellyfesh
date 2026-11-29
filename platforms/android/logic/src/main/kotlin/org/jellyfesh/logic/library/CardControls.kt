package org.jellyfesh.logic.library

/**
 * When an album or playlist card shows its play button and More (docs/ui.md, "Rows and cards",
 * v0.0.9). The app says what the person points with; this decides.
 */
object CardControls {
    /** The play button: while a mouse is over the card or keyboard focus is on it or its buttons ([raised]). */
    fun showsPlay(raised: Boolean): Boolean = raised

    /**
     * More: while [raised], and at all times where nothing can hover, on phones and tablets
     * without a mouse, touchpad or trackball ([canHover] false), as Jellyfesh Web shows it under
     * `(hover: none)`. While keys move the focus ([keyboard]) it shows on the focused card only.
     */
    fun showsMore(raised: Boolean, canHover: Boolean, keyboard: Boolean): Boolean = raised || (!canHover && !keyboard)
}
