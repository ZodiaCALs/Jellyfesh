package org.jellyfesh.logic.images

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import org.jellyfesh.logic.core.ArtworkRef
import org.jellyfesh.logic.core.ItemKind
import org.jellyfesh.logic.core.SourceItem

/** A source item's cover (v0.0.10): the library's thumbnail by hash first, else its artwork. */
class ItemCoversTest {
    private fun item(artwork: ArtworkRef?, hash: String?) =
        SourceItem("org.jellyfesh.library", ItemKind.Album, "a1", "Album", null, null, null, artwork, true, null, null, emptyList(), artworkHash = hash)

    @Test
    fun theLibrarysHashWinsOverASourcesPicture() {
        // A library song in merged search can carry a source's picture too: the library's art shows.
        assertEquals(ItemCover.Library("abc123"), ItemCovers.of(item(ArtworkRef.Url("https://example.org/cover.jpg"), "abc123")))
        assertEquals(ItemCover.Library("abc123"), ItemCovers.of(item(null, "abc123")))
    }

    @Test
    fun withoutAHashTheArtworkShowsAsBefore() {
        val url = ArtworkRef.Url("https://example.org/cover.jpg")
        assertEquals(ItemCover.Ref(url), ItemCovers.of(item(url, null)))
        assertEquals(ItemCover.Ref(url), ItemCovers.of(item(url, "")))
        assertNull(ItemCovers.of(item(null, null)))
    }
}
