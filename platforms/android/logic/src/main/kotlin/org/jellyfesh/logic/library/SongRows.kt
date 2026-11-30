package org.jellyfesh.logic.library

import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.format.Labels
import org.jellyfesh.logic.nav.Layout

/** What a song row shows besides its artwork, its title, the heart and More. */
data class SongRowLayout(
    /** The album in a column of its own; else it follows the artist under the title. */
    val albumColumn: Boolean,
    /** The length column. */
    val length: Boolean,
    /** The artist and the album open their pages when chosen. */
    val links: Boolean,
)

/**
 * Song rows (docs/ui.md, "Rows, glass and Misty 1.2", v0.0.10). The columns: the artwork (or the
 * number), the title over the artist, the album, the heart, the length and More. The heart shows on
 * every song row, the playing row included. Phones (windows up to 760 dp) leave out the length and
 * the links, as More holds Go to Album and Go to Artist; touch screens of any width (nothing that
 * can hover) leave out the links too. The app says how wide the row and the window are and what the
 * person points with; this decides.
 */
object SongRows {
    /** The narrowest row that gives the album a column of its own. */
    const val ALBUM_COLUMN_MIN_DP = 720f

    /** How the title and the album share the width they split (1.4 parts to 1). */
    const val TITLE_WEIGHT = 1.4f
    const val ALBUM_WEIGHT = 1f

    /**
     * The trailing columns keep fixed widths so they line up down the list: the heart (the web's
     * 32 px glyph button, in Android's 48 dp touch target, PLT-09), the length (48 dp, tabular
     * figures, end-aligned) and More, each [TRAILING_GAP_DP] apart.
     */
    const val HEART_DP = 48f
    const val LENGTH_DP = 48f
    const val TRAILING_GAP_DP = 4f

    /**
     * What a row [rowWidthDp] wide shows in a window [windowWidthDp] wide: the album's own column
     * from 720 dp of row width when the row shows an album ([hasAlbum]: an album's own page leaves
     * it out); the length except on phones; the links except on phones and where nothing can hover
     * ([canHover]).
     */
    fun layout(rowWidthDp: Float, windowWidthDp: Float, canHover: Boolean, hasAlbum: Boolean): SongRowLayout {
        val phone = !Layout.usesSidebar(windowWidthDp)
        return SongRowLayout(
            albumColumn = !phone && hasAlbum && rowWidthDp >= ALBUM_COLUMN_MIN_DP,
            length = !phone,
            links = !phone && canHover,
        )
    }

    /** The line under the title: "Artist · Album", or the artist alone while the album has its own column. */
    fun secondLine(artist: String?, album: String?, albumColumn: Boolean): String? =
        Labels.artistAlbum(artist, album.takeUnless { albumColumn })

    /**
     * What the heart sends: Add to Favourites or Remove from Favourites, in Jellyfesh's favourites,
     * as the song menu does. A source's likes stay read-only: the heart never touches them.
     */
    fun toggle(track: TrackRef, favourite: Boolean): Command = Command.SetFavorite(track, !favourite)
}
