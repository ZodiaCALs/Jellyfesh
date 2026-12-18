package org.jellyfesh.android.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalContext
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.library.GatherNotice

/**
 * A Shuffle that gathers a source's whole list first (ADR-0044), for the whole app: while more
 * pages are to come, "Loading Songs… 1,200 of 3,000" stays at the bottom with Cancel; when the
 * list was longer than the core gathers, "Shuffling the first 5,000 songs." once it plays. The
 * core gathers; the logic module's [GatherNotice] says what shows.
 */
@Composable
fun GatheringNotices() {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val resources = LocalContext.current.resources
    LaunchedEffect(Unit) {
        var shown: Long? = null
        graph.store.signals.collect { event ->
            if (event !is CoreEvent.CollectionLoading) return@collect
            val request = event.update.request
            val cancel = {
                graph.send(Command.CancelCollectionLoading(request))
                overlays.hideProgress()
            }
            when (val notice = GatherNotice.of(event.update)) {
                is GatherNotice.Loading -> {
                    overlays.showProgress(resources.getString(R.string.gather_loading, notice.loaded), cancel)
                    shown = request
                }
                is GatherNotice.LoadingOf -> {
                    overlays.showProgress(resources.getString(R.string.gather_loading_of, notice.loaded, notice.total), cancel)
                    shown = request
                }
                is GatherNotice.Done -> {
                    if (shown == request) {
                        overlays.hideProgress()
                        shown = null
                    }
                    notice.capped?.let { overlays.toast(resources.getQuantityString(R.plurals.gather_capped, it, it)) }
                }
            }
        }
    }
}
