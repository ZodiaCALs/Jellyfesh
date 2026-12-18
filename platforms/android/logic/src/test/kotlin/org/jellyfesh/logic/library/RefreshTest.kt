package org.jellyfesh.logic.library

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.CollectionLoadingUpdate
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.RefreshPage
import org.jellyfesh.logic.nav.LibrarySection

/** A page's Refresh, pull to refresh and the gathering notice (ADR-0044). */
class RefreshTest {
    @Test
    fun aRefreshRunsUntilTheCoreSaysItEnded() {
        val sent = mutableListOf<Command>()
        var state = Refresh.start(RefreshState(), RefreshPage.Favourites) { sent += it; 7L }
        assertTrue(state.refreshing)
        assertEquals(listOf<Command>(Command.Refresh(RefreshPage.Favourites)), sent)
        // A second pull while one runs sends nothing.
        assertEquals(state, Refresh.start(state, RefreshPage.Favourites) { sent += it; 8L })
        assertEquals(1, sent.size)
        // Another command's end changes nothing; its own ends it, with why a part failed.
        assertEquals(state to null, Refresh.onEvent(state, CoreEvent.Refreshed(3, null)))
        val (ended, error) = Refresh.onEvent(state, CoreEvent.Refreshed(7, "Invented Service did not answer in time"))
        assertFalse(ended.refreshing)
        assertEquals("Invented Service did not answer in time", error)
        // A refused Refresh ends too.
        state = Refresh.start(RefreshState(), RefreshPage.Playlist(9)) { 11L }
        val (refused, why) = Refresh.onEvent(state, CoreEvent.CommandFailed(11, "there is no playlist 9"))
        assertFalse(refused.refreshing)
        assertEquals("there is no playlist 9", why)
        // Nothing to ask (an empty search): nothing goes out.
        assertEquals(RefreshState(), Refresh.start(RefreshState(), null) { error("not sent") })
    }

    @Test
    fun eachLibraryPlaceAsksForItsPage() {
        assertEquals(RefreshPage.Favourites, Refresh.pageOf(LibrarySection.Favorites))
        assertEquals(RefreshPage.Albums, Refresh.pageOf(LibrarySection.Albums))
        assertEquals(RefreshPage.Songs, Refresh.pageOf(LibrarySection.Songs))
        assertNull(Refresh.pageOf(LibrarySection.Downloads))
    }

    @Test
    fun pullingPastTheThresholdRefreshes() {
        val threshold = 100f
        var pull = Pull()
        pull = pull.dragged(120f, threshold)
        assertEquals(60f, pull.distance, "half the drag pulls")
        assertFalse(pull.releases(threshold))
        assertEquals(0.6f, pull.progress(threshold))
        pull = pull.dragged(200f, threshold)
        assertTrue(pull.releases(threshold))
        assertEquals(1f, pull.progress(threshold))
        assertEquals(200f, pull.dragged(10_000f, threshold).distance, "at most twice the threshold")
        val (back, used) = pull.pushedBack(-500f)
        assertEquals(0f, back.distance)
        assertEquals(-160f, used, "a push up shrinks the pull first, no more than it was")
    }

    @Test
    fun theNoticeCountsUpThenGoes() {
        fun loading(loaded: Int, total: Int?, done: Boolean = false, capped: Boolean = false) =
            CollectionLoadingUpdate(4, loaded, total, 5_000, done, capped)
        assertEquals(GatherNotice.Loading(200), GatherNotice.of(loading(200, null)))
        assertEquals(GatherNotice.LoadingOf(200, 450), GatherNotice.of(loading(200, 450)))
        assertEquals(GatherNotice.LoadingOf(1_000, 5_000), GatherNotice.of(loading(1_000, 9_000)), "counts to the limit")
        assertEquals(GatherNotice.Loading(600), GatherNotice.of(loading(600, 500)), "a total under what came is not shown")
        assertEquals(GatherNotice.Done(null), GatherNotice.of(loading(450, 450, done = true)))
        val capped = GatherNotice.of(loading(5_000, 9_000, done = true, capped = true))
        assertEquals(GatherNotice.Done(5_000), capped)
        assertNull((GatherNotice.of(loading(10, null, done = true)) as GatherNotice.Done).capped)
    }
}
