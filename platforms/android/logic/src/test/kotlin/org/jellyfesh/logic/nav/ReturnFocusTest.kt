package org.jellyfesh.logic.nav

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import org.jellyfesh.logic.core.ItemKind
import org.jellyfesh.logic.core.SourceItem
import org.jellyfesh.logic.core.SourceTrack
import org.jellyfesh.logic.core.TrackRef

/** Back to a gallery (docs/ui.md, PRI-06). */
class ReturnFocusTest {
    private val album = Screen.Album(5, "Somewhere")

    @Test
    fun cardsAreKnownByThePageTheyOpen() {
        assertEquals("album:5", ReturnFocus.keyOf(album))
        assertEquals("artist:2", ReturnFocus.keyOf(Screen.Artist(2, "Someone")))
        assertEquals("playlist:9", ReturnFocus.keyOf(Screen.Playlist(9, "Mix")))
        assertEquals("source:org.example:al1", ReturnFocus.keyOf(Screen.SourceBrowse("org.example", "al1", "Album")))
        // A source's root and the library's places have no card of their own.
        assertNull(ReturnFocus.keyOf(Screen.SourceBrowse("org.example", null, "Example")))
        assertNull(ReturnFocus.keyOf(Screen.Home))
    }

    @Test
    fun backFocusesTheCardThatOpenedThePageElseTheNextElseTheTitle() {
        val shown = listOf("album:4", "album:5", "album:6")
        val note = ReturnFocus.note(album, shown, inUse = null)
        assertEquals(FocusNote("album:5", "album:6"), note)
        assertEquals(FocusReturn.Item("album:5"), ReturnFocus.target(note, shown))
        // It is gone (the album left the library): the next one.
        assertEquals(FocusReturn.Item("album:6"), ReturnFocus.target(note, listOf("album:4", "album:6")))
        // Neither is there: the page's title.
        assertEquals(FocusReturn.Title, ReturnFocus.target(note, listOf("album:4")))
        assertEquals(FocusReturn.Title, ReturnFocus.target(null, shown))
    }

    @Test
    fun aPageOpenedAnotherWayNotesTheRowInUse() {
        // Go to Album from a song row's menu: the album has no card here, the song row was in use.
        val shown = listOf("song:1", "song:2", "song:3")
        assertEquals(FocusNote("song:2", "song:3"), ReturnFocus.note(album, shown, inUse = "song:2"))
        assertEquals(FocusNote("song:3", null), ReturnFocus.note(album, shown, inUse = "song:3"))
        // The opener's own card wins over the one in use.
        assertEquals(FocusNote("album:5", null), ReturnFocus.note(album, listOf("song:1", "album:5"), inUse = "song:1"))
        assertNull(ReturnFocus.note(album, shown, inUse = null))
        assertNull(ReturnFocus.note(album, shown, inUse = "song:9"))
    }

    @Test
    fun onlyAPopOfTheSameTabIsAReturn() {
        val gallery = Navigator.openLibrary(NavState(), LibrarySection.Albums)
        val opened = Navigator.push(gallery, album)
        assertEquals(Screen.Library(LibrarySection.Albums) to album, ReturnFocus.returnedTo(opened, Navigator.back(opened)!!))
        // Opening a page, switching tabs and closing Now Playing are no returns.
        assertNull(ReturnFocus.returnedTo(gallery, opened))
        assertNull(ReturnFocus.returnedTo(opened, Navigator.select(opened, Tab.Home)))
        val playing = Navigator.openNowPlaying(gallery)
        assertNull(ReturnFocus.returnedTo(playing, Navigator.back(playing)!!))
    }

    @Test
    fun cardsAreReadTopToBottomThenAcross() {
        val placed = listOf(
            ReturnFocus.Placed("b", x = 200f, y = 0f),
            ReturnFocus.Placed("c", x = 0f, y = 300f),
            ReturnFocus.Placed("a", x = 0f, y = 0f),
        )
        assertEquals(listOf("a", "b", "c"), ReturnFocus.readingOrder(placed))
    }

    @Test
    fun songRowsAndSourceItemsHaveKeysOfTheirOwn() {
        assertEquals("song:7", ReturnFocus.song(TrackRef.Library(7)))
        assertEquals("file:/music/a.flac", ReturnFocus.song(TrackRef.File("/music/a.flac")))
        val song = SourceTrack("org.example", "t1", "Song")
        assertEquals("song:org.example:t1", ReturnFocus.song(TrackRef.Source(song)))
        fun item(kind: ItemKind, track: TrackRef?) = SourceItem("org.example", kind, "x1", "Title", null, null, null, null, true, null, track, emptyList())
        // A source's album is known by the page it opens; its song by the song.
        assertEquals("source:org.example:x1", ReturnFocus.item(item(ItemKind.Album, null)))
        assertEquals(ReturnFocus.keyOf(Screen.SourceBrowse("org.example", "x1", "Title")), ReturnFocus.item(item(ItemKind.Album, null)))
        assertEquals("song:org.example:t1", ReturnFocus.item(item(ItemKind.Track, TrackRef.Source(song))))
    }
}
