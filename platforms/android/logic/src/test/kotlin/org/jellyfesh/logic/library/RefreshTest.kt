package org.jellyfesh.logic.library

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.CollectionLoadingUpdate
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.ListNotice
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

    private fun loading(loaded: Int, total: Int?, done: Boolean = false, capped: Boolean = false, notice: ListNotice? = null, request: Long = 4) =
        CollectionLoadingUpdate(request, loaded, total, 5_000, done, capped, notice)

    @Test
    fun theNoticeCountsUpThenGoes() {
        fun count(loaded: Int, of: Int?) = GatherNotice.Loading(GatherCount(loaded, of), waits = null)
        assertEquals(count(200, null), GatherNotice.of(loading(200, null)))
        assertEquals(count(200, 450), GatherNotice.of(loading(200, 450)))
        assertEquals(count(1_000, 5_000), GatherNotice.of(loading(1_000, 9_000)), "counts to the limit")
        assertEquals(count(600, null), GatherNotice.of(loading(600, 500)), "a total under what came is not shown")
        assertEquals(GatherNotice.Done(null), GatherNotice.of(loading(450, 450, done = true)))
        val capped = GatherNotice.of(loading(5_000, 9_000, done = true, capped = true))
        assertEquals(GatherNotice.Done(5_000), capped)
        assertNull((GatherNotice.of(loading(10, null, done = true)) as GatherNotice.Done).capped)
    }

    @Test
    fun aListThatWaitsSaysWhatForUnderItsCount() {
        val busy = ListNotice.Busy("Example Source")
        assertEquals(GatherNotice.Loading(GatherCount(340, 1_200), busy), GatherNotice.of(loading(340, 1_200, notice = busy)))
        // Nothing came yet: there is only what it waits for.
        val away = ListNotice.Unreachable("Example Source")
        assertEquals(GatherNotice.Loading(null, away), GatherNotice.of(loading(0, null, notice = away)))
        // Once it is not kept waiting any more, the count is alone again.
        assertEquals(GatherNotice.Loading(GatherCount(400, 1_200), null), GatherNotice.of(loading(400, 1_200)))
    }

    @Test
    fun aListThatEndedEarlySaysHowMuchOfItIsThere() {
        val failed = ListNotice.Failed("Example Source", "you need to log in")
        assertEquals(GatherNotice.Left(GatherCount(340, 1_200), failed), GatherNotice.of(loading(340, 1_200, done = true, notice = failed)))
        assertEquals(GatherNotice.Left(GatherCount(1, null), ListNotice.Busy("S")), GatherNotice.of(loading(1, null, done = true, notice = ListNotice.Busy("S"))))
        // It may be the first thing said of the list, whatever another one shows.
        val other = Gathering().on(loading(200, 450, request = 3))
        assertEquals(Gathering(4, GatherNotice.Left(GatherCount(340, 1_200), failed)), other.on(loading(340, 1_200, done = true, notice = failed)))
        // Load the Rest: the core answers for the same list, and goes on.
        val left = other.on(loading(340, 1_200, done = true, notice = failed))
        assertEquals(GatherNotice.Loading(GatherCount(340, 1_200), null), left.on(loading(340, 1_200)).notice)
    }

    @Test
    fun theNoticeIsAboutTheListThatSaidSomethingLast() {
        val first = Gathering().on(loading(200, 450))
        assertEquals(4L, first.request)
        val second = first.on(loading(100, null, request = 5))
        assertEquals(5L to GatherNotice.Loading(GatherCount(100, null), null), second.request to second.notice)
        // The end of the one before changes nothing; its own end takes it away.
        assertEquals(second, second.on(loading(450, 450, done = true)))
        assertNull(second.on(loading(300, 300, done = true, request = 5)).notice)
        assertEquals(Gathering(), Gathering().on(loading(450, 450, done = true)), "a list that was never shown to be loading")
    }

    @Test
    fun aCancelledListDoesNotComeBackWithAPageOnItsWay() {
        val cancelled = Gathering().on(loading(200, 450)).cancel()
        assertNull(cancelled.notice)
        assertEquals(cancelled, cancelled.on(loading(300, 450)))
        assertNull(cancelled.on(loading(300, 450, done = true)).notice)
        // Another list shows as ever.
        assertEquals(6L, cancelled.on(loading(100, null, request = 6)).request)
    }

    @Test
    fun talkBackHearsTheWordsWithoutTheirCount() {
        assertEquals("Loading Songs…", GatherNotice.withoutCount("Loading Songs… 1,200 of 3,000"))
        assertEquals("曲を読み込んでいます…", GatherNotice.withoutCount("曲を読み込んでいます… 1,200/3,000"))
    }
}
