package org.jellyfesh.logic.library

import org.jellyfesh.logic.core.CollectionLoadingUpdate
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.ListNotice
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

/** How many songs of a list there are, [of] how many when the source says. */
data class GatherCount(val loaded: Int, val of: Int?)

/** What the notice of a source's long list says (docs/busy-sources.md, "When to show what, and where"). */
sealed interface GatherNotice {
    /**
     * The list is coming, with Cancel: "Loading Songs… {loaded} of {total}", and under it what it [waits] for.
     * While nothing came there is no [count], only that.
     */
    data class Loading(val count: GatherCount?, val waits: ListNotice?) : GatherNotice

    /** It ended early: how many songs are in the queue and [why], with Load the Rest. It goes by itself. */
    data class Left(val count: GatherCount, val why: ListNotice) : GatherNotice

    /** The list is in, or was cancelled; with [capped], "Shuffling the first {n} songs." says how many play. */
    data class Done(val capped: Int?) : GatherNotice

    companion object {
        fun of(loading: CollectionLoadingUpdate): GatherNotice {
            val count = GatherCount(loading.loaded, loading.total?.takeIf { it >= loading.loaded }?.let { minOf(it, loading.limit) })
            val notice = loading.notice
            return when {
                loading.done && notice != null -> Left(count, notice)
                loading.done -> Done(if (loading.capped) loading.limit else null)
                notice == null || notice is ListNotice.Failed -> Loading(count, null)
                else -> Loading(count.takeIf { it.loaded > 0 }, notice)
            }
        }

        /**
         * What TalkBack says of a text that counts ("Loading Songs… 1,200 of 3,000"): the words before the count, so
         * that it says them once and not at every page.
         */
        fun withoutCount(text: String): String = text.substringBefore('…') + '…'
    }
}

/** The list the notice is about: one at a time, the last one that said something. */
data class Gathering(val request: Long? = null, val notice: GatherNotice? = null, private val cancelled: Long? = null) {
    /** After an update: another list's replaces the one shown, but its end does not, unless it says why it ended. */
    fun on(update: CollectionLoadingUpdate): Gathering = when (val next = GatherNotice.of(update)) {
        is GatherNotice.Done -> if (update.request == request) copy(request = null, notice = null) else this
        // A page that was on its way when the person cancelled.
        is GatherNotice.Loading -> if (update.request == cancelled) this else Gathering(update.request, next, cancelled)
        is GatherNotice.Left -> Gathering(update.request, next, cancelled)
    }

    /** The person cancelled the list shown: the songs that came stay. */
    fun cancel(): Gathering = Gathering(cancelled = request)
}
