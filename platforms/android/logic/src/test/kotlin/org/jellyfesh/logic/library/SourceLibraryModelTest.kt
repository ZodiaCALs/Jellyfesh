package org.jellyfesh.logic.library

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.CollectionRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ItemKind
import org.jellyfesh.logic.core.SourceItem
import org.jellyfesh.logic.core.SourceLibrary
import org.jellyfesh.logic.core.SourceLibraryEntry
import org.jellyfesh.logic.core.SourceLibraryList
import org.jellyfesh.logic.core.SourceLibraryPage
import org.jellyfesh.logic.core.SourceLibraryPart
import org.jellyfesh.logic.core.SourceLibrarySnapshot

/** The sources' likes and playlists (ADR-0024), from the SourceLibrary slice. */
class SourceLibraryModelTest {
    private val spotify = "org.jellyfesh.spotify"
    private fun entry(id: String, kind: ItemKind = ItemKind.Playlist) =
        SourceLibraryEntry(SourceItem(spotify, kind, id, "Title $id", null, null, null, null, true, null, null, emptyList()), owned = true, songsListed = true)
    private fun list(part: SourceLibraryPart, entries: List<SourceLibraryEntry>, next: String? = null, refreshed: Long? = 1_000, loading: Boolean = false, error: String? = null) =
        SourceLibraryList(part, entries, total = null, next = next, refreshedAtMs = refreshed, loading = loading, error = error)

    private val playlists = list(SourceLibraryPart.Playlists, listOf(entry("p1"), entry("p2")), next = "c-2")
    private val snapshot = SourceLibrarySnapshot(
        4,
        listOf(
            SourceLibrary(
                spotify, "Spotify", "Spotify",
                listOf(
                    list(SourceLibraryPart.LikedArtists, emptyList(), loading = true),
                    list(SourceLibraryPart.LikedSongs, listOf(entry("s1", ItemKind.Track))),
                    list(SourceLibraryPart.LikedAlbums, emptyList()),
                    playlists,
                ),
            ),
            // The M1 core lists signed-in sources with empty lists: nothing to show.
            SourceLibrary("org.jellyfesh.jellyfin", "Jellyfin", null, listOf(list(SourceLibraryPart.Playlists, emptyList()))),
        ),
    )

    @Test
    fun aListShowsOnceItHasEntriesOrSomethingToSay() {
        val likes = SourceLibraryModel.likes(snapshot)
        assertEquals(listOf("Spotify"), likes.map { it.source.name })
        // Liked Songs before Liked Artists, whatever the slice's order; empty Liked Albums is left out.
        assertEquals(listOf(SourceLibraryPart.LikedSongs, SourceLibraryPart.LikedArtists), likes[0].lists.map { it.part })
        assertEquals(listOf(SourceLibraryPart.Playlists), SourceLibraryModel.playlists(snapshot).single().lists.map { it.part })
    }

    /** ADR-0044: a source's liked songs play and shuffle whole, unless its songs play in its service. */
    @Test
    fun likedSongsPlayWholeUnlessRemote() {
        val songs = list(SourceLibraryPart.LikedSongs, listOf(entry("x", ItemKind.Track)))
        assertTrue(SourceLibraryModel.playsWhole(songs, remote = false))
        assertFalse(SourceLibraryModel.playsWhole(songs, remote = true), "a remote source's songs never join the queue")
        assertFalse(SourceLibraryModel.playsWhole(list(SourceLibraryPart.LikedSongs, emptyList()), remote = false))
        assertFalse(SourceLibraryModel.playsWhole(list(SourceLibraryPart.Playlists, listOf(entry("p"))), remote = false))
    }

    private fun likesOf(vararg lists: SourceLibraryList) =
        SourceLibraryModel.likes(SourceLibrarySnapshot(5, listOf(SourceLibrary("org.jellyfesh.netease", "NetEase Cloud Music", null, lists.toList()))))

