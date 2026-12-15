package org.jellyfesh.logic.player

import org.jellyfesh.logic.core.MiniPlayerStyle
import org.jellyfesh.logic.core.NowPlayingLayout

/**
 * The panes of Now Playing: beside the artwork on wide windows, or one at a time on phones.
 * Comments only for a song from a source that shows them (v0.0.7).
 */
enum class NowPlayingPanel { Lyrics, Queue, Info, Comments }

/** How Now Playing arranges itself for the look's layout (ADR-0020), the window and the chosen pane. */
sealed interface NowPlayingArrangement {
    /** Phones' stage without a pane: the artwork, the title and the dock. */
    data object Hero : NowPlayingArrangement

    /** Wide windows' stage: the artwork and the title beside the pane. */
    data class Side(val panel: NowPlayingPanel) : NowPlayingArrangement

    /** A pane over the dock, the title in the dock (phones). */
    data class Pane(val panel: NowPlayingPanel) : NowPlayingArrangement

    /** The Artwork layout: a large cover with the line being sung below it. */
    data object CoverAndLine : NowPlayingArrangement

    /** The Lyrics layout: the pane across the screen, a small cover and the title in its corner. */
    data class Across(val panel: NowPlayingPanel) : NowPlayingArrangement
}

/** The player at the bottom of the library screens. */
enum class MiniPlayerKind {
    /** The player bar (wide windows). */
    Bar,

    /** The mini-player pill: cover, title and Play. */
    Mini,

    /** A smaller floating capsule at the trailing side. */
    Floating,
}

object NowPlayingLayouts {
    /**
     * Stage is v0.0.6. Artwork shows a large cover with the sung line where the Lyrics pane was;
     * phones still open each pane with its button, and wide windows keep Queue and Info beside the
     * cover. Lyrics puts the lyrics (and on wide windows any pane) across the screen with a small
     * cover in the corner; phones open Queue and Info as panes.
     */
    fun arrangement(layout: NowPlayingLayout, wide: Boolean, panel: NowPlayingPanel?): NowPlayingArrangement = when (layout) {
        NowPlayingLayout.Stage -> when {
            wide -> NowPlayingArrangement.Side(panel ?: NowPlayingPanel.Lyrics)
            panel == null -> NowPlayingArrangement.Hero
            else -> NowPlayingArrangement.Pane(panel)
        }
        NowPlayingLayout.Artwork -> when {
            panel == null -> NowPlayingArrangement.CoverAndLine
            wide && panel == NowPlayingPanel.Lyrics -> NowPlayingArrangement.CoverAndLine
            wide -> NowPlayingArrangement.Side(panel)
            else -> NowPlayingArrangement.Pane(panel)
        }
        NowPlayingLayout.Lyrics -> when {
            wide -> NowPlayingArrangement.Across(panel ?: NowPlayingPanel.Lyrics)
            panel == null || panel == NowPlayingPanel.Lyrics -> NowPlayingArrangement.Across(NowPlayingPanel.Lyrics)
            else -> NowPlayingArrangement.Pane(panel)
        }
    }

    /** The pane button shown as chosen: the pane on screen, if any. */
    fun chosen(arrangement: NowPlayingArrangement): NowPlayingPanel? = when (arrangement) {
        NowPlayingArrangement.Hero, NowPlayingArrangement.CoverAndLine -> null
        is NowPlayingArrangement.Side -> arrangement.panel
        is NowPlayingArrangement.Pane -> arrangement.panel
        is NowPlayingArrangement.Across -> arrangement.panel
    }

    /** Bar is v0.0.6 (the player bar on wide windows, the pill on phones); Compact is the pill everywhere; Floating the small capsule. */
    fun miniPlayer(style: MiniPlayerStyle, wide: Boolean): MiniPlayerKind = when (style) {
        MiniPlayerStyle.Bar -> if (wide) MiniPlayerKind.Bar else MiniPlayerKind.Mini
        MiniPlayerStyle.Compact -> MiniPlayerKind.Mini
        MiniPlayerStyle.Floating -> MiniPlayerKind.Floating
    }
}

/** What Now Playing draws behind it. */
sealed interface NowPlayingBackdrop {
    /** A baked image the core gives (the artwork backdrop or the Blurred Cover), drawn scaled up. */
    data class Image(val path: String, val blurredCover: Boolean) : NowPlayingBackdrop

    /** Misty's field. */
    data object Misty : NowPlayingBackdrop

    /** The Fluid backdrop (ADR-0039, Jellyfesh Pro): [spec]'s glows in [colours] (ARGB, the base first). */
    data class Fluid(val spec: org.jellyfesh.logic.core.FluidSpec, val colours: List<Int>) : NowPlayingBackdrop
}

/**
 * Now Playing Background (docs/ui.md, "Rows, glass and Misty 1.2"; ADR-0029 §6): the artwork
 * backdrop, the Blurred Cover or the Misty field, each baked by the core for the appearance in
 * use. Without its image (no cover yet, a remote session's song) the field stands in.
 */
object NowPlayingBackdrops {
    /**
     * The backdrop to draw: the look's (ADR-0039: Fluid needs Pro, so the core says Artwork while it is off), or
     * without a look the settings' with Fluid as Artwork. Fluid takes the theme's four colours.
     */
    fun of(
        settings: org.jellyfesh.logic.core.Settings,
        theme: org.jellyfesh.logic.core.ThemeSnapshot?,
        dark: Boolean,
        remote: Boolean,
        look: org.jellyfesh.logic.core.LookSnapshot? = null,
    ): NowPlayingBackdrop {
        if (remote || theme == null) return NowPlayingBackdrop.Misty
        val chosen = look?.backdrop ?: settings.nowPlayingBackground
        return when (chosen) {
            org.jellyfesh.logic.core.NowPlayingBackground.Artwork -> theme.backdrop(dark)?.let { NowPlayingBackdrop.Image(it, blurredCover = false) }
            org.jellyfesh.logic.core.NowPlayingBackground.BlurredCover -> theme.blurredCover(dark)?.let { NowPlayingBackdrop.Image(it, blurredCover = true) }
            org.jellyfesh.logic.core.NowPlayingBackground.Misty -> null
            org.jellyfesh.logic.core.NowPlayingBackground.Fluid -> {
                val spec = look?.fluid
                val colours = theme.fluid(dark)
                if (spec != null && colours.size >= 4) {
                    NowPlayingBackdrop.Fluid(spec, colours.take(4))
                } else {
                    theme.backdrop(dark)?.let { NowPlayingBackdrop.Image(it, blurredCover = false) }
                }
            }
        } ?: NowPlayingBackdrop.Misty
    }

    /** The hero artwork sits in a Clear frame over the Misty field (the Misty background only). */
    fun framesArtwork(settings: org.jellyfesh.logic.core.Settings): Boolean =
        settings.nowPlayingBackground == org.jellyfesh.logic.core.NowPlayingBackground.Misty
}
