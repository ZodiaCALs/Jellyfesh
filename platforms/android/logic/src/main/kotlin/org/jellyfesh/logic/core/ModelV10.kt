package org.jellyfesh.logic.core

// v0.0.10's contract, Core B (docs/core-api.md; docs/ui.md, "For You" and "CSV playlists"): For
// You's shelves and a CSV import's progress. Mirrors of the core's types; the app decides nothing
// with them that the core has not (ADR-0001).

/** A signed-in source's recommendations: its first page, in its order, as the core last had it. */
data class ForYouSource(
    val plugin: String,
    val name: String,
    /** "Content from {Service}" when its terms ask for it. */
    val attribution: String?,
    val items: List<SourceItem>,
    /** When it was last loaded ("Updated {time} ago"). */
    val refreshedAtMs: Long?,
    val loading: Boolean,
    val error: String?,
)

/** A "Because You Played {artist}" shelf, from recent plays. */
data class BecauseYouPlayed(val artist: String, val items: List<SourceItem>)

/** For You (`Event::ForYou`): the sources' shelves in Sources' order, then Because You Played. */
data class ForYouSnapshot(
    val version: Long,
    val sources: List<ForYouSource>,
    val because: List<BecauseYouPlayed>,
    val becauseLoading: Boolean,
    val becauseRefreshedAtMs: Long?,
) {
    companion object {
        val Empty = ForYouSnapshot(0, emptyList(), emptyList(), becauseLoading = false, becauseRefreshedAtMs = null)
    }
}

/** A row of an imported CSV no song was found for. */
data class MissingSong(val title: String, val artist: String?)

/** A CSV import's progress (`Event::PlaylistImport`), from its `ImportPlaylist` ([request]). */
data class PlaylistImportUpdate(
    val request: Long,
    val name: String,
    val total: Int,
    val done: Int,
    val found: Int,
    /** It searches the signed-in sources: "Finding Songs… {done} of {total}" and Cancel. */
    val searching: Boolean,
    val finished: Boolean,
    /** The playlist made; null while working, and when nothing was found (no empty playlist). */
    val playlist: Long?,
    /** The rows not found, in the file's order. */
    val missing: List<MissingSong>,
)
