package org.jellyfesh.android.system

import android.app.Activity
import android.content.res.Resources
import android.os.Build
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import org.jellyfesh.android.R
import org.jellyfesh.logic.core.AppearancePref
import org.jellyfesh.logic.opening.Opening
import org.jellyfesh.logic.opening.OpeningCopy
import org.jellyfesh.logic.settings.AppIcon
import org.jellyfesh.logic.settings.AppIcons

/**
 * Android's own splash screen and the opening animation, as one movement (ADR-0047). From Android 12 the system
 * draws a splash screen before the app draws anything: here the app icon's tile alone, in the middle of the window,
 * where the opening's first frame has it too (values-v31/splash.xml, made by scripts/gen_opening.py). The opening
 * lies under it and starts as it goes. Before Android 12 there is only the window's colour, and the tile fades in.
 */
class SplashScreens(private val activity: Activity, private val opening: Opening) {
    private var follows: Job? = null
    private var theme: Int? = null

    /**
     * The window was created: when the opening plays in it, the splash screen goes at once, with no movement of its
     * own, and says so. Else it goes as Android has it.
     */
    fun handOver() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || opening.run.value == null) return
        activity.splashScreen.setOnExitAnimationListener { splash ->
            // Without an icon when another app opened Jellyfesh.
            opening.uncovered(tile = splash.iconView != null)
            splash.remove()
        }
    }

    /** The next start's splash screen goes by [copy], from onStart to onStop. */
    fun follow(copy: StateFlow<OpeningCopy>, scope: CoroutineScope) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
        follows = scope.launch {
            copy.collect {
                val wanted = theme(it)
                if (wanted == theme) return@collect
                theme = wanted
                activity.splashScreen.setSplashScreenTheme(wanted)
            }
        }
    }

    fun stop() {
        follows?.cancel()
        follows = null
    }

    /** The theme whose splash screen fits [copy]: its icon's tile, or the launcher's whole icon while the opening does not play. */
    private fun theme(copy: OpeningCopy): Int {
        val (system, light, dark) = if (copy.movement(DeviceEffects.animationsRemoved(activity)) == null) {
            Triple(R.style.Splash_Whole, R.style.Splash_Light_Whole, R.style.Splash_Dark_Whole)
        } else {
            when (AppIcons.chosen(copy.icon)) {
                // Automatic is the manifest's own.
                null -> Triple(Resources.ID_NULL, R.style.Splash_Light, R.style.Splash_Dark)
                AppIcon.Ice -> Triple(R.style.Splash_Ice, R.style.Splash_Light_Ice, R.style.Splash_Dark_Ice)
                AppIcon.Steel -> Triple(R.style.Splash_Steel, R.style.Splash_Light_Steel, R.style.Splash_Dark_Steel)
                AppIcon.Original -> Triple(R.style.Splash_Original, R.style.Splash_Light_Original, R.style.Splash_Dark_Original)
                AppIcon.NavyTide -> Triple(R.style.Splash_NavyTide, R.style.Splash_Light_NavyTide, R.style.Splash_Dark_NavyTide)
                AppIcon.Royal -> Triple(R.style.Splash_Royal, R.style.Splash_Light_Royal, R.style.Splash_Dark_Royal)
                AppIcon.TealDeep -> Triple(R.style.Splash_TealDeep, R.style.Splash_Light_TealDeep, R.style.Splash_Dark_TealDeep)
                AppIcon.SeaGlass -> Triple(R.style.Splash_SeaGlass, R.style.Splash_Light_SeaGlass, R.style.Splash_Dark_SeaGlass)
                AppIcon.Electric -> Triple(R.style.Splash_Electric, R.style.Splash_Light_Electric, R.style.Splash_Dark_Electric)
                AppIcon.Abyss -> Triple(R.style.Splash_Abyss, R.style.Splash_Light_Abyss, R.style.Splash_Dark_Abyss)
                AppIcon.Lagoon -> Triple(R.style.Splash_Lagoon, R.style.Splash_Light_Lagoon, R.style.Splash_Dark_Lagoon)
            }
        }
        return when (copy.appearance) {
            AppearancePref.System -> system
            AppearancePref.Light -> light
            AppearancePref.Dark -> dark
        }
    }
}
