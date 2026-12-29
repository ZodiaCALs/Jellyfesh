package org.jellyfesh.logic.settings

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.PluginBadge
import org.jellyfesh.logic.core.PluginKind
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.SourcesSnapshot
import org.jellyfesh.logic.settings.PluginGuideModel.Page
import org.jellyfesh.logic.state.CoreState

/** The plugin guide (docs/ui.md, "Plugin Guide"; ADR-0048). */
class PluginGuideModelTest {
    private fun plugin(id: String, kind: PluginKind) =
        PluginSummary(id, id, "1.0", "A", PluginBadge.Official, false, emptyList(), emptyList(), true, null, "{}", "{}", null, kind = kind)

    @Test
    fun itOpensOnceAfterTheWelcomeGuide() {
        assertFalse(PluginGuideModel.due(CoreState()), "not before the core's settings arrive")
        assertFalse(PluginGuideModel.due(CoreState(ready = true)), "the welcome guide comes first")
        // The welcome guide was closed, now or in an earlier version.
        val welcomed = Settings(welcomeSeen = true)
        assertTrue(PluginGuideModel.due(CoreState(ready = true, settings = welcomed)))
        assertFalse(PluginGuideModel.due(CoreState(ready = true, settings = welcomed.copy(pluginGuideSeen = true))))
    }

    @Test
    fun closingItSendsItSeenOnce() {
        val settings = Settings(welcomeSeen = true, showTranslation = false)
        assertEquals(Command.SetSettings(settings.copy(pluginGuideSeen = true)), PluginGuideModel.closed(settings))
        // Opened again from Plugin Guide…: it changes nothing.
        assertNull(PluginGuideModel.closed(settings.copy(pluginGuideSeen = true)))
    }

    @Test
    fun aStoreBuildHasNoPageAboutUnofficialPlugins() {
        assertEquals(Page.entries.toList(), PluginGuideModel.pages(SourcesSnapshot.Empty))
        assertEquals(
            listOf(Page.WhatPluginsAre, Page.AddASource, Page.Manage, Page.InstallFromFile),
            PluginGuideModel.pages(SourcesSnapshot.Empty.copy(canInstallPlugins = false)),
        )
    }

    @Test
    fun theSourcesComeBeforeTheExtensions() {
        val plugins = listOf(plugin("look", PluginKind.Extension), plugin("a", PluginKind.Source), plugin("lyrics", PluginKind.Extension), plugin("b", PluginKind.Source))
        assertEquals(listOf("a", "b", "look", "lyrics"), PluginGuideModel.installed(SourcesSnapshot.Empty.copy(plugins = plugins)).map { it.id })
    }

    @Test
    fun theWordsBetweenStarsAreBold() {
        assertEquals(listOf("Sources" to true, " play music." to false), PluginGuideModel.parts("**Sources** play music."))
        assertEquals(listOf("Plain." to false), PluginGuideModel.parts("Plain."))
    }
}
