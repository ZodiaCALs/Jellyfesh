package org.jellyfesh.logic.library

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.AiSortingFacet
import org.jellyfesh.logic.core.AiSortingNeed
import org.jellyfesh.logic.core.AiSortingSnapshot
import org.jellyfesh.logic.core.CollectionRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.GroupBy
import org.jellyfesh.logic.core.GroupName
import org.jellyfesh.logic.core.Grouping
import org.jellyfesh.logic.core.GroupingState
import org.jellyfesh.logic.core.ItemKind
import org.jellyfesh.logic.core.SongGroup
import org.jellyfesh.logic.core.TextModelState
import org.jellyfesh.logic.core.TextModelStatus

/** AI Sorting (docs/ui.md, "AI Sorting"; ADR-0030). */
class AiSortingTest {
    private val playlist = CollectionRef.Playlist(7)
    private val model = AiSortingNeed.Model("granite", "Granite Multilingual", 70_000_000)

    private fun snapshot(grouping: Grouping? = null, available: Boolean = true, modelState: TextModelStatus = TextModelStatus.NotDownloaded) = AiSortingSnapshot(
        version = 1, available = available, plugin = "org.jellyfesh.ai-sorting", engine = null,
        facets = listOf(
            AiSortingFacet(GroupBy.Language, AiSortingNeed.Nothing),
            AiSortingFacet(GroupBy.Mood, model),
            AiSortingFacet(GroupBy.Style, AiSortingNeed.Pro),
        ),
        models = listOf(TextModelState("granite", "Granite Multilingual", 70_000_000, modelState)),
        grouping = grouping,
    )

    private fun grouping(state: GroupingState, by: GroupBy = GroupBy.Language, collection: CollectionRef = playlist) =
        Grouping(3, collection, by, state, canSortPlaylist = true, canMakePlaylists = true, groups = listOf(SongGroup("ja", null, emptyList()), SongGroup("yue", null, emptyList())))

    @Test
    fun sortIsOfferedOnJellyfeshAndSourcePlaylistsWhileAvailable() {
        assertTrue(AiSorting.offers(snapshot(), playlist))
        assertTrue(AiSorting.offers(snapshot(), CollectionRef.Source("org.example", "pl1", ItemKind.Playlist)))
        assertFalse(AiSorting.offers(snapshot(), CollectionRef.Source("org.example", "al1", ItemKind.Album)))
        assertFalse(AiSorting.offers(snapshot(), CollectionRef.Album(1)))
        assertFalse(AiSorting.offers(snapshot(available = false), playlist))
    }

    @Test
    fun choosingAGroupingGroupsAtOnceOrSaysWhatItNeedsFirst() {
        assertEquals(Command.GroupSongs(playlist, GroupBy.Language), AiSorting.group(snapshot(), playlist, GroupBy.Language))
        assertNull(AiSorting.group(snapshot(), playlist, GroupBy.Mood))
        assertTrue(AiSorting.needsPro(snapshot(), GroupBy.Style))
        assertEquals(SortStep.Model("granite", "Granite Multilingual", 70_000_000, downloading = null, failed = null), AiSorting.step(snapshot(), playlist, GroupBy.Mood))
        assertEquals(0.35f, (AiSorting.step(snapshot(modelState = TextModelStatus.Downloading(0.35f)), playlist, GroupBy.Mood) as SortStep.Model).downloading)
        assertEquals(SortStep.Choose, AiSorting.step(snapshot(), playlist, null))
        // Nothing needed (the model downloaded): the sheet groups; Pro opens the Pro sheet instead.
        assertEquals(SortStep.Ready, AiSorting.step(snapshot(), playlist, GroupBy.Language))
        assertEquals(SortStep.Choose, AiSorting.step(snapshot(), playlist, GroupBy.Style))
    }

    @Test
    fun theGroupingShowsItsProgressItsFailureOrItsGroups() {
        assertEquals(0.42f, (AiSorting.step(snapshot(grouping(GroupingState.Running(0.42f))), playlist, GroupBy.Language) as SortStep.Running).progress)
        assertEquals(SortStep.Failed("no lyrics"), AiSorting.step(snapshot(grouping(GroupingState.Failed("no lyrics"))), playlist, GroupBy.Language))
        assertTrue(AiSorting.step(snapshot(grouping(GroupingState.Done)), playlist, GroupBy.Language) is SortStep.Done)
        assertEquals(SortStep.Choose, AiSorting.step(snapshot(grouping(GroupingState.Cancelled)), playlist, GroupBy.Language))
        // Another playlist's grouping is not this one's.
        val other = grouping(GroupingState.Done, collection = CollectionRef.Playlist(8))
        assertEquals(SortStep.Ready, AiSorting.step(snapshot(other), playlist, GroupBy.Language))
    }

    @Test
    fun groupsAreWordedByTheApp() {
        assertEquals(GroupWord.Known(KnownGroup.Cantonese), AiSorting.word(GroupBy.Language, SongGroup("yue", null, emptyList())))
        assertEquals(GroupWord.Language("ja"), AiSorting.word(GroupBy.Language, SongGroup("ja", null, emptyList())))
        assertEquals(GroupWord.Known(KnownGroup.UnknownLanguage), AiSorting.word(GroupBy.Language, SongGroup("und", null, emptyList())))
        assertEquals(GroupWord.Known(KnownGroup.UnknownSinger), AiSorting.word(GroupBy.Singer, SongGroup("", null, emptyList())))
        assertEquals(GroupWord.Name("Faye Wong"), AiSorting.word(GroupBy.Singer, SongGroup("faye wong", "Faye Wong", emptyList())))
        assertEquals(GroupWord.Known(KnownGroup.RnbSoul), AiSorting.word(GroupBy.Style, SongGroup("rnb", null, emptyList())))
        assertEquals(GroupWord.Name("City Pop"), AiSorting.word(GroupBy.Style, SongGroup("tag:city pop", "City Pop", emptyList())))
        assertEquals(GroupWord.Known(KnownGroup.UnknownStyle), AiSorting.word(GroupBy.Style, SongGroup("und", null, emptyList())))
        assertEquals(GroupWord.Known(KnownGroup.NoLyrics), AiSorting.word(GroupBy.Mood, SongGroup("no-lyrics", null, emptyList())))
        assertEquals(GroupWord.Known(KnownGroup.Instrumental), AiSorting.word(GroupBy.Mood, SongGroup("zxx", null, emptyList())))
        // Songs whose source keeps them out of AI, for every grouping (ADR-0035).
        for (by in GroupBy.entries) {
            assertEquals(GroupWord.NotSorted("Spotify"), AiSorting.word(by, SongGroup("not-sorted", "Spotify", emptyList())))
        }
    }

    @Test
    fun aPlaylistForEachGroupAndSortPlaylist() {
        val done = grouping(GroupingState.Done)
        assertEquals(
            listOf(GroupName("ja", "Mix – Japanese"), GroupName("yue", "Mix – Cantonese")),
            AiSorting.groupNames(done, "Mix") { if (it.key == "ja") "Japanese" else "Cantonese" },
        )
        assertEquals(Command.SortPlaylistByGroups(7), AiSorting.sortPlaylist(done))
        // A source playlist offers no Sort Playlist.
        assertNull(AiSorting.sortPlaylist(grouping(GroupingState.Done, collection = CollectionRef.Source("org.example", "pl1", ItemKind.Playlist))))
    }
}
