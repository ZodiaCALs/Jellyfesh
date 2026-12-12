package org.jellyfesh.logic.library

import org.jellyfesh.logic.core.AiSortingNeed
import org.jellyfesh.logic.core.AiSortingSnapshot
import org.jellyfesh.logic.core.CollectionRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.GroupBy
import org.jellyfesh.logic.core.GroupName
import org.jellyfesh.logic.core.Grouping
import org.jellyfesh.logic.core.ItemKind
import org.jellyfesh.logic.core.SongGroup
import org.jellyfesh.logic.core.TextModelState

/** How the app words a group (docs/ui.md, "AI Sorting"). */
sealed interface GroupWord {
    /** One of the app's own words. */
    data class Known(val word: KnownGroup) : GroupWord

    /** A language, by the platform's name for its BCP 47 tag. */
    data class Language(val tag: String) : GroupWord

    /** A name the core gives (a singer, a style tag). */
    data class Name(val text: String) : GroupWord

    /**
     * Songs whose sources ([sources], their names) keep them out of AI (ADR-0035): "Not Sorted",
     * and "{name} doesn't allow its songs to be used with AI."
     */
    data class NotSorted(val sources: String) : GroupWord
}

enum class KnownGroup {
    Cantonese, Instrumental, UnknownLanguage, UnknownSinger, UnknownStyle,
    Pop, Rock, Metal, HipHop, RnbSoul, Electronic, Jazz, Blues, Classical, Folk, Country, Latin, Reggae, Soundtrack, World, EasyListening,
    Calm, Upbeat, Sad, Romantic, Unclear, NoLyrics,
}

/** What the Sort sheet shows for the chosen grouping. */
sealed interface SortStep {
    /** Group By, waiting for a choice. */
    data object Choose : SortStep

    /** The grouping needs the text model: Download, or its progress with Cancel. */
    data class Model(val id: String, val name: String, val bytes: Long, val downloading: Float?, val failed: String?) : SortStep

    /** It cannot group now, and says why. */
    data class Unavailable(val reason: String) : SortStep

    /** Nothing is needed first: the sheet asks the core to group (GroupSongs). */
    data object Ready : SortStep

    /** "Sorting… 42%" with Cancel; groups may show already. */
    data class Running(val progress: Float, val grouping: Grouping) : SortStep

    /** "Couldn't sort: {message}" with Try Again. */
    data class Failed(val message: String) : SortStep

    /** The groups, with Sort Playlist and Make a Playlist for Each Group where they apply. */
    data class Done(val grouping: Grouping) : SortStep
}

/**
 * AI Sorting (docs/ui.md, "AI Sorting"; ADR-0030): Sort… in the More menu of a Jellyfesh playlist
 * and of a source playlist while the core offers it; its sheet groups the playlist by language,
 * singer, style or mood, downloads the text model the first time a grouping needs it, shows the
 * groups, sorts a Jellyfesh playlist by them or makes a playlist for each. The core groups and
 * keeps the results; the app words the groups.
 */
object AiSorting {
    /** Sort… for this collection: Jellyfesh playlists and source playlists, while AI Sorting is available. */
    fun offers(snapshot: AiSortingSnapshot, collection: CollectionRef): Boolean = snapshot.available && when (collection) {
        is CollectionRef.Playlist -> true
        is CollectionRef.Source -> collection.kind == ItemKind.Playlist
        else -> false
    }

    /** What grouping by [by] needs first; Nothing when the core does not say. */
    fun need(snapshot: AiSortingSnapshot, by: GroupBy): AiSortingNeed =
        snapshot.facets.firstOrNull { it.by == by }?.need ?: AiSortingNeed.Nothing

    /** Choosing [by] needs Jellyfesh Pro first: the Pro sheet opens instead. */
    fun needsPro(snapshot: AiSortingSnapshot, by: GroupBy): Boolean = need(snapshot, by) == AiSortingNeed.Pro

    /** Choosing [by]: group now, when nothing is needed first. */
    fun group(snapshot: AiSortingSnapshot, collection: CollectionRef, by: GroupBy): Command? =
        if (need(snapshot, by) == AiSortingNeed.Nothing) Command.GroupSongs(collection, by) else null

    /** The grouping of this collection, if the core's current one is it. */
    fun grouping(snapshot: AiSortingSnapshot, collection: CollectionRef): Grouping? = snapshot.grouping?.takeIf { it.collection == collection }

