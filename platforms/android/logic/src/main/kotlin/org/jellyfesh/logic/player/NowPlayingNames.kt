package org.jellyfesh.logic.player

import org.jellyfesh.logic.core.ArtistLink
import org.jellyfesh.logic.core.AuxKind
import org.jellyfesh.logic.core.ItemKind
import org.jellyfesh.logic.core.ItemRef
import org.jellyfesh.logic.core.LyricDoc
import org.jellyfesh.logic.library.GoTo
import org.jellyfesh.logic.state.CoreState

/** A name under Now Playing's title (ADR-0038 §3): its text, and the page it opens (null: plain text). */
data class NamePart(val text: String, val goTo: GoTo?)

/** The names under the title: the artist line in pieces, then the album. */
data class PlayingNames(val artists: List<NamePart>, val album: NamePart?)

/**
 * Now Playing's names and buttons (ADR-0038): the artist line in pieces and the album, each a link
 * to the page the core says it opens (the library's, or the song's source's when its plugin gave
 * the ids; plain text otherwise), and when Show Translations shows.
 */
object NowPlayingNames {
    /** The page an `ItemRef` from the core's `artists` or `album_page` opens, titled [title]. */
    fun place(page: ItemRef, title: String): GoTo? = when (page) {
        is ItemRef.Artist -> GoTo.LibraryArtistPage(page.id, title)
        is ItemRef.Album -> GoTo.LibraryAlbum(page.id, title)
        is ItemRef.Source -> if (page.kind == ItemKind.Artist || page.kind == ItemKind.Album) GoTo.SourcePage(page.plugin, page.id, page.kind, title) else null
        is ItemRef.Track, is ItemRef.File -> null
    }

    /** The names for [artists] and the [album] with its [albumPage]. */
    fun names(artists: List<ArtistLink>, album: String?, albumPage: ItemRef?): PlayingNames = PlayingNames(
        artists = artists.map { NamePart(it.text, it.page?.let { page -> place(page, it.text) }) },
        album = album?.takeIf { it.isNotBlank() }?.let { NamePart(it, albumPage?.let { page -> place(page, it) }) },
    )

    /** The names of what plays: the remote session's track while one runs, else the engine's. */
    fun of(state: CoreState): PlayingNames? {
        val remote = state.remote
        if (remote.isActive) {
            val item = remote.item ?: return null
            return names(remote.artists, item.album, remote.albumPage)
        }
        val now = state.nowPlaying ?: return null
        return names(now.artists, now.album, now.albumPage)
    }

    /** Show Translations shows while the lyrics have a translation track with a line (ADR-0038 §2). */
    fun hasTranslation(doc: LyricDoc?): Boolean = doc?.tracks?.any { it.kind == AuxKind.Translation && it.lines.isNotEmpty() } == true
}
