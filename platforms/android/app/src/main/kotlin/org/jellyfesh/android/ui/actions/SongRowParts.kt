package org.jellyfesh.android.ui.actions

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import org.jellyfesh.android.QueryResult
import org.jellyfesh.android.ui.LocalLibraryRevision
import org.jellyfesh.android.ui.components.RowHeart
import org.jellyfesh.android.ui.components.RowNames
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.data.rememberQuery
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.library.SongRows

/**
 * A song's heart (docs/ui.md, v0.0.10): the row's own word on whether it is a favourite when it
 * has one ([known]), else the core's, read again whenever the library changes. Choosing it sends
 * Add to Favourites or Remove from Favourites; the core's LibraryChanged brings the new state.
 */
@Composable
fun rememberHeart(track: TrackRef, known: Boolean? = null): RowHeart {
    val graph = LocalGraph.current
    val on = known ?: coreFavourite(track)
    return remember(track, on, graph) { RowHeart(on) { graph.send(SongRows.toggle(track, on)) } }
}

@Composable
private fun coreFavourite(track: TrackRef): Boolean {
    val answer by rememberQuery(track, LocalLibraryRevision.current) { it.isFavorite(track) }
    return (answer as? QueryResult.Ok)?.value ?: false
}

/**
 * A song row's names (v0.0.10): its artist and, unless the row is on the album's own page
 * ([showAlbum] false), its album, each opening the page Go to Artist and Go to Album open, and a
 * [note] after them.
 */
@Composable
fun rememberNames(actions: TrackActions, target: TrackTarget, showAlbum: Boolean = true, note: String? = null): RowNames =
    remember(actions, target, showAlbum, note) {
        RowNames(
            artist = target.artist,
            album = target.albumTitle.takeIf { showAlbum },
            toArtist = actions.goToArtistOf(target),
            toAlbum = if (showAlbum) actions.goToAlbumOf(target) else null,
            note = note,
        )
    }
