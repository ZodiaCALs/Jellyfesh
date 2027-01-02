package org.jellyfesh.logic.motion

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class SheetDragTest {
    @Test
    fun aSheetFollowsTheFingerAndNotAboveItsPlace() {
        assertEquals(0.3f, SheetDrag.at(0.1f, 0.2f), 1e-6f)
        assertEquals(0f, SheetDrag.at(0.1f, -0.2f))
        assertEquals(1f, SheetDrag.at(0.9f, 0.3f))
    }

    @Test
    fun itClosesFromFarDownOrWithAFlick() {
        assertFalse(SheetDrag.closes(0.2f, 0f))
        assertTrue(SheetDrag.closes(0.4f, 0f))
        assertTrue(SheetDrag.closes(0.05f, 2f))
        // Flicked up again, it stays.
        assertFalse(SheetDrag.closes(0.5f, -2f))
        // A back gesture alone does not get as far as that: it closes when it is done, not by where the sheet is.
        assertFalse(SheetDrag.closes(SheetDrag.BACK, 0f))
    }
}
