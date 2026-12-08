package org.jellyfesh.logic.sources

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import org.jellyfesh.logic.core.PluginBadge
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.SourceOffer
import org.jellyfesh.logic.core.SourcesSnapshot
import org.jellyfesh.logic.core.StreamingQuality

/** What a source gives and its update notice (docs/ui.md, v0.0.10). */
class SourceOffersTest {
    private fun plugin(
        offers: List<SourceOffer> = emptyList(),
        qualities: List<StreamingQuality> = emptyList(),
        update: String? = null,
        id: String = "org.example.music",
    ) = PluginSummary(
        id, "Example", "1.0.0", "someone", PluginBadge.Community, false, emptyList(), emptyList(), true, null, "{}", "{}", null,
        qualities = qualities, offers = offers, update = update,
    )

    @Test
    fun oneLineForEachOfferInTheCoresOrder() {
        val lines = SourceOffers.lines(
            plugin(
                offers = listOf(SourceOffer.Search, SourceOffer.LikedSongs, SourceOffer.QualityLevels, SourceOffer.RemotePlayback),
                qualities = listOf(StreamingQuality.Lossless, StreamingQuality.HiRes, StreamingQuality.High),
            ),
        )
        assertEquals(
            listOf(
                OfferLine(SourceOffer.Search),
                OfferLine(SourceOffer.LikedSongs),
                // Streaming up to the best of its levels.
                OfferLine(SourceOffer.QualityLevels, StreamingQuality.HiRes),
                OfferLine(SourceOffer.RemotePlayback),
            ),
            lines,
        )
        // Quality Levels without a level to name says nothing; only what the source gives is listed.
        assertEquals(emptyList(), SourceOffers.lines(plugin(offers = listOf(SourceOffer.QualityLevels))))
        assertEquals(StreamingQuality.Master, SourceOffers.best(listOf(StreamingQuality.Auto, StreamingQuality.Lossless, StreamingQuality.Master)))
    }

    @Test
    fun anOlderCommunityPluginSaysANewerVersionIsInCommunityPlugins() {
        assertEquals("1.4.0", SourceOffers.update(plugin(update = "1.4.0")))
        assertNull(SourceOffers.update(plugin()))
        val sources = SourcesSnapshot(1, emptyList(), emptyList(), true, communityPluginsUrl = "https://jellyfesh.org/plugins")
        assertEquals("https://jellyfesh.org/plugins", SourceOffers.communityPluginsUrl(sources))
        // Without the address there is no Download.
        assertNull(SourceOffers.communityPluginsUrl(SourcesSnapshot.Empty))
    }
}
