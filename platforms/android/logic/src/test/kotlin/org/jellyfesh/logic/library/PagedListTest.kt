package org.jellyfesh.logic.library

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class PagedListTest {
    private fun rows(range: IntRange) = range.toList()

    @Test
    fun loadsVisiblePagesAndOneAhead() {
        val list = PagedList<Int>(pageSize = 10)
        assertEquals(listOf(0, 1), list.pagesFor(0, 7))
        list.put(0, rows(0..9), atRevision = 1)
        assertEquals(listOf(1, 2), list.pagesFor(5, 15))
        list.put(1, rows(10..13), atRevision = 1)
        assertEquals(1, list.endPage)
        assertEquals(14, list.knownCount)
        assertEquals(emptyList(), list.pagesFor(0, 40), "nothing past the end")
        assertEquals(12, list[12])
        assertNull(list[15])
    }

    @Test
    fun theListIsAsLongAsTheCoreSaysBeforeAllOfItIsRead() {
        val list = PagedList<Int>(pageSize = 10)
        list.renew(mapOf(0 to rows(0..9)), atRevision = 1, total = 5_000)
        assertEquals(5_000, list.knownCount)
        assertNull(list[3_456])
        // Scrolled into the middle: what shows, then what comes next either way.
        assertEquals(listOf(345, 346, 344), list.pagesFor(3_450, 3_459))
        assertEquals(listOf(499, 498), list.pagesFor(4_990, 4_999), "nothing past the end")
        // It ended sooner than it said.
        list.put(2, rows(20..23), atRevision = 1)
        assertEquals(24, list.knownCount)
        list.renew(emptyMap(), atRevision = 2, total = 0)
        assertEquals(0, list.knownCount)
    }

    @Test
    fun moreRowsThanTheCoreSaidAreReadAllTheSame() {
        val list = PagedList<Int>(pageSize = 10)
        list.renew(mapOf(0 to rows(0..9)), atRevision = 1, total = 15)
        list.put(1, rows(10..19), atRevision = 1)
        assertEquals(20, list.knownCount)
        assertEquals(listOf(2), list.pagesFor(10, 19))
        list.put(2, emptyList(), atRevision = 1)
        assertEquals(20, list.knownCount)
    }

    @Test
    fun aChangeRenewsWhatShowsAndKeepsTheRest() {
        val list = PagedList<Int>(pageSize = 2)
        for (page in 0..3) list.put(page, listOf(page * 2, page * 2 + 1), atRevision = 1)
        // The first song was taken away: every row is one further up.
        list.renew(mapOf(2 to listOf(5, 6)), atRevision = 2, total = 7)
        assertEquals(listOf(5, 6), listOf(list[4], list[5]))
        assertTrue(list.isFresh(4))
        // What was there stays, as what it was, until it comes into view.
        assertEquals(2, list[2])
        assertFalse(list.isFresh(2) || list.isFresh(6))
        assertEquals(7, list.knownCount)
        assertEquals(listOf(1, 0), list.pagesFor(2, 3))
        list.put(1, listOf(3, 4), atRevision = 2)
        assertTrue(list.isFresh(2))
        list.put(0, listOf(9, 9), atRevision = 1)
        assertEquals(0, list[0], "an older revision's page is ignored")
    }

    @Test
    fun aListThatGrewOrShrankEndsWhereItEndsNow() {
        val list = PagedList<Int>(pageSize = 2)
        list.put(0, listOf(0, 1), atRevision = 1)
        list.put(1, listOf(2), atRevision = 1)
        assertEquals(3, list.knownCount)
        list.renew(mapOf(0 to listOf(0, 1), 1 to listOf(2, 3)), atRevision = 2, total = null)
        assertEquals(4, list.knownCount)
        assertEquals(listOf(2), list.pagesFor(2, 3), "there may be more")
        list.renew(mapOf(0 to listOf(7)), atRevision = 3, total = null)
        assertEquals(1, list.knownCount)
        assertNull(list[2], "what is past the end is gone")
    }
}
