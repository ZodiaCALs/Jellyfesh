// Home's Compact layout (ADR-0050): how a section's music stands in columns of small rows. As many
// columns as fit, each at least 260 pt wide, and at most four rows, so a section is one glance high;
// the rows are spread over the columns, the first column first. Pure, for tests.

import CoreGraphics

struct CompactGrid: Equatable {
    static let columnMin: CGFloat = 260
    static let rowsMax = 4
    /// Between two columns.
    static let gap: CGFloat = Tokens.Space.s3
    /// A row, and the cover in it.
    static let rowHeight: CGFloat = 56
    static let cover: CGFloat = 44

    let columns: Int
    let rows: Int
    /// How many of the entries show.
    let shown: Int

    init(width: CGFloat, count: Int) {
        columns = max(1, Int(((width + Self.gap) / (Self.columnMin + Self.gap)).rounded(.down)))
        // A few entries stand side by side rather than under each other in the first column.
        rows = min(Self.rowsMax, (count + columns - 1) / columns)
        shown = min(count, columns * rows)
    }

    /// The entries of a column, from its top; none in a column that is left over.
    func entries(in column: Int) -> Range<Int> {
        let start = min(column * rows, shown)
        return start..<min(start + rows, shown)
    }
}
