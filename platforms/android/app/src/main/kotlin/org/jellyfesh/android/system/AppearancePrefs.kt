package org.jellyfesh.android.system

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.jellyfesh.logic.theme.PanelMaterial

/**
 * Appearance choices the core's settings do not hold yet (docs/ui.md, v0.0.10): the Panel
 * Material, kept in the app's own preferences on this device until the core adds
 * `Settings.panel_material`, as Jellyfesh Web keeps it in the browser.
 */
class AppearancePrefs(context: Context) {
    private val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    private val _panelMaterial = MutableStateFlow(PanelMaterial.of(prefs.getString(KEY_PANEL_MATERIAL, null)))

    /** Settings › Appearance › Transparency › Panel Material. */
    val panelMaterial: StateFlow<PanelMaterial> = _panelMaterial.asStateFlow()

    fun setPanelMaterial(material: PanelMaterial) {
        _panelMaterial.value = material
        prefs.edit().putString(KEY_PANEL_MATERIAL, material.stored).apply()
    }

    private companion object {
        const val PREFS = "appearance"
        const val KEY_PANEL_MATERIAL = "panel_material"
    }
}
