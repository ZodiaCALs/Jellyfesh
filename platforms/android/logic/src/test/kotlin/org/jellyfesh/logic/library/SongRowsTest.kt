package org.jellyfesh.logic.library

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.SourceTrack
import org.jellyfesh.logic.core.TrackRef

/** Song rows (docs/ui.md, "Rows, glass and Misty 1.2", v0.0.10). */
class SongRowsTest {
    @Test
    fun theAlbumHasAColumnOfItsOwnFrom720DpOfRowWidth() {
        assertTrue(SongRows.layout(rowWidthDp = 720f, windowWidthDp = 1200f, canHover = true, hasAlbum = true).albumColumn)
        assertFalse(SongRows.layout(rowWidthDp = 719f, windowWidthDp = 1200f, canHover = true, hasAlbum = true).albumColumn)
        // An album's own page leaves the album out of its rows.
        assertFalse(SongRows.layout(rowWidthDp = 900f, windowWidthDp = 1200f, canHover = true, hasAlbum = false).albumColumn)
        // Narrower, the line under the title reads "Artist · Album"; with the column, the artist alone.
        assertEquals("Someone · Somewhere", SongRows.secondLine("Someone", "Somewhere", albumColumn = false))
        assertEquals("Someone", SongRows.secondLine("Someone", "Somewhere", albumColumn = true))
        assertEquals("Somewhere", SongRows.secondLine(null, "Somewhere", albumColumn = false))
        assertEquals(null, SongRows.secondLine(null, "Somewhere", albumColumn = true))
    }

    @Test
    fun phonesShowTheHeartAndMoreWithoutTheLengthOrLinks() {
        val phone = SongRows.layout(rowWidthDp = 728f, windowWidthDp = 760f, canHover = true, hasAlbum = true)
        assertEquals(SongRowLayout(albumColumn = false, length = false, links = false), phone)
        val tablet = SongRows.layout(rowWidthDp = 600f, windowWidthDp = 761f, canHover = true, hasAlbum = true)
        assertEquals(SongRowLayout(albumColumn = false, length = true, links = true), tablet)
    }

    @Test
    fun touchScreensOfAnyWidthLeaveTheNamesAsText() {
        val touch = SongRows.layout(rowWidthDp = 1000f, windowWidthDp = 1280f, canHover = false, hasAlbum = true)
        assertEquals(SongRowLayout(albumColumn = true, length = true, links = false), touch)
    }

    @Test
    fun theTrailingColumnsKeepFixedWidths() {
        // The length 48 dp, the heart its touch target, 4 dp apart, so they line up down the list.
        assertEquals(48f, SongRows.LENGTH_DP)
        assertEquals(48f, SongRows.HEART_DP)
        assertEquals(4f, SongRows.TRAILING_GAP_DP)
        assertEquals(1.4f, SongRows.TITLE_WEIGHT / SongRows.ALBUM_WEIGHT)
    }

    @Test
    fun theHeartTogglesJellyfeshsFavouritesAsTheSongMenuDoes() {
        val song = TrackRef.Library(7)
        assertEquals(Command.SetFavorite(song, true), SongRows.toggle(song, favourite = false))
        assertEquals(Command.SetFavorite(song, false), SongRows.toggle(song, favourite = true))
        // A source's song goes into Jellyfesh's favourites too; the source's likes stay its own.
        val source = TrackRef.Source(SourceTrack("org.example.music", "t9", "Song"))
        assertEquals(Command.SetFavorite(source, true), SongRows.toggle(source, favourite = false))
    }
}
