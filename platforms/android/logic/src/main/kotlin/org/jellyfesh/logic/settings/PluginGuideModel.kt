package org.jellyfesh.logic.settings

import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.PluginKind
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.SourcesSnapshot
import org.jellyfesh.logic.state.CoreState

/**
 * The plugin guide, "Managing Plugins" (ADR-0048; docs/ui.md, "Plugin Guide"): five short pages with the
 * controls of Settings › Sources and Settings › Extensions. It opens once, after the welcome guide, while
 * the core's `pluginGuideSeen` is off, and again from Plugin Guide…. Whether it has been seen is the
 * core's setting; this decides when it opens and which pages it has.
 */
object PluginGuideModel {
    enum class Page { WhatPluginsAre, AddASource, UnofficialPlugins, Manage, InstallFromFile }

    /** The pages of this build: a store build has no unofficial plugins, so no page about them (ADR-0033). */
    fun pages(sources: SourcesSnapshot): List<Page> =
        Page.entries.filter { it != Page.UnofficialPlugins || sources.canInstallPlugins }

    /** Whether it opens by itself: once the welcome guide has been seen, until it has been too. */
    fun due(state: CoreState): Boolean = state.ready && state.settings.welcomeSeen && !state.settings.pluginGuideSeen

    /** The installed plugins as its fourth page lists them: the sources, then the extensions. */
    fun installed(sources: SourcesSnapshot): List<PluginSummary> =
        sources.plugins.filter { it.kind == PluginKind.Source } + sources.plugins.filter { it.kind == PluginKind.Extension }

    /** What closing it sends: the settings with it seen, or nothing when it already was. */
    fun closed(settings: Settings): Command? =
        if (settings.pluginGuideSeen) null else SettingsEdits.set(settings) { copy(pluginGuideSeen = true) }

    /** A text whose words between ** ** are bold, as its parts: the words, and whether they are. */
    fun parts(text: String): List<Pair<String, Boolean>> =
        text.split("**").mapIndexed { i, part -> part to (i % 2 == 1) }.filter { it.first.isNotEmpty() }
}
