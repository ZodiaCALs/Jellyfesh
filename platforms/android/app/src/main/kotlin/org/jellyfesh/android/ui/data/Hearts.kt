package org.jellyfesh.android.ui.data

import androidx.compose.runtime.MutableState
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableStateOf
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.jellyfesh.android.AppGraph
import org.jellyfesh.android.valueOrNull
import org.jellyfesh.logic.core.TrackRef

/**
 * Which songs are favourites, for the rows whose list does not say so (a source's, the queue's). What is asked for while a
 * frame composes goes to the core as one question, and a row that comes back has its answer already; a song is none until
 * the core has answered. On the main thread.
 */
class Hearts(private val graph: AppGraph) {
    private class Heart {
        val on: MutableState<Boolean> = mutableStateOf(false)
        var askedAt = -1L
    }

    private val hearts = object : LinkedHashMap<TrackRef, Heart>(256, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<TrackRef, Heart>?): Boolean = size > KEPT
    }
    private var asking = LinkedHashMap<TrackRef, Heart>()

    /** Whether [track] is a favourite, as the favourites are at [revision]: an older answer stands until the new one is there. */
    fun of(track: TrackRef, revision: Long): State<Boolean> {
        val heart = hearts.getOrPut(track) { Heart() }
        if (heart.askedAt != revision) {
            heart.askedAt = revision
            asking[track] = heart
            if (asking.size == 1) graph.scope.launch(Dispatchers.Main) { ask(revision) }
        }
        return heart.on
    }

    private suspend fun ask(revision: Long) {
        val rows = asking
        asking = LinkedHashMap()
        val tracks = rows.keys.toList()
        val answers = graph.query { it.favoritesAmong(tracks) }.valueOrNull()
        rows.values.forEachIndexed { i, heart ->
            // Asked again since, at a later state of the favourites: that answer is the one.
            if (heart.askedAt != revision) return@forEachIndexed
            val on = answers?.getOrNull(i)
            if (on == null) heart.askedAt = -1L else heart.on.value = on
        }
    }

    private companion object {
        const val KEPT = 2_000
    }
}
