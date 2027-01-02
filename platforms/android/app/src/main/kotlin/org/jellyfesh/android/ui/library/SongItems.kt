package org.jellyfesh.android.ui.library

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Modifier
import org.jellyfesh.android.images.ArtKey
import org.jellyfesh.android.ui.actions.TrackActions
import org.jellyfesh.android.ui.actions.TrackTarget
import org.jellyfesh.android.ui.actions.rememberHeart
import org.jellyfesh.android.ui.actions.rememberNames
import org.jellyfesh.android.ui.components.TrackRow
import org.jellyfesh.logic.core.CoreClient
import org.jellyfesh.logic.core.Track
import org.jellyfesh.logic.core.TrackQuery
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.format.Labels
import org.jellyfesh.logic.nav.ReturnFocus
import org.jellyfesh.logic.core.TrackRow as SongRow

/**
 * A song of a long list as its row shows it. It is made where the page is read, off the main thread and once, and is the
 * same for as long as the row is there: scrolling works out nothing of it, and asks the core nothing.
 */
@Immutable
internal class SongItem(
    val target: TrackTarget,
    val art: ArtKey?,
    val durationMs: Long?,
    val favorite: Boolean,
    val missing: Boolean = false,
) {
    val track: TrackRef get() = target.track
    val returnKey: String = ReturnFocus.song(target.track)

    companion object {
        /** A song of the library, and whether it is a favourite. */
        fun of(track: Track, favorite: Boolean): SongItem = SongItem(
            TrackTarget(TrackRef.Library(track.id), track.title, Labels.artistAlbum(track.artist, track.album), track.albumId, track.album, artist = track.artist),
            ArtKey.ofHash(track.artworkHash),
            track.durationMs,
            favorite,
        )

        /** A song of Favourites or a playlist, which may be a source's. */
        fun of(row: SongRow, favorite: Boolean = row.favorite): SongItem = SongItem(
            TrackTarget.ofRow(row, Labels.artistAlbum(row.artist, row.album), favorite),
            ArtKey.ofHash(row.artworkHash) ?: ArtKey.of(row.artwork),
            row.durationMs,
            favorite,
            row.missing,
        )

        /** A page of the library's songs, their hearts asked for together. */
        fun page(core: CoreClient, query: TrackQuery): List<SongItem> {
            val tracks = core.tracks(query)
            val hearts = core.favoritesAmong(tracks.map { TrackRef.Library(it.id) })
            return tracks.mapIndexed { i, track -> of(track, hearts.getOrElse(i) { false }) }
        }
    }
}

/** The row of [song], with its heart, its names and its menu. */
@Composable
internal fun SongItemRow(song: SongItem, actions: TrackActions, playing: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val target = song.target
    TrackRow(
        modifier = modifier,
        title = target.title,
        subtitle = target.subtitle,
        art = song.art,
        durationMs = song.durationMs,
        playing = playing,
        missing = song.missing,
        downloaded = target.downloaded,
        onClick = onClick,
        onMore = { actions.showFor(target) },
        heart = rememberHeart(target.track, known = song.favorite),
        returnKey = song.returnKey,
        names = rememberNames(actions, target),
    )
}
