package org.jellyfesh.logic.settings

import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.TrialSnapshot

/**
 * Trying looks (ADR-0046): what Settings › Appearance and Customize's page send and show while the
 * core tries a change on the whole app. The trial is the core's (`TrySettings`,
 * `TryPluginSettings`, `KeepTrial`, `UndoTrial` and the Trial slice); these rules say which command
 * a change sends, what a plugin's form shows, what the bar says and what Keep does.
 */
object TrialModel {
    /** A look changed on the page: tried, not saved ([change] on the settings shown). */
    fun tryLooks(settings: Settings, change: Settings.() -> Settings): Command = Command.TrySettings(settings.change())

    /** Whether a plugin's settings are tried before they are kept: an appearance plugin's (Customize). */
    fun triesSettings(plugin: PluginSummary): Boolean = Extensions.changesTheLook(plugin)

    /** A change of a plugin's settings: tried for an appearance plugin, else saved at once. */
    fun pluginSettings(plugin: PluginSummary, settingsJson: String): Command =
        if (triesSettings(plugin)) Command.TryPluginSettings(plugin.id, settingsJson) else Command.SetPluginSettings(plugin.id, settingsJson)

    /** Reset to Defaults: tried for an appearance plugin (`{}` is every default), else saved at once. */
    fun resetToDefaults(plugin: PluginSummary): Command =
        if (triesSettings(plugin)) Command.TryPluginSettings(plugin.id, "{}") else Command.ResetPluginSettings(plugin.id)

    /** The settings a plugin's form shows: the tried ones while the trial holds them, else [stored]. */
    fun shownSettings(trial: TrialSnapshot, plugin: String, stored: String): String =
        trial.pluginSettingsJson?.takeIf { trial.active && trial.plugin == plugin } ?: stored

    /** What the bar says under "Trying a new look.". */
    enum class Note { KeepOrUndo, NeedsPro }

    /** The bar for the Trial slice; null hides it. */
    fun note(trial: TrialSnapshot): Note? = when {
        !trial.active -> null
        trial.needsPro -> Note.NeedsPro
        else -> Note.KeepOrUndo
    }

    /** What Keep does: send `KeepTrial`, after opening the Pro sheet when the trial needs Pro. */
    enum class Keep { Save, ProSheet }

    fun keep(trial: TrialSnapshot): Keep = if (trial.needsPro) Keep.ProSheet else Keep.Save

    /** Leaving the page (another Settings section, another screen) undoes a trial not kept. */
    fun undoOnLeaving(trial: TrialSnapshot): Boolean = trial.active
}
