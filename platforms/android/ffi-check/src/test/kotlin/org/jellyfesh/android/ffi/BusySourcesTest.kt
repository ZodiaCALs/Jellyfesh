package org.jellyfesh.android.ffi

import kotlin.test.Test
import kotlin.test.assertEquals
import org.jellyfesh.ffi.CollectionLoadingUpdate as FCollectionLoadingUpdate
import org.jellyfesh.ffi.ListNotice as FListNotice
import org.jellyfesh.logic.core.CollectionLoadingUpdate
import org.jellyfesh.logic.core.ListNotice

/** What a source's long list waits for, from the generated types to the app's (docs/busy-sources.md, "Tests"). */
class BusySourcesTest {
    private fun update(request: Int, loaded: Int, total: Int?, done: Boolean, notice: FListNotice?): CollectionLoadingUpdate =
        with(FfiMappingV11) { FCollectionLoadingUpdate(request.toULong(), loaded.toUInt(), total?.toUInt(), 10_000u, done, false, notice).toLogic() }

    @Test
    fun aListSaysWhatItWaitsForAndWhyItEnded() {
        assertEquals(
            CollectionLoadingUpdate(36, 340, 1_200, 10_000, done = false, capped = false, ListNotice.Busy("Example Source")),
            update(36, 340, 1_200, done = false, FListNotice.Busy("Example Source")),
        )
        assertEquals(ListNotice.Unreachable("Example Source"), update(37, 0, null, done = false, FListNotice.Unreachable("Example Source")).notice)
        assertEquals(ListNotice.Failed("Example Source", "you need to log in"), update(38, 340, 1_200, done = true, FListNotice.Failed("Example Source", "you need to log in")).notice)
        assertEquals(null, update(39, 1_200, 1_200, done = true, null).notice)
    }
}