    @Test
    fun aSourceWhoseLikesCameBackEmptyStillShowsItsName() {
        val likes = likesOf(
            list(SourceLibraryPart.LikedSongs, emptyList(), refreshed = 2_000),
            list(SourceLibraryPart.LikedAlbums, emptyList(), refreshed = 3_000),
            list(SourceLibraryPart.Playlists, listOf(entry("p1"))),
        )
        // "Nothing liked in NetEase Cloud Music yet.", updated when the last list came back.
        val section = likes.single()
        assertEquals("NetEase Cloud Music", section.source.name)
        assertEquals(emptyList(), section.lists)
        assertTrue(section.nothingLiked)
        assertEquals(3_000, section.nothingLikedAtMs)
        // A section with lists to show is not empty.
        assertFalse(SourceLibraryModel.likes(snapshot).single().nothingLiked)
    }

    @Test
    fun aSourceWhoseLikesFailedShowsWhy() {
        val section = likesOf(
            list(SourceLibraryPart.LikedSongs, emptyList(), refreshed = null, error = "NetEase didn't send your liked songs."),
            list(SourceLibraryPart.LikedAlbums, emptyList(), refreshed = 3_000),
        ).single()
        assertEquals(listOf(SourceLibraryPart.LikedSongs), section.lists.map { it.part })
        assertEquals("NetEase didn't send your liked songs.", section.lists.single().error)
        assertFalse(section.nothingLiked, "a failure is not nothing liked")
    }

    @Test
    fun likesNotBackYetSayNothing() {
        // Never asked yet: nothing is known, so nothing shows.
        assertEquals(emptyList(), likesOf(list(SourceLibraryPart.LikedSongs, emptyList(), refreshed = null)))
        // One list came back empty, another has not come back yet.
        assertEquals(
            emptyList(),
            likesOf(list(SourceLibraryPart.LikedSongs, emptyList(), refreshed = 2_000), list(SourceLibraryPart.LikedAlbums, emptyList(), refreshed = null)),
        )
        // Loading: the list shows, loading, rather than the empty line.
        val loading = likesOf(list(SourceLibraryPart.LikedSongs, emptyList(), refreshed = 2_000, loading = true)).single()
        assertEquals(listOf(SourceLibraryPart.LikedSongs), loading.lists.map { it.part })
        assertFalse(loading.nothingLiked)
        // A source that keeps no likes is not on Favourites.
        assertEquals(emptyList(), likesOf(list(SourceLibraryPart.Playlists, emptyList(), refreshed = 2_000)))
    }

    @Test
    fun theListsRefreshWhenThePageOpensOrAfterTenMinutes() {
        assertTrue(SourceLibraryModel.refreshes(null, 5_000))
        assertFalse(SourceLibraryModel.refreshes(5_000, 5_000 + SourceLibraryModel.REFRESH_AFTER_MS - 1))
        assertTrue(SourceLibraryModel.refreshes(5_000, 5_000 + SourceLibraryModel.REFRESH_AFTER_MS))
    }

    @Test
    fun showMoreAddsTheNextPageAfterTheFirst() {
        var pages = SourceLibraryPages()
        assertEquals(Command.SourceLibraryMore(spotify, SourceLibraryPart.Playlists, "c-2"), SourceLibraryModel.showMore(spotify, playlists, pages))
        pages = SourceLibraryModel.moreSent(pages, spotify, playlists, 31)
        assertTrue(SourceLibraryModel.loadingMore(pages, spotify, SourceLibraryPart.Playlists))
        assertNull(SourceLibraryModel.showMore(spotify, playlists, pages))
        pages = SourceLibraryModel.onPage(pages, SourceLibraryPage(31, spotify, SourceLibraryPart.Playlists, listOf(entry("p2"), entry("p3")), next = null, error = null))
        assertEquals(listOf("p1", "p2", "p3"), SourceLibraryModel.entries(spotify, playlists, pages).map { it.item.id })
        // No more pages.
        assertNull(SourceLibraryModel.showMore(spotify, playlists, pages))
        // A refreshed first page starts over from its own cursor.
        val refreshed = playlists.copy(refreshedAtMs = 9_000, next = "c-9")
        assertEquals(listOf("p1", "p2"), SourceLibraryModel.entries(spotify, refreshed, pages).map { it.item.id })
        assertEquals(Command.SourceLibraryMore(spotify, SourceLibraryPart.Playlists, "c-9"), SourceLibraryModel.showMore(spotify, refreshed, pages))
    }

