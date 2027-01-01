package org.jellyfesh.logic.core

/** What a trial of looks changes (ADR-0046), in the order the pages show them. */
enum class TrialChange {
    Theme, Accent, Transparency, GlassStyle, PanelMaterial, Backdrop, FluidMotion,
    LyricsSize, LyricsAlign, Translation, Romanization, LyricsBar, LyricsGradual, LyricsFont, LyricsWeight, LyricsColour, WordByWord,
    Navigation, HomeLayout,
    /** The appearance plugin's settings (Customize's page). */
    Plugin,
}

/**
 * Looks being tried (ADR-0046): from Settings › Appearance or Customize's page, shown on the whole
 * app and saved only by Keep. While [active] the page shows the bar with Undo and Keep; its controls
 * show the tried values (the Settings slice; [pluginSettingsJson] for the plugin's form). The core
 * keeps the trial in memory only.
 */
data class TrialSnapshot(
    val version: Long,
    val active: Boolean,
    val changes: List<TrialChange>,
    /** The appearance plugin whose settings are tried. */
    val plugin: String?,
    /** Those settings (JSON, defaults filled in). */
    val pluginSettingsJson: String?,
    /** It tries a Pro look while Pro is off: Keep opens the Pro sheet. */
    val needsPro: Boolean,
    /** Keep was chosen and waits for Pro: the core keeps the trial once Pro is active. */
    val keeping: Boolean,
) {
    companion object {
        val None = TrialSnapshot(0, active = false, changes = emptyList(), plugin = null, pluginSettingsJson = null, needsPro = false, keeping = false)
    }
}
