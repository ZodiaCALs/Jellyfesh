package org.jellyfesh.android.ffi

// Conversions for the core's v0.1.2 types: page layouts (ADR-0050), the mini player's window (ADR-0049) and what a
// lyric line is (ADR-0051), next to FfiMapping. Like it, the only code that names these generated types.

import org.jellyfesh.ffi.HomeLayout as FHomeLayout
import org.jellyfesh.ffi.LyricLineKind as FLyricLineKind
import org.jellyfesh.ffi.MiniPlayerLayout as FMiniPlayerLayout
import org.jellyfesh.ffi.MiniPlayerShape as FMiniPlayerShape
import org.jellyfesh.ffi.MiniWindow as FMiniWindow
import org.jellyfesh.ffi.MiniWindowClose as FMiniWindowClose
import org.jellyfesh.ffi.MiniWindowLimits as FMiniWindowLimits
import org.jellyfesh.ffi.MiniWindowLines as FMiniWindowLines
import org.jellyfesh.ffi.MiniWindowProgress as FMiniWindowProgress
import org.jellyfesh.ffi.Navigation as FNavigation
import org.jellyfesh.logic.core.HomeLayout
import org.jellyfesh.logic.core.MiniPlayerLayout
import org.jellyfesh.logic.core.MiniPlayerShape
import org.jellyfesh.logic.core.MiniWindow
import org.jellyfesh.logic.core.MiniWindowClose
import org.jellyfesh.logic.core.MiniWindowLimits
import org.jellyfesh.logic.core.MiniWindowLines
import org.jellyfesh.logic.core.MiniWindowProgress
import org.jellyfesh.logic.core.Navigation
import org.jellyfesh.logic.time.LyricLineKind

object FfiMappingV12 {
    // ---- Page layouts (ADR-0050) ----

    fun ffi(navigation: Navigation): FNavigation = when (navigation) {
        Navigation.Sidebar -> FNavigation.SIDEBAR
        Navigation.TopBar -> FNavigation.TOP_BAR
        Navigation.Rail -> FNavigation.RAIL
    }

    fun FNavigation.toLogic(): Navigation = when (this) {
        FNavigation.SIDEBAR -> Navigation.Sidebar
        FNavigation.TOP_BAR -> Navigation.TopBar
        FNavigation.RAIL -> Navigation.Rail
    }

    fun ffi(layout: HomeLayout): FHomeLayout = when (layout) {
        HomeLayout.Shelves -> FHomeLayout.SHELVES
        HomeLayout.Compact -> FHomeLayout.COMPACT
    }

    fun FHomeLayout.toLogic(): HomeLayout = when (this) {
        FHomeLayout.SHELVES -> HomeLayout.Shelves
        FHomeLayout.COMPACT -> HomeLayout.Compact
    }

    // ---- The mini player (ADR-0049) ----

    fun ffi(layout: MiniPlayerLayout): FMiniPlayerLayout = when (layout) {
        MiniPlayerLayout.Card -> FMiniPlayerLayout.CARD
        MiniPlayerLayout.Cover -> FMiniPlayerLayout.COVER
        MiniPlayerLayout.Bar -> FMiniPlayerLayout.BAR
    }

    fun FMiniPlayerLayout.toLogic(): MiniPlayerLayout = when (this) {
        FMiniPlayerLayout.CARD -> MiniPlayerLayout.Card
        FMiniPlayerLayout.COVER -> MiniPlayerLayout.Cover
        FMiniPlayerLayout.BAR -> MiniPlayerLayout.Bar
    }

    fun ffi(shape: MiniPlayerShape): FMiniPlayerShape = when (shape) {
        MiniPlayerShape.Rounded -> FMiniPlayerShape.ROUNDED
        MiniPlayerShape.Square -> FMiniPlayerShape.SQUARE
        MiniPlayerShape.Capsule -> FMiniPlayerShape.CAPSULE
    }

