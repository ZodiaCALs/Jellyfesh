package org.jellyfesh.logic.library

import kotlin.test.Test
import kotlin.test.assertEquals

/** Home's Compact layout (docs/ui.md, "Home"; ADR-0050). */
class CompactGridTest {
    private fun CompactGrid.all() = (0 until columns).map { entries(it).toList() }

    @Test
    fun aPhoneHasOneColumnOfFourRows() {
        val grid = CompactGrid.of(363f, 12)
        assertEquals(CompactGrid(columns = 1, rows = 4, shown = 4), grid)
        assertEquals(listOf(listOf(0, 1, 2, 3)), grid.all())
    }

    @Test
    fun asManyColumnsAsFitEachAtLeast260DpWide() {
        assertEquals(1, CompactGrid.of(531f, 24).columns)
        // Two of 260 and the 12 between them.
        assertEquals(2, CompactGrid.of(532f, 24).columns)
        assertEquals(3, CompactGrid.of(804f, 24).columns)
        assertEquals(4, CompactGrid.of(1_200f, 24).columns)
        // No window shows more than Home asks for.
        assertEquals(CompactGrid.ENTRIES_MAX, CompactGrid.of(1_700f, 100).shown)
        // A window that has no width yet has a column all the same.
        assertEquals(CompactGrid(1, 4, 4), CompactGrid.of(0f, 9))
    }

    @Test
    fun theFirstColumnFillsFirst() {
        val grid = CompactGrid.of(804f, 12)
        assertEquals(CompactGrid(3, 4, 12), grid)
        assertEquals(listOf(listOf(0, 1, 2, 3), listOf(4, 5, 6, 7), listOf(8, 9, 10, 11)), grid.all())
        // Ten over three columns: four, four and two.
        assertEquals(listOf(listOf(0, 1, 2, 3), listOf(4, 5, 6, 7), listOf(8, 9)), CompactGrid.of(804f, 10).all())
    }

    @Test
    fun aFewEntriesStandSideBySide() {
        assertEquals(listOf(listOf(0), listOf(1), listOf(2)), CompactGrid.of(804f, 3).all())
        assertEquals(listOf(listOf(0, 1), listOf(2, 3), listOf(4)), CompactGrid.of(804f, 5).all())
        // A column with nothing left for it stays empty.
        assertEquals(listOf(listOf(0), listOf(1), emptyList()), CompactGrid.of(804f, 2).all())
        assertEquals(CompactGrid(3, 0, 0), CompactGrid.of(804f, 0))
    }
}
