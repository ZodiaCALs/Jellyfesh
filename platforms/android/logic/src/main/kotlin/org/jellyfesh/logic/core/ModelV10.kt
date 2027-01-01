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

// ---- AI Sorting (ADR-0030; docs/ui.md, "AI Sorting") ---------------------------------------------

/** What a playlist is grouped by. */
enum class GroupBy { Language, Singer, Style, Mood }

/** Why a song is in its group: its tag, its source, its lyrics, its title, the model, its artist, other metadata. */
enum class GroupBasis { Tag, Source, Lyrics, Title, Model, Artist, Metadata }

data class GroupedSong(val position: Int, val track: TrackRef, val entry: Long?, val basis: GroupBasis, val confidence: Float)

/** One group: the core's [key] (a language tag, a style or mood word, a singer), its [name] where the key is no word of the app's. */
data class SongGroup(val key: String, val name: String?, val songs: List<GroupedSong>)

sealed interface GroupingState {
    data class Running(val progress: Float) : GroupingState
    data object Done : GroupingState
    data class Failed(val message: String) : GroupingState
    data object Cancelled : GroupingState
}

data class Grouping(
    val id: Long,
    val collection: CollectionRef,
    val by: GroupBy,
    val state: GroupingState,
    val canSortPlaylist: Boolean,
    val canMakePlaylists: Boolean,
    val groups: List<SongGroup>,
)

/** What grouping by one facet needs first. */
sealed interface AiSortingNeed {
    data object Nothing : AiSortingNeed
    data object Pro : AiSortingNeed
    data class Model(val id: String, val name: String, val bytes: Long) : AiSortingNeed
    data class Unavailable(val reason: String) : AiSortingNeed
}

data class AiSortingFacet(val by: GroupBy, val need: AiSortingNeed)

sealed interface TextModelStatus {
    data object NotDownloaded : TextModelStatus
    data class Downloading(val fraction: Float) : TextModelStatus
    data object Ready : TextModelStatus
    data class Failed(val message: String) : TextModelStatus
}

data class TextModelState(
    val id: String,
    val name: String,
    val bytes: Long,
    val state: TextModelStatus,
    val facts: ModelFacts = ModelFacts(),
)

/** A group's playlist name for Make a Playlist for Each Group: the app words it. */
data class GroupName(val group: String, val name: String)

/** The AiSorting slice: whether Sort… is offered, what each facet needs, the text models, the grouping. */
data class AiSortingSnapshot(
    val version: Long,
    val available: Boolean,
    val plugin: String?,
    val engine: String?,
    val facets: List<AiSortingFacet>,
    val models: List<TextModelState>,
    val grouping: Grouping?,
) {
    companion object {
        val Empty = AiSortingSnapshot(0, available = false, plugin = null, engine = null, facets = emptyList(), models = emptyList(), grouping = null)
    }
}

// ---- Radio (v0.1.0, ADR-0035; docs/ui.md, "Radio") ------------------------------------------------

/**
 * The Radio slice: songs like the person's liked songs, from the library and the sources, a few
 * queued at a time, until something else plays or Stop Radio. The core picks the songs.
 */
data class RadioSnapshot(
    val version: Long,
    /** Radio plays: the player and the queue say "Playing from Radio" and offer Stop Radio. */
    val on: Boolean,
    /** The liked songs Radio can start from; with none, "Like a few songs, then start Radio." */
    val seeds: Int,
    /** Radio is finding the next songs (asking the sources). */
    val finding: Boolean,
) {
    companion object {
        val Off = RadioSnapshot(0, on = false, seeds = 0, finding = false)
    }
}