    fun FMiniPlayerShape.toLogic(): MiniPlayerShape = when (this) {
        FMiniPlayerShape.ROUNDED -> MiniPlayerShape.Rounded
        FMiniPlayerShape.SQUARE -> MiniPlayerShape.Square
        FMiniPlayerShape.CAPSULE -> MiniPlayerShape.Capsule
    }

    fun ffi(window: MiniWindow): FMiniWindow = FMiniWindow(
        layout = ffi(window.layout),
        shape = ffi(window.shape),
        width = window.width,
        height = window.height,
        limits = window.limits.let { FMiniWindowLimits(it.minWidth, it.minHeight, it.maxWidth, it.maxHeight, it.square) },
        corner = window.corner,
        padding = window.padding,
        endPadding = window.endPadding,
        inset = window.inset,
        cover = window.cover,
        coverCorner = window.coverCorner,
        gap = window.gap,
        lines = when (window.lines) {
            MiniWindowLines.One -> FMiniWindowLines.ONE
            MiniWindowLines.Two -> FMiniWindowLines.TWO
            MiniWindowLines.Three -> FMiniWindowLines.THREE
        },
        lyrics = window.lyrics,
        lyricsLine = window.lyricsLine,
        title = window.title,
        second = window.second,
        lyric = window.lyric,
        play = window.play,
        skip = window.skip,
        glyph = window.glyph,
        close = window.close,
        closeAt = when (window.closeAt) {
            MiniWindowClose.Corner -> FMiniWindowClose.CORNER
            MiniWindowClose.End -> FMiniWindowClose.END
            MiniWindowClose.Top -> FMiniWindowClose.TOP
        },
        progress = when (window.progress) {
            MiniWindowProgress.Line -> FMiniWindowProgress.LINE
            MiniWindowProgress.Ring -> FMiniWindowProgress.RING
        },
        progressWidth = window.progressWidth,
        progressInset = window.progressInset,
        hideAtEdge = window.hideAtEdge,
        cornerScale = window.cornerScale,
        textScale = window.textScale,
    )

    fun FMiniWindow.toLogic(): MiniWindow = MiniWindow(
        layout = layout.toLogic(),
        shape = shape.toLogic(),
        width = width,
        height = height,
        limits = limits.let { MiniWindowLimits(it.minWidth, it.minHeight, it.maxWidth, it.maxHeight, it.square) },
        corner = corner,
        padding = padding,
        endPadding = endPadding,
        inset = inset,
        cover = cover,
        coverCorner = coverCorner,
        gap = gap,
        lines = when (lines) {
            FMiniWindowLines.ONE -> MiniWindowLines.One
            FMiniWindowLines.TWO -> MiniWindowLines.Two
            FMiniWindowLines.THREE -> MiniWindowLines.Three
        },
        lyrics = lyrics,
        lyricsLine = lyricsLine,
        title = title,
        second = second,
        lyric = lyric,
        play = play,
        skip = skip,
        glyph = glyph,
        close = close,
        closeAt = when (closeAt) {
            FMiniWindowClose.CORNER -> MiniWindowClose.Corner
            FMiniWindowClose.END -> MiniWindowClose.End
            FMiniWindowClose.TOP -> MiniWindowClose.Top
        },
        progress = when (progress) {
            FMiniWindowProgress.LINE -> MiniWindowProgress.Line
            FMiniWindowProgress.RING -> MiniWindowProgress.Ring
        },
        progressWidth = progressWidth,
        progressInset = progressInset,
        hideAtEdge = hideAtEdge,
        cornerScale = cornerScale,
        textScale = textScale,
    )

    // ---- Lyrics (ADR-0051) ----

    fun FLyricLineKind.toLogic(): LyricLineKind = when (this) {
        FLyricLineKind.WORDS -> LyricLineKind.Words
        FLyricLineKind.DOTS -> LyricLineKind.Dots
        FLyricLineKind.END -> LyricLineKind.End
    }
}
