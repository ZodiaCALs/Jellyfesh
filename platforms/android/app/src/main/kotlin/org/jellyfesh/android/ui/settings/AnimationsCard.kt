package org.jellyfesh.android.ui.settings

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import org.jellyfesh.android.R
import org.jellyfesh.android.system.DeviceEffects
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.SettingRow
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.theme.JfSwitch
import org.jellyfesh.android.ui.theme.SegmentedControl
import org.jellyfesh.logic.core.Animations
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.motion.Movement
import org.jellyfesh.logic.motion.MovementNote
import org.jellyfesh.logic.settings.SettingsEdits

/**
 * Animations (ADR-0056): how much the app moves, at once and for the whole of it; then whether the icon draws itself when
 * the app opens (ADR-0047), which it does not do with Off.
 */
@Composable
internal fun AnimationsCard(settings: Settings) {
    val graph = LocalGraph.current
    val removed = DeviceEffects.animationsRemoved(LocalContext.current)
    val movement = Movement.of(settings.animations, systemLess = false, systemNone = removed, reduce = settings.reduceEffects)
    fun edit(change: Settings.() -> Settings) = graph.send(SettingsEdits.set(settings, change))
    SettingsCard(stringResource(R.string.animations)) {
        SettingColumn(
            null,
            stringResource(
                when (Movement.note(settings.animations, systemNone = removed, reduce = settings.reduceEffects)) {
                    MovementNote.Levels -> R.string.animations_desc
                    MovementNote.SystemNone -> R.string.animations_system_off
                    MovementNote.Reduced -> R.string.animations_reduced
                },
            ),
        ) {
            SegmentedControl(
                options = Animations.entries,
                selected = settings.animations,
                label = {
                    stringResource(
                        when (it) {
                            Animations.Lively -> R.string.animations_lively
                            Animations.Calm -> R.string.animations_calm
                            Animations.Off -> R.string.animations_off
                        },
                    )
                },
                onSelect = { edit { copy(animations = it) } },
                description = stringResource(R.string.animations),
            )
        }
        Divider()
        SettingRow(stringResource(R.string.opening_animation), description = stringResource(R.string.opening_animation_desc)) {
            JfSwitch(
                settings.openingAnimation,
                { on ->
                    edit { copy(openingAnimation = on) }
                    // Turning it on plays it once over the window as it is.
                    if (on) graph.opening.play(settings.appIcon, still = movement == Movement.Fades)
                },
                enabled = movement != Movement.None,
            )
        }
    }
}
