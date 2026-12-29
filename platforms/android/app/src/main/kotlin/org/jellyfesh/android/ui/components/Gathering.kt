package org.jellyfesh.android.ui.components

import android.content.res.Resources
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalContext
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.ListNotice
import org.jellyfesh.logic.core.RefreshPage
import org.jellyfesh.logic.library.GatherCount
import org.jellyfesh.logic.library.GatherNotice
import org.jellyfesh.logic.library.Gathering

/**
 * The notice of a source's long list being loaded (ADR-0044, ADR-0053; docs/busy-sources.md), for the
 * whole app: while more pages are to come, "Loading Songs… 1,200 of 3,000" stays at the bottom with
 * Cancel, and says so when its service is busy; a list that ended early says how many songs are in the
 * queue, and offers Load the Rest. When a list was longer than a Shuffle gathers, "Shuffling the
 * first 5,000 songs." comes once it plays. The core gathers and waits; the logic module's [Gathering] says
 * what shows.
 */
@Composable
fun GatheringNotices() {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val resources = LocalContext.current.resources
    LaunchedEffect(Unit) {
        var gathering = Gathering()
        graph.store.signals.collect { event ->
            if (event !is CoreEvent.CollectionLoading) return@collect
            (GatherNotice.of(event.update) as? GatherNotice.Done)?.capped?.let { overlays.toast(resources.getQuantityString(R.plurals.gather_capped, it, it)) }
            val before = gathering
            gathering = before.on(event.update)
            if (gathering == before) return@collect
            when (val notice = gathering.notice) {
                null, is GatherNotice.Done -> overlays.hideNotice()
                is GatherNotice.Loading -> {
                    val count = notice.count?.let(resources::loading)
                    val waits = notice.waits?.let { resources.reason(it, ended = false) }
                    // The count is no news; what the list waits for is.
                    val spoken = waits ?: GatherNotice.withoutCount(count.orEmpty())
                    overlays.showNotice(listOfNotNull(count, waits), spoken, resources.getString(R.string.action_cancel)) {
                        graph.send(Command.CancelCollectionLoading(event.update.request))
                        gathering = gathering.cancel()
                        overlays.hideNotice()
                    }
                }
                is GatherNotice.Left -> {
                    val lines = listOf(resources.inQueue(notice.count), resources.reason(notice.why, ended = true))
                    overlays.showNotice(lines, lines.joinToString(" "), resources.getString(R.string.gather_load_rest), closes = true) {
                        // Any Refresh goes on with a list that was left; the Songs page's asks for nothing else.
                        graph.send(Command.Refresh(RefreshPage.Songs))
                    }
                }
            }
        }
    }
}

private fun Resources.loading(count: GatherCount): String =
    count.of?.let { getString(R.string.gather_loading_of, count.loaded, it) } ?: getString(R.string.gather_loading, count.loaded)

private fun Resources.inQueue(count: GatherCount): String =
    count.of?.let { getString(R.string.gather_left_of, count.loaded, it) } ?: getQuantityString(R.plurals.gather_left, count.loaded, count.loaded)

/** Why the rest is not there: what the list waits for, or, once it [ended], when the rest comes. */
private fun Resources.reason(why: ListNotice, ended: Boolean): String = when (why) {
    is ListNotice.Failed -> getString(R.string.gather_failed, why.service, why.error)
    is ListNotice.Busy -> if (ended) getString(R.string.gather_rest_later) else getString(R.string.gather_busy, why.service)
    is ListNotice.Unreachable -> if (ended) getString(R.string.gather_rest_later) else getString(R.string.gather_unreachable, why.service)
}
