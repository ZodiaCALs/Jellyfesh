package org.jellyfesh.logic.settings

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.AppearancePref
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.PluginBadge
import org.jellyfesh.logic.core.PluginKind
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.TrialChange
import org.jellyfesh.logic.core.TrialSnapshot
import org.jellyfesh.logic.state.CoreReducer
import org.jellyfesh.logic.state.CoreState

/** Trying looks (ADR-0046): what the pages send and show while the core tries a change. */
class TrialModelTest {
    private fun plugin(id: String, capabilities: List<String>) = PluginSummary(
        id = id,
        name = id,
        version = "0.0.8",
        author = "Jellyfesh",
        badge = PluginBadge.Official,
        vendorPlayback = false,
        capabilities = capabilities,
        authMethods = emptyList(),
        enabled = true,
        account = null,
        settingsSchemaJson = "{}",
        settingsJson = """{"corners":1}""",
        icon = null,
        kind = PluginKind.Extension,
        requiresPro = true,
    )

    private val customize = plugin("org.jellyfesh.customize", listOf("appearance"))
    private val aiLyrics = plugin("org.jellyfesh.ai-lyrics", listOf("auth", "make_lyrics"))

    private fun trying(needsPro: Boolean = false, keeping: Boolean = false) = TrialSnapshot(
        version = 3,
        active = true,
        changes = listOf(TrialChange.Theme),
        plugin = null,
        pluginSettingsJson = null,
        needsPro = needsPro,
        keeping = keeping,
    )

    @Test
    fun looksAreTriedOtherSettingsSaved() {
        val settings = Settings()
        assertEquals(Command.TrySettings(settings.copy(appearance = AppearancePref.Dark)), TrialModel.tryLooks(settings) { copy(appearance = AppearancePref.Dark) })
        // The page's own Reduce Motion and Transparency stays a SetSettings.
        assertEquals(Command.SetSettings(settings.copy(reduceEffects = true)), SettingsEdits.set(settings) { copy(reduceEffects = true) })
    }

    @Test
    fun anAppearancePluginsSettingsAreTriedOthersSaved() {
        assertTrue(TrialModel.triesSettings(customize))
        assertFalse(TrialModel.triesSettings(aiLyrics))
        assertEquals(Command.TryPluginSettings(customize.id, """{"corners":1.5}"""), TrialModel.pluginSettings(customize, """{"corners":1.5}"""))
        assertEquals(Command.SetPluginSettings(aiLyrics.id, "{}"), TrialModel.pluginSettings(aiLyrics, "{}"))
        assertEquals(Command.TryPluginSettings(customize.id, "{}"), TrialModel.resetToDefaults(customize))
        assertEquals(Command.ResetPluginSettings(aiLyrics.id), TrialModel.resetToDefaults(aiLyrics))
    }

    @Test
    fun theFormShowsTheTriedSettingsOfItsPlugin() {
        val tried = trying(needsPro = true).copy(plugin = customize.id, pluginSettingsJson = """{"corners":1.5}""", changes = listOf(TrialChange.Plugin))
        assertEquals("""{"corners":1.5}""", TrialModel.shownSettings(tried, customize.id, customize.settingsJson))
        assertEquals(customize.settingsJson, TrialModel.shownSettings(tried, "org.other", customize.settingsJson))
        assertEquals(customize.settingsJson, TrialModel.shownSettings(TrialSnapshot.None, customize.id, customize.settingsJson))
        assertEquals(customize.settingsJson, TrialModel.shownSettings(tried.copy(active = false), customize.id, customize.settingsJson))
    }

    @Test
    fun theBarAndKeepFollowTheTrial() {
        assertNull(TrialModel.note(TrialSnapshot.None))
        assertEquals(TrialModel.Note.KeepOrUndo, TrialModel.note(trying()))
        assertEquals(TrialModel.Note.NeedsPro, TrialModel.note(trying(needsPro = true)))
        assertEquals(TrialModel.Keep.Save, TrialModel.keep(trying()))
        assertEquals(TrialModel.Keep.ProSheet, TrialModel.keep(trying(needsPro = true)))
        assertTrue(TrialModel.undoOnLeaving(trying()))
        assertFalse(TrialModel.undoOnLeaving(TrialSnapshot.None))
    }

    @Test
    fun theStoreKeepsTheNewestTrialSlice() {
        var state = CoreState()
        assertEquals(TrialSnapshot.None, state.trial)
        state = CoreReducer.reduce(state, CoreEvent.Trial(trying(keeping = true).copy(version = 5)))
        state = CoreReducer.reduce(state, CoreEvent.Trial(TrialSnapshot.None.copy(version = 4)))
        assertTrue(state.trial.active && state.trial.keeping)
        state = CoreReducer.reduce(state, CoreEvent.Trial(TrialSnapshot.None.copy(version = 6)))
        assertFalse(state.trial.active)
    }
}
