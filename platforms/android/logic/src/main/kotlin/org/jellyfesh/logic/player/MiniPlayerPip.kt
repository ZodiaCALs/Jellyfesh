package org.jellyfesh.logic.player

import org.jellyfesh.logic.core.MiniPlayerLayout
import org.jellyfesh.logic.core.MiniPlayerSettings
import org.jellyfesh.logic.core.MiniPlayerShape
import org.jellyfesh.logic.core.MiniWindow
import org.jellyfesh.logic.core.MiniWindowLines
import org.jellyfesh.logic.state.CoreState

/** What the picture-in-picture window says about itself (Android 13+ shows it in its menu). */
data class PipCaption(val title: String, val subtitle: String?)

/** The window's proportions, [width] to [height]. */
data class PipAspect(val width: Int, val height: Int)

/** The mini player laid out in a picture-in-picture window: the core's [window], drawn [scale] times its size, its text at [fontScale]. */
data class PipWindow(val window: MiniWindow, val scale: Float, val fontScale: Float)

/**
 * The mini player on Android (ADR-0026 §4; docs/ui.md, "The player bar and the mini player"):
 * picture-in-picture when the person leaves Jellyfesh while music plays, only with Settings ›
 * Appearance › Mini Player in Picture-in-Picture on (off by default: Android documents
 * picture-in-picture for video, calls and navigation). Never the overlay permission. Its layouts
 * (ADR-0049) are the window's proportions: the Card shows the cover, the title and the artist, a
 * progress line and the lyrics bar's line, the Cover the cover alone. Its controls are the media
 * session's, which Android draws itself; its outline, its size and hiding at the screen's edge are
 * Android's too.
 */
object MiniPlayerPip {
    /** The layouts Android's window can have: the Bar is wider than any it allows. */
    val LAYOUTS = listOf(MiniPlayerLayout.Card, MiniPlayerLayout.Cover)

    /** The layout in use: a Bar chosen elsewhere is the Card here. */
    fun layout(settings: MiniPlayerSettings): MiniPlayerLayout = settings.layout.takeIf { it in LAYOUTS } ?: MiniPlayerLayout.Card

    /**
     * The window's proportions for a layout: a square for the Cover, and for the Card as wide as Android
     * lets a window be (2.39 to 1), which is a little less than the core's Card is.
     */
    fun aspect(layout: MiniPlayerLayout): PipAspect = if (layout == MiniPlayerLayout.Cover) PipAspect(1, 1) else PipAspect(239, 100)

    /**
     * The mini player in a window of [widthDp] × [heightDp]: every length is the core's ([sized]:
     * `mini_window_sized`) at that size. Android can make its window smaller than the layout can be, and
     * then all of it is drawn smaller.
     *
     * The core leaves room under the lines for the buttons, which Android draws over the window instead: there are
     * three lines wherever the cover is as high as they are. [fontScale] is the text's, the person's own and the
     * look's; where even two lines do not fit at that, they are as large as they do.
     */
    fun window(
        look: MiniWindow,
        layout: MiniPlayerLayout,
        widthDp: Float,
        heightDp: Float,
        fontScale: Float,
        sized: (MiniWindow, Float, Float) -> MiniWindow,
    ): PipWindow {
        // The outline is the system's, round corners as it draws them.
        val window = sized(look.copy(layout = layout, shape = MiniPlayerShape.Rounded), widthDp, heightDp)
        val scale = minOf(widthDp / window.width, heightDp / window.height).takeIf { it.isFinite() && it > 0f } ?: 1f
        val title = window.title * LINE_HEIGHT
        val artist = window.second * LINE_HEIGHT
        val sung = if (window.lyrics) window.lyric * SUNG_LINE_HEIGHT else 0f
        val lines = if ((title + artist + sung) * fontScale <= window.cover) MiniWindowLines.Three else MiniWindowLines.Two
        val two = title + maxOf(artist, sung)
        return PipWindow(window.copy(lines = lines), scale, if (lines == MiniWindowLines.Three) fontScale else minOf(fontScale, window.cover / two))
    }

    /** The lines' heights, in their text's size, as the core counts them. */
    const val LINE_HEIGHT = 1.2f
    const val SUNG_LINE_HEIGHT = 1.35f

    /** Android 12: auto-enter (`setAutoEnterEnabled`) and seamless resizing can be set. */
    const val AUTO_ENTER_SDK = 31

    /** Android 13: the window's title and subtitle. */
    const val CAPTION_SDK = 33

    /**
     * Whether leaving Jellyfesh now opens the mini player: the setting on ([settingOn]), the device
     * able to ([supported]: `FEATURE_PICTURE_IN_PICTURE`, which low-RAM devices lack), and a song
     * playing, here or on a remote device.
     */
    fun opensOnLeave(state: CoreState, settingOn: Boolean, supported: Boolean): Boolean =
        settingOn && supported && PlayerModel.track(state) != null && PlayerModel.isPlaying(PlayerModel.status(state))

    /**
     * Whether the full bar shows the mini player button, which opens the window at once: only with
     * the setting on and a device able to, as the web hides it where it has no mini player.
     */
    fun showsButton(state: CoreState, settingOn: Boolean, supported: Boolean): Boolean =
        settingOn && supported && PlayerModel.track(state) != null

    /** The title and artist the window carries, or null with nothing to play. */
    fun caption(state: CoreState): PipCaption? {
        val track = PlayerModel.track(state) ?: return null
        return PipCaption(track.title, track.artist ?: track.subtitle)
    }
}
