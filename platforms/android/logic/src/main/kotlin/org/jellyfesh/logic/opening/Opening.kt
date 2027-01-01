package org.jellyfesh.logic.opening

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.jellyfesh.logic.core.Animations
import org.jellyfesh.logic.core.AppearancePref
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.motion.Movement
import org.jellyfesh.logic.settings.AppIcon
import org.jellyfesh.logic.settings.AppIcons

/**
 * What the opening needs of the settings, kept by the app itself (ADR-0047 §4): the first window is up before
 * the core has said anything, so each start goes by the copy the last one left. Without one (the first start) it
 * plays, with Automatic's icon.
 */
data class OpeningCopy(
    /** Opening Animation is on. */
    val plays: Boolean = true,
    /** The App Icon setting. */
    val icon: String = AppIcons.AUTOMATIC,
    /** Reduce Motion and Transparency is on. */
    val reduceEffects: Boolean = false,
    /** Theme: light, dark or the system's, so the cover has the colours the app then has. */
    val appearance: AppearancePref = AppearancePref.System,
    /** How much the app moves; the opening does not play with Off (ADR-0056 §5). */
    val animations: Animations = Animations.Lively,
) {
    constructor(settings: Settings) : this(settings.openingAnimation, settings.appIcon, settings.reduceEffects, settings.appearance, settings.animations)

    /** What it shows at a start, where [systemNone] says that the system's animations are turned off: nothing at all, or how. */
    fun movement(systemNone: Boolean): Movement? =
        if (plays) Movement.of(animations, systemLess = false, systemNone, reduceEffects).takeIf { it != Movement.None } else null

    /** As strings, for the app's preferences. */
    fun entries(): Map<String, String> =
        mapOf(PLAYS to plays.toString(), ICON to icon, REDUCES to reduceEffects.toString(), APPEARANCE to appearance.name, ANIMATIONS to animations.name)

    companion object {
        private const val PLAYS = "opening_animation"
        private const val ICON = "app_icon"
        private const val REDUCES = "reduce_effects"
        private const val APPEARANCE = "appearance"
        private const val ANIMATIONS = "animations"

        /** The copy that [kept] holds; what it does not hold, or holds wrongly, is as without one. */
        fun of(kept: (String) -> String?): OpeningCopy {
            val none = OpeningCopy()
            return OpeningCopy(
                plays = kept(PLAYS)?.toBooleanStrictOrNull() ?: none.plays,
                icon = kept(ICON) ?: none.icon,
                reduceEffects = kept(REDUCES)?.toBooleanStrictOrNull() ?: none.reduceEffects,
                appearance = AppearancePref.entries.firstOrNull { it.name == kept(APPEARANCE) } ?: none.appearance,
                animations = Animations.entries.firstOrNull { it.name == kept(ANIMATIONS) } ?: none.animations,
            )
        }

        /** The icon whose colours the cover draws in: Automatic is Ice in the light appearance and Steel in the dark one. */
        fun palette(icon: String, dark: Boolean): AppIcon = AppIcons.chosen(icon) ?: if (dark) AppIcon.Steel else AppIcon.Ice
    }
}

/** An app icon's colours in the opening, ARGB. */
data class OpeningPalette(val tileTop: Int, val tileBottom: Int, val glyphTop: Int, val glyphBottom: Int, /** The light on the tile. */ val light: Int) {
    companion object {
        /** From a token of the group `opening`: "#e7f9fd #a4dcea #0058a3 #032e84 #ffffff99", CSS colours. */
        fun of(token: String): OpeningPalette {
            val (tileTop, tileBottom, glyphTop, glyphBottom, light) = token.split(' ').map(::argb)
            return OpeningPalette(tileTop, tileBottom, glyphTop, glyphBottom, light)
        }

        private fun argb(css: String): Int {
            val digits = css.removePrefix("#")
            val rgb = digits.take(6).toLong(16)
            val alpha = if (digits.length == 8) digits.drop(6).toLong(16) else 0xFF
            return (alpha shl 24 or rgb).toInt()
        }
    }
}

/** One playing of the opening animation. */
data class OpeningRun(
    val id: Int,
    /** The App Icon setting. */
    val icon: String,
    /** Under Reduce Motion the finished icon only fades in and out. */
    val still: Boolean,
    /** Android's own splash screen may still lie over it: it stands at its start until that has gone. */
    val waits: Boolean = false,
    /** The splash screen shows the icon's tile, so it starts from there. */
    val fromTile: Boolean = false,
    /** A touch or a key ended it: it fades away. */
    val skipped: Boolean = false,
)

/**
 * When the opening animation lies over the window (ADR-0047): at a cold start, by the copy of the settings that the
 * last start left, and when Opening Animation is turned on. It holds nothing up; what opens by itself waits for it.
 * On the main thread.
 */
class Opening {
    private val _run = MutableStateFlow<OpeningRun?>(null)

    /** The run over the window, or null. */
    val run: StateFlow<OpeningRun?> = _run.asStateFlow()
    private var runs = 0

    /**
     * A cold start; [systemNone]: the system's animations are turned off. [splash]: Android shows its splash screen with
     * the icon's tile first, and says when it goes ([uncovered]).
     */
    fun start(kept: OpeningCopy, systemNone: Boolean, splash: Boolean) {
        val movement = kept.movement(systemNone) ?: return
        begin(OpeningRun(++runs, kept.icon, still = movement == Movement.Fades, waits = splash, fromTile = splash))
    }

    /** Over the window as it is: Opening Animation was turned on. */
    fun play(icon: String, still: Boolean) = begin(OpeningRun(++runs, icon, still))

    private fun begin(run: OpeningRun) {
        _run.value = run
    }

    /**
     * Android's splash screen has gone: what lay under it starts now, from the tile if the splash screen had one
     * ([tile]). A run that had begun under it, as the splash screen stayed long, starts again: nobody saw it.
     */
    fun uncovered(tile: Boolean) {
        _run.value = _run.value?.takeIf { it.waits }?.copy(id = ++runs, waits = false, fromTile = tile) ?: return
    }

    /** A touch on the cover, or any key. */
    fun skip() {
        _run.value = _run.value?.copy(skipped = true) ?: return
    }

    /** Run [id]'s cover has gone. */
    fun ended(id: Int) {
        if (_run.value?.id == id) _run.value = null
    }
}
