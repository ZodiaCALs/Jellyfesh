package org.jellyfesh.android.ffi

// Conversions for the core's v0.0.10 AI Sorting types (docs/core-api.md; ADR-0030), next to
// FfiMapping. Like it, the only code that names these generated types, so a renamed field is
// fixed here.

import org.jellyfesh.android.ffi.FfiMapping.toLogic
import org.jellyfesh.android.ffi.FfiMappingV7.toLogic
import org.jellyfesh.android.ffi.FfiMappingV7.toLogicKind
import org.jellyfesh.ffi.AiSortingNeed as FAiSortingNeed
import org.jellyfesh.ffi.AiSortingSnapshot as FAiSortingSnapshot
import org.jellyfesh.ffi.Collection as FCollection
import org.jellyfesh.ffi.GroupBasis as FGroupBasis
import org.jellyfesh.ffi.GroupBy as FGroupBy
import org.jellyfesh.ffi.GroupName as FGroupName
import org.jellyfesh.ffi.Grouping as FGrouping
import org.jellyfesh.ffi.GroupingState as FGroupingState
import org.jellyfesh.ffi.TextModelStatus as FTextModelStatus
import org.jellyfesh.logic.core.AiSortingFacet
import org.jellyfesh.logic.core.AiSortingNeed
import org.jellyfesh.logic.core.AiSortingSnapshot
import org.jellyfesh.logic.core.CollectionRef
import org.jellyfesh.logic.core.GroupBasis
import org.jellyfesh.logic.core.GroupBy
import org.jellyfesh.logic.core.GroupName
import org.jellyfesh.logic.core.GroupedSong
import org.jellyfesh.logic.core.Grouping
import org.jellyfesh.logic.core.GroupingState
import org.jellyfesh.logic.core.ModelFacts
import org.jellyfesh.logic.core.SongGroup
import org.jellyfesh.logic.core.TextModelState
import org.jellyfesh.logic.core.TextModelStatus

object FfiMappingV10 {
    // ---- shell -> core ---------------------------------------------------------------------------

    fun ffi(by: GroupBy): FGroupBy = when (by) {
        GroupBy.Language -> FGroupBy.LANGUAGE
        GroupBy.Singer -> FGroupBy.SINGER
        GroupBy.Style -> FGroupBy.STYLE
        GroupBy.Mood -> FGroupBy.MOOD
    }

    fun ffi(name: GroupName): FGroupName = FGroupName(group = name.group, name = name.name)

    // ---- core -> shell ---------------------------------------------------------------------------

    fun FAiSortingSnapshot.toLogic(): AiSortingSnapshot = AiSortingSnapshot(
        version = version.toLong(),
        available = available,
        plugin = plugin,
        engine = engine,
        facets = facets.map { AiSortingFacet(it.by.toLogic(), it.need.toLogic()) },
        models = models.map { m ->
            TextModelState(
                m.id, m.name, m.bytes.toLong(), m.state.toLogic(),
                ModelFacts(
                    keptBytes = m.keptBytes.toLong(),
                    note = m.note?.toLogic(),
                    memoryBytes = m.memoryBytes.toLong(),
                    languages = m.languages.toInt(),
                    language = m.language,
                    recommended = m.recommended,
                    inUse = m.inUse,
                    next = m.next,
                ),
            )
        },
        grouping = grouping?.toLogic(),
    )

    fun FGroupBy.toLogic(): GroupBy = when (this) {
        FGroupBy.LANGUAGE -> GroupBy.Language
        FGroupBy.SINGER -> GroupBy.Singer
        FGroupBy.STYLE -> GroupBy.Style
        FGroupBy.MOOD -> GroupBy.Mood
    }

    private fun FAiSortingNeed.toLogic(): AiSortingNeed = when (this) {
        is FAiSortingNeed.Nothing -> AiSortingNeed.Nothing
        is FAiSortingNeed.Pro -> AiSortingNeed.Pro
        is FAiSortingNeed.Model -> AiSortingNeed.Model(id, name, bytes.toLong())
        is FAiSortingNeed.Unavailable -> AiSortingNeed.Unavailable(reason)
    }

    private fun FTextModelStatus.toLogic(): TextModelStatus = when (this) {
        is FTextModelStatus.NotDownloaded -> TextModelStatus.NotDownloaded
        is FTextModelStatus.Downloading -> TextModelStatus.Downloading(fraction)
        is FTextModelStatus.Ready -> TextModelStatus.Ready
        is FTextModelStatus.Failed -> TextModelStatus.Failed(message)
    }

    /** A grouping of a collection the app cannot name (none but playlists are grouped) is left out. */
    private fun FGrouping.toLogic(): Grouping? {
        val collection = collection.toGroupedLogic() ?: return null
        return Grouping(
            id = id.toLong(),
            collection = collection,
            by = by.toLogic(),
            state = when (val s = state) {
                is FGroupingState.Running -> GroupingState.Running(s.progress)
                is FGroupingState.Done -> GroupingState.Done
                is FGroupingState.Failed -> GroupingState.Failed(s.message)
                is FGroupingState.Cancelled -> GroupingState.Cancelled
            },
            canSortPlaylist = canSortPlaylist,
            canMakePlaylists = canMakePlaylists,
            groups = groups.map { group ->
                SongGroup(
                    key = group.key,
                    name = group.name,
                    songs = group.songs.map { GroupedSong(it.position.toInt(), it.track.toLogic(), it.entry, it.basis.toLogic(), it.confidence) },
                )
            },
        )
    }

    private fun FCollection.toGroupedLogic(): CollectionRef? = when (this) {
        is FCollection.Playlist -> CollectionRef.Playlist(id)
        is FCollection.Source -> CollectionRef.Source(plugin, id, itemKind.toLogicKind())
        else -> null
    }

    private fun FGroupBasis.toLogic(): GroupBasis = when (this) {
        FGroupBasis.TAG -> GroupBasis.Tag
        FGroupBasis.SOURCE -> GroupBasis.Source
        FGroupBasis.LYRICS -> GroupBasis.Lyrics
        FGroupBasis.TITLE -> GroupBasis.Title
        FGroupBasis.MODEL -> GroupBasis.Model
        FGroupBasis.ARTIST -> GroupBasis.Artist
        FGroupBasis.METADATA -> GroupBasis.Metadata
    }
}
