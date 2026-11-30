package org.jellyfesh.logic.nav

import org.jellyfesh.logic.core.ItemKind
import org.jellyfesh.logic.core.SourceItem
import org.jellyfesh.logic.core.TrackRef

/** Where focus goes on coming back to a page. */
sealed interface FocusReturn {
    /** The card or row known by [key]. */
    data class Item(val key: String) : FocusReturn

    /** The page's title. */
    data object Title : FocusReturn
}

/** What a page notes as one of its cards or rows opens another page: that card or row and the one after it. */
data class FocusNote(val key: String, val next: String?)

/**
 * Back to a gallery (docs/ui.md, "Rows, glass and Misty 1.2", PRI-06): going back from an album,
 * artist or playlist page focuses the card or row that opened it and brings it into view; if it is
 * gone, the next one; else the page's title. Cards and rows are known by the page they open
 * ([keyOf]), so a page opened another way (Go to Album, a link) still finds its card. The app says
 * what the page shows; this decides.
 */
object ReturnFocus {
    /** The key of the card or row that opens [screen]; null for pages no card or row opens. */
    fun keyOf(screen: Screen): String? = when (screen) {
        is Screen.Album -> album(screen.id)
        is Screen.Artist -> artist(screen.id)
        is Screen.Playlist -> playlist(screen.id)
        is Screen.SourceBrowse -> screen.node?.let { source(screen.pluginId, it) }
        is Screen.Discover -> "discover:${screen.pluginId}"
        else -> null
    }

    fun album(id: Long): String = "album:$id"

    fun artist(id: Long): String = "artist:$id"

    fun playlist(id: Long): String = "playlist:$id"

    fun source(plugin: String, id: String): String = "source:$plugin:$id"

    /** A song row's key: what Back focuses after a page opened from its menu or its names. */
    fun song(track: TrackRef): String = when (track) {
        is TrackRef.Library -> "song:${track.id}"
        is TrackRef.File -> "file:${track.path}"
        is TrackRef.Source -> "song:${track.track.plugin}:${track.track.id}"
    }

    /** A source item's key: its song's for a song, else the key of the page it opens. */
    fun item(item: SourceItem): String =
        item.track?.takeIf { item.kind == ItemKind.Track }?.let(::song) ?: source(item.source, item.id)

    /**
     * What a page notes as it opens [opened]: the card or row that opens it among [shown] (the
     * page's cards and rows in reading order), else the one in use ([inUse]: last pressed or
     * focused), with the one after it. Null when neither is on the page.
     */
    fun note(opened: Screen, shown: List<String>, inUse: String?): FocusNote? {
        val key = keyOf(opened)?.takeIf { it in shown } ?: inUse?.takeIf { it in shown } ?: return null
        return FocusNote(key, shown.getOrNull(shown.indexOf(key) + 1))
    }

    /** Where focus goes on coming back to a page that noted [note] and now shows [shown]. */
    fun target(note: FocusNote?, shown: Collection<String>): FocusReturn = when {
        note == null -> FocusReturn.Title
        note.key in shown -> FocusReturn.Item(note.key)
        note.next != null && note.next in shown -> FocusReturn.Item(note.next)
        else -> FocusReturn.Title
    }

    /**
     * The page [state] goes back to from [previous], with the page left behind: a pop of the same
     * tab's stack. Null for any other move (another tab, a new page, Now Playing).
     */
    fun returnedTo(previous: NavState, state: NavState): Pair<Screen, Screen>? {
        if (previous.tab != state.tab || previous.nowPlayingOpen != state.nowPlayingOpen) return null
        val before = previous.stack
        val now = state.stack
        if (now.size >= before.size || before.subList(0, now.size) != now) return null
        return now.last() to before[now.size]
    }

    /** Cards and rows in reading order: top to bottom, then start to end ([x] already mirrored right to left). */
    fun readingOrder(items: List<Placed>): List<String> =
        items.sortedWith(compareBy<Placed> { it.y }.thenBy { it.x }).map { it.key }

    /** A card or row where it lies on the page. */
    data class Placed(val key: String, val x: Float, val y: Float)
}

