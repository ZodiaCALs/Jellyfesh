package org.jellyfesh.logic.core

// v0.1.2's part of the core's mirror: page layouts (ADR-0050) and the mini player's window (ADR-0049).

/**
 * Where the places are in a window 761 dp and wider (Settings › Appearance › Layout › Navigation);
 * narrower ones keep the tab bar, whatever it says.
 */
enum class Navigation { Sidebar, TopBar, Rail }

/** How Home shows its sections (Settings › Appearance › Layout › Home). */
enum class HomeLayout { Shelves, Compact }

/** What the mini player shows. Android has no Bar: the system allows no window that wide. */
enum class MiniPlayerLayout { Card, Cover, Bar }

/** The mini player's outline, which is the system's on Android. */
enum class MiniPlayerShape { Rounded, Square, Capsule }

/** How large the mini player is, which the system and the person's fingers say on Android. */
enum class MiniPlayerSize { Small, Medium, Large, Custom }

/** How many lines of text the mini player has room for: three have the line being sung on its own. */
enum class MiniWindowLines { One, Two, Three }

enum class MiniWindowClose { Corner, End, Top }

enum class MiniWindowProgress { Line, Ring }

data class MiniWindowLimits(val minWidth: Float, val minHeight: Float, val maxWidth: Float, val maxHeight: Float, val square: Boolean)

/**
 * The mini player's window with every length resolved, in dp (`LookSnapshot.mini_window`;
 * docs/core-api.md, "The mini player's window"). The app has no number of its own for it:
 * [CoreClient.miniWindowSized] says what it is at another size.
 */
data class MiniWindow(
    val layout: MiniPlayerLayout,
    val shape: MiniPlayerShape,
    val width: Float,
    val height: Float,
    val limits: MiniWindowLimits,
    val corner: Float,
    /** From the window's edges to the cover; 0 in the Cover layout. */
    val padding: Float,
    val endPadding: Float,
    val inset: Float,
    val cover: Float,
    val coverCorner: Float,
    /** Between the cover and the lines. */
    val gap: Float,
    val lines: MiniWindowLines,
    /** The line being sung has a place: Show Lyrics Line ([lyricsLine]) is on and the layout has room. */
    val lyrics: Boolean,
    val lyricsLine: Boolean,
    /** Text sizes, before [textScale]. */
    val title: Float,
    val second: Float,
    val lyric: Float,
    val play: Float,
    val skip: Float,
    val glyph: Float,
    val close: Float,
    val closeAt: MiniWindowClose,
    val progress: MiniWindowProgress,
    val progressWidth: Float,
    val progressInset: Float,
    val hideAtEdge: Boolean,
    val cornerScale: Float,
    val textScale: Float,
) {
    companion object {
        /** The core's Card at its Medium size, before the first Look slice. */
        val Default = MiniWindow(
            layout = MiniPlayerLayout.Card,
            shape = MiniPlayerShape.Rounded,
            width = 340f,
            height = 122f,
            limits = MiniWindowLimits(260f, 92f, 720f, 220f, square = false),
            corner = 16f,
            padding = 14f,
            endPadding = 14f,
            inset = 0f,
            cover = 84f,
            coverCorner = 12f,
            gap = 12f,
            lines = MiniWindowLines.Three,
            lyrics = true,
            lyricsLine = true,
            title = 14f,
            second = 12f,
            lyric = 13f,
            play = 31f,
            skip = 29f,
            glyph = 12f,
            close = 22f,
            closeAt = MiniWindowClose.Corner,
            progress = MiniWindowProgress.Line,
            progressWidth = 2f,
            progressInset = 16f,
            hideAtEdge = false,
            cornerScale = 1f,
            textScale = 1f,
        )
    }
}