    @Test
    fun aSourcePlaylistSavesAsAJellyfeshPlaylistAndSaysWhereItsSongsAre() {
        val followed = snapshot.copy(
            sources = listOf(snapshot.sources[0].copy(lists = listOf(playlists.copy(entries = listOf(entry("p1"), entry("p9").copy(owned = false, songsListed = false)))))),
        )
        assertTrue(SourceLibraryModel.songsOnlyInService(followed, spotify, "p9"))
        assertFalse(SourceLibraryModel.songsOnlyInService(followed, spotify, "p1"))
        // A playlist the slice does not list says nothing.
        assertFalse(SourceLibraryModel.songsOnlyInService(followed, spotify, "p404"))
        val playlist = CollectionRef.Source(spotify, "p1", ItemKind.Playlist)
        assertTrue(SourceLibraryModel.canSaveAsPlaylist(playlist))
        assertFalse(SourceLibraryModel.canSaveAsPlaylist(playlist.copy(kind = ItemKind.Album)))
        assertEquals(Command.SavePlaylistCopy(spotify, "p1", "Road Trip"), SourceLibraryModel.saveAsPlaylist(playlist, "  Road Trip "))
        assertNull(SourceLibraryModel.saveAsPlaylist(playlist, " "))
    }

    @Test
    fun aFailedOrRefusedPageSaysWhy() {
        var pages = SourceLibraryModel.moreSent(SourceLibraryPages(), spotify, playlists, 31)
        pages = SourceLibraryModel.onCommandFailed(pages, 31, "Not available in this build yet.")
        assertEquals("Not available in this build yet.", SourceLibraryModel.error(pages, spotify, SourceLibraryPart.Playlists))
        assertFalse(SourceLibraryModel.loadingMore(pages, spotify, SourceLibraryPart.Playlists))
        // It can be tried again from the same cursor.
        assertEquals(Command.SourceLibraryMore(spotify, SourceLibraryPart.Playlists, "c-2"), SourceLibraryModel.showMore(spotify, playlists, pages))
        pages = SourceLibraryModel.moreSent(pages, spotify, playlists, 32)
        assertNull(SourceLibraryModel.error(pages, spotify, SourceLibraryPart.Playlists))
        pages = SourceLibraryModel.onPage(pages, SourceLibraryPage(32, spotify, SourceLibraryPart.Playlists, emptyList(), null, "The service did not answer."))
        assertEquals("The service did not answer.", SourceLibraryModel.error(pages, spotify, SourceLibraryPart.Playlists))
    }

    @Test
    fun albumsAndArtistsAddEachSourcesLikedAlbumsAndFollowedArtists() {
        val albums = list(SourceLibraryPart.LikedAlbums, listOf(entry("al1", ItemKind.Album)))
        val artists = list(SourceLibraryPart.LikedArtists, listOf(entry("ar1", ItemKind.Artist)), refreshed = 2_000)
        val songs = list(SourceLibraryPart.LikedSongs, listOf(entry("t1", ItemKind.Track)))
        val snapshot = SourceLibrarySnapshot(
            5,
            listOf(
                SourceLibrary("org.jellyfesh.netease", "NetEase Cloud Music", null, listOf(songs, albums, artists)),
                // A source whose albums came back empty and that follows nobody is left out.
                SourceLibrary("org.jellyfesh.qq", "QQ Music", null, listOf(list(SourceLibraryPart.LikedAlbums, emptyList()))),
            ),
        )
        val onAlbums = SourceLibraryModel.likedAlbums(snapshot)
        assertEquals(listOf("NetEase Cloud Music"), onAlbums.map { it.source.name })
        assertEquals(listOf(albums), onAlbums.single().lists)
        val onArtists = SourceLibraryModel.followedArtists(snapshot)
        assertEquals(listOf(artists), onArtists.single().lists)
        // "Updated {time} ago" from when the list was cached.
        assertEquals(2_000L, onArtists.single().lists.single().refreshedAtMs)
        // A list still loading shows, to say so.
        val loading = SourceLibrarySnapshot(6, listOf(SourceLibrary("org.jellyfesh.qq", "QQ Music", null, listOf(list(SourceLibraryPart.LikedAlbums, emptyList(), loading = true)))))
        assertEquals(1, SourceLibraryModel.likedAlbums(loading).size)
    }
}