    /** What the sheet shows once [by] is chosen for [collection] (null [by]: Group By alone). */
    fun step(snapshot: AiSortingSnapshot, collection: CollectionRef, by: GroupBy?): SortStep {
        by ?: return SortStep.Choose
        grouping(snapshot, collection)?.takeIf { it.by == by }?.let { grouping ->
            return when (val state = grouping.state) {
                is org.jellyfesh.logic.core.GroupingState.Running -> SortStep.Running(state.progress.coerceIn(0f, 1f), grouping)
                org.jellyfesh.logic.core.GroupingState.Done -> SortStep.Done(grouping)
                is org.jellyfesh.logic.core.GroupingState.Failed -> SortStep.Failed(state.message)
                org.jellyfesh.logic.core.GroupingState.Cancelled -> SortStep.Choose
            }
        }
        return when (val need = need(snapshot, by)) {
            is AiSortingNeed.Model -> {
                val model = snapshot.models.firstOrNull { it.id == need.id }
                SortStep.Model(need.id, need.name, need.bytes, downloading(model), failed(model))
            }
            is AiSortingNeed.Unavailable -> SortStep.Unavailable(need.reason)
            AiSortingNeed.Nothing -> SortStep.Ready
            AiSortingNeed.Pro -> SortStep.Choose
        }
    }

    private fun downloading(model: TextModelState?): Float? =
        (model?.state as? org.jellyfesh.logic.core.TextModelStatus.Downloading)?.fraction?.coerceIn(0f, 1f)

    private fun failed(model: TextModelState?): String? =
        (model?.state as? org.jellyfesh.logic.core.TextModelStatus.Failed)?.message

    /** A group's word: languages by the platform's name for their tag, styles and moods in the app's words, singers by name. */
    /** The group of songs whose source keeps them out of AI, for any grouping (ADR-0035). */
    const val NOT_SORTED = "not-sorted"

    fun word(by: GroupBy, group: SongGroup): GroupWord = if (group.key == NOT_SORTED) {
        GroupWord.NotSorted(group.name?.takeIf { it.isNotBlank() } ?: "")
    } else {
        known(by, group)
    }

    private fun known(by: GroupBy, group: SongGroup): GroupWord = when (by) {
        GroupBy.Language -> when (group.key) {
            "yue" -> GroupWord.Known(KnownGroup.Cantonese)
            "zxx" -> GroupWord.Known(KnownGroup.Instrumental)
            "und", "" -> GroupWord.Known(KnownGroup.UnknownLanguage)
            else -> GroupWord.Language(group.key)
        }
        GroupBy.Singer ->
            if (group.key.isEmpty()) GroupWord.Known(KnownGroup.UnknownSinger) else GroupWord.Name(group.name?.takeIf { it.isNotBlank() } ?: group.key)
        GroupBy.Style -> STYLES[group.key]?.let { GroupWord.Known(it) } ?: when {
            group.key == "und" || group.key.isEmpty() -> GroupWord.Known(KnownGroup.UnknownStyle)
            else -> GroupWord.Name(group.name?.takeIf { it.isNotBlank() } ?: group.key.removePrefix("tag:"))
        }
        GroupBy.Mood -> MOODS[group.key]?.let { GroupWord.Known(it) } ?: GroupWord.Name(group.name ?: group.key)
    }

    /** Make a Playlist for Each Group: "{playlist} – {group}" for each group, worded by [worded]. */
    fun groupNames(grouping: Grouping, playlist: String, worded: (SongGroup) -> String): List<GroupName> =
        grouping.groups.map { GroupName(it.key, "$playlist – ${worded(it)}") }

    /** Sort Playlist: a Jellyfesh playlist's songs in group order, where the core allows it. */
    fun sortPlaylist(grouping: Grouping): Command? =
        (grouping.collection as? CollectionRef.Playlist)?.takeIf { grouping.canSortPlaylist }?.let { Command.SortPlaylistByGroups(it.id) }

    private val STYLES = mapOf(
        "pop" to KnownGroup.Pop,
        "rock" to KnownGroup.Rock,
        "metal" to KnownGroup.Metal,
        "hip-hop" to KnownGroup.HipHop,
        "rnb" to KnownGroup.RnbSoul,
        "electronic" to KnownGroup.Electronic,
        "jazz" to KnownGroup.Jazz,
        "blues" to KnownGroup.Blues,
        "classical" to KnownGroup.Classical,
        "folk" to KnownGroup.Folk,
        "country" to KnownGroup.Country,
        "latin" to KnownGroup.Latin,
        "reggae" to KnownGroup.Reggae,
        "soundtrack" to KnownGroup.Soundtrack,
        "world" to KnownGroup.World,
        "easy-listening" to KnownGroup.EasyListening,
    )

    private val MOODS = mapOf(
        "calm" to KnownGroup.Calm,
        "upbeat" to KnownGroup.Upbeat,
        "sad" to KnownGroup.Sad,
        "romantic" to KnownGroup.Romantic,
        "unclear" to KnownGroup.Unclear,
        "zxx" to KnownGroup.Instrumental,
        "no-lyrics" to KnownGroup.NoLyrics,
    )
}
