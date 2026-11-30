package org.jellyfesh.logic.sources

import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.DownloadTarget
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.SourceOffer
import org.jellyfesh.logic.core.SourcesSnapshot
import org.jellyfesh.logic.core.StreamingQuality
import org.jellyfesh.logic.core.TrackRef

/** A line of "What {Service} Gives Jellyfesh": an offer, with the best streaming level for Quality Levels. */
data class OfferLine(val offer: SourceOffer, val level: StreamingQuality? = null)

/**
 * What a source's page ends with and says about it (docs/ui.md, "Sources, accounts and For You",
 * v0.0.10): what it gives Jellyfesh, the update notice of an older community plugin, and the first
 * Download from a community plugin, which asks first. The core decides each; this reads it.
 */
object SourceOffers {
    /** One line for each offer, in the core's order; Quality Levels names the best of [PluginSummary.qualities]. */
    fun lines(plugin: PluginSummary): List<OfferLine> = plugin.offers.distinct().mapNotNull { offer ->
        if (offer == SourceOffer.QualityLevels) {
            best(plugin.qualities)?.let { OfferLine(offer, it) }
        } else {
            OfferLine(offer)
        }
    }

    /** The best level a source streams at, in the core's order (Auto is no level). */
    fun best(levels: List<StreamingQuality>): StreamingQuality? =
        levels.filter { it != StreamingQuality.Auto }.minByOrNull { it.ordinal }

    /**
     * The update notice: "A newer version ({update}) is in Jellyfesh's Community Plugins.", with
     * Download opening [SourcesSnapshot.communityPluginsUrl] when the core gives one.
     */
    fun update(plugin: PluginSummary): String? = plugin.update?.takeIf { it.isNotBlank() }

    /** Where the update notice's Download goes: the core's address, when it may be opened. */
    fun communityPluginsUrl(sources: SourcesSnapshot): String? = Links.openable(sources.communityPluginsUrl)

    /** The plugin a Download goes to. */
    fun downloadPlugin(command: Command): String? = when (val target = (command as? Command.Download)?.target) {
        is DownloadTarget.Track -> (target.track as? TrackRef.Source)?.track?.plugin
        is DownloadTarget.Collection -> target.plugin
        null -> null
    }

    /** The source a Download asks about first ("Download from {Service}?"), while the core says it should. */
    fun asksFirst(sources: SourcesSnapshot, command: Command): PluginSummary? =
        downloadPlugin(command)?.let { id -> sources.plugins.firstOrNull { it.id == id && it.downloadWarning } }

    /** Accepting it: the core stops asking for that plugin, then the download goes. */
    fun acknowledge(plugin: PluginSummary): Command = Command.AcknowledgeDownloads(plugin.id)
}
