package org.jellyfesh.logic.library

/**
 * How a section of Home stands in the Compact layout (ADR-0050): columns of small rows, as many as fit
 * into [widthDp], each at least [COLUMN_MIN_DP] wide, and at most [ROWS_MAX] rows, so a section is one
 * glance high. The rows fill the columns one after another; a few of them stand side by side rather
 * than under each other. A phone has one column.
 */
data class CompactGrid(val columns: Int, val rows: Int, val shown: Int) {
    /** The entries of a [column], from its top; none in a column left over. */
    fun entries(column: Int): IntRange {
        val start = minOf(column * rows, shown)
        return start until minOf(start + rows, shown)
    }

    companion object {
        const val COLUMN_MIN_DP = 260f
        const val ROWS_MAX = 4

        /** Between two columns. */
        const val GAP_DP = 12f

        /** A row, and the cover in it. */
        const val ROW_DP = 56f
        const val COVER_DP = 44f

        /** The most any window shows of a section, which is as much as Home asks for. */
        const val ENTRIES_MAX = 24

        fun of(widthDp: Float, count: Int): CompactGrid {
            val columns = ((widthDp + GAP_DP) / (COLUMN_MIN_DP + GAP_DP)).toInt().coerceAtLeast(1)
            val rows = minOf(ROWS_MAX, (count + columns - 1) / columns)
            return CompactGrid(columns, rows, minOf(count, columns * rows))
        }
    }
}
