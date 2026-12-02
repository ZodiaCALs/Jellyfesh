package org.jellyfesh.logic.sources

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.BecauseYouPlayed
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ForYouSnapshot
import org.jellyfesh.logic.core.ForYouSource
import org.jellyfesh.logic.core.ItemKind
import org.jellyfesh.logic.core.SourceItem

/** For You (docs/ui.md, "For You", v0.0.10). */
class ForYouTest {
    private fun item(id: String) = SourceItem("org.example", ItemKind.Album, id, "Title $id", null, null, null, null, true, null, null, emptyList())

    private fun source(plugin: String, items: Int = 0, loading: Boolean = false, error: String? = null) =
        ForYouSource(plugin, "Name $plugin", null, (1..items).map { item("$plugin$it") }, 1_000, loading, error)

    @Test
    fun aShelfForEachRecommendingSourceThenBecauseYouPlayed() {
        val snapshot = ForYouSnapshot(
            3,
            listOf(source("a", items = 2), source("b"), source("c", loading = true), source("d", error = "Signed out")),
            listOf(BecauseYouPlayed("Someone", listOf(item("x"))), BecauseYouPlayed("Nobody", emptyList())),
            becauseLoading = false,
            becauseRefreshedAtMs = 2_000,
        )
        val shelves = ForYouModel.shelves(snapshot)
        // "b" recommends nothing and isn't loading: no shelf is padded.
        assertEquals(listOf("fy:a", "fy:c", "fy:d", "because:Someone"), shelves.map { it.key })
        val loading = shelves[1] as ForYouShelf.Source
        assertTrue(loading.placeholder)
        val failed = shelves[2] as ForYouShelf.Source
        assertEquals("Signed out", failed.failed)
        assertFalse(ForYouModel.empty(snapshot))
        assertEquals(Command.RefreshForYou("d"), ForYouModel.retry(failed.source))
        assertEquals(Command.RefreshForYou(null), ForYouModel.refresh())
    }

    @Test
    fun becauseYouPlayedLoadingShowsTwoPlaceholdersAndNothingAtAllIsEmpty() {
        val loading = ForYouSnapshot(1, emptyList(), emptyList(), becauseLoading = true, becauseRefreshedAtMs = null)
        assertEquals(listOf("because-loading:0", "because-loading:1"), ForYouModel.shelves(loading).map { it.key })
        assertFalse(ForYouModel.empty(loading))
        assertTrue(ForYouModel.empty(ForYouSnapshot.Empty))
    }
}
