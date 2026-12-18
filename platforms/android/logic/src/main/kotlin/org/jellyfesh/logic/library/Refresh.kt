package org.jellyfesh.logic.library

import org.jellyfesh.logic.core.CollectionLoadingUpdate
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.RefreshPage
import org.jellyfesh.logic.nav.LibrarySection

/**
 * A page's Refresh (ADR-0044): the Refresh command in flight, until the core says it ended
 * ([CoreEvent.Refreshed]) or refused it. Pull to refresh and the Refresh menu item start it.
 */
data class RefreshState(val request: Long? = null) {
    val refreshing: Boolean get() = request != null
}

object Refresh {
    /** Sends the page's Refresh, unless one is in flight; [page] null asks nothing. */
    fun start(state: RefreshState, page: RefreshPage?, send: (Command) -> Long): RefreshState {
        if (state.refreshing || page == null) return state
        return RefreshState(send(Command.Refresh(page)))
    }

    /**
     * What a library place's Refresh asks the core for; none for Downloads, whose list the core's
     * Downloads slice keeps current. The library's own rows follow the library as it changes.
     */
    fun pageOf(section: LibrarySection): RefreshPage? = when (section) {
        LibrarySection.Albums -> RefreshPage.Albums
        LibrarySection.Artists -> RefreshPage.Artists
        LibrarySection.Songs -> RefreshPage.Songs
        LibrarySection.Playlists -> RefreshPage.Playlists
        LibrarySection.Favorites -> RefreshPage.Favourites
        LibrarySection.Downloads -> null
    }

    /** What an event does to the refresh: it ends (with why a part failed, if one did) or goes on. */
    fun onEvent(state: RefreshState, event: CoreEvent): Pair<RefreshState, String?> = when {
        event is CoreEvent.Refreshed && event.request == state.request -> RefreshState() to event.error
        event is CoreEvent.CommandFailed && event.id == state.request -> RefreshState() to event.error
        else -> state to null
    }
}

/**
 * Pull to refresh, as the lists draw it: the distance pulled past the top (with resistance), the
 * share of the way to [threshold] the indicator shows, and whether letting go refreshes.
 */
data class Pull(val distance: Float = 0f) {
    fun progress(threshold: Float): Float = if (threshold <= 0f) 0f else (distance / threshold).coerceIn(0f, 1f)

    /** A drag down past the top: half of it pulls, up to twice the threshold. */
    fun dragged(delta: Float, threshold: Float): Pull = Pull((distance + delta * RESISTANCE).coerceIn(0f, threshold * 2))

    /** A drag up while pulled: the pull shrinks first; the part it used is returned. */
    fun pushedBack(delta: Float): Pair<Pull, Float> {
        val used = maxOf(delta, -distance)
        return Pull(distance + used) to used
    }

    /** Let go: refreshes when pulled to the threshold. */
    fun releases(threshold: Float): Boolean = threshold > 0f && distance >= threshold

    companion object {
        const val RESISTANCE = 0.5f
    }
}

/** What the notice of a Shuffle gathering a source's whole list says. */
sealed interface GatherNotice {
    /** "Loading Songs… {loaded}", with Cancel. */
    data class Loading(val loaded: Int) : GatherNotice
    /** "Loading Songs… {loaded} of {total}", with Cancel. */
    data class LoadingOf(val loaded: Int, val total: Int) : GatherNotice
    /** Gathering ended; with [capped], "Shuffling the first {n} songs." says how many play. */
    data class Done(val capped: Int?) : GatherNotice

    companion object {
        fun of(loading: CollectionLoadingUpdate): GatherNotice = when {
            loading.done -> Done(if (loading.capped) loading.limit else null)
            loading.total != null && loading.total >= loading.loaded -> LoadingOf(loading.loaded, minOf(loading.total, loading.limit))
            else -> Loading(loading.loaded)
        }
    }
}
