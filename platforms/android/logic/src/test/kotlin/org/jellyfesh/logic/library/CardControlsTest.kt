package org.jellyfesh.logic.library

import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class CardControlsTest {
    @Test
    fun touchScreensShowMoreOnEveryCard() {
        // Nothing can hover (a phone or a tablet without a mouse): More at all times, as the web's (hover: none).
        assertTrue(CardControls.showsMore(raised = false, canHover = false, keyboard = false))
        // The play button still waits for hover or focus.
        assertFalse(CardControls.showsPlay(raised = false))
    }

    @Test
    fun aMouseOrKeysShowMoreOnHoverOrFocus() {
        // With a mouse, touchpad or trackball: only on the card under it or holding focus.
        assertFalse(CardControls.showsMore(raised = false, canHover = true, keyboard = false))
        assertTrue(CardControls.showsMore(raised = true, canHover = true, keyboard = false))
        // Keys moving the focus on a touch screen: on the focused card only.
        assertFalse(CardControls.showsMore(raised = false, canHover = false, keyboard = true))
        assertTrue(CardControls.showsMore(raised = true, canHover = false, keyboard = true))
        assertTrue(CardControls.showsPlay(raised = true))
    }
}
