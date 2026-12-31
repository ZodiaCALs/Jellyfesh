namespace Jellyfesh.Drawing;

/// <summary>
/// How a section of Home stands in the Compact layout (ADR-0050 §2; docs/ui.md, "Home"), with Jellyfesh
/// Web's measures (compactGrid): as many columns of small rows as fit, each at least
/// <see cref="LeastColumn"/> wide, and at most <see cref="MostRows"/> rows, so a section is one glance
/// high. The rows fill one column after the other, and a few entries stand side by side rather than under
/// each other in the first. Pure: the shelf gives it its width.
/// </summary>
/// <param name="Columns">How many columns.</param>
/// <param name="Rows">How many rows each has.</param>
/// <param name="Shown">How many of the entries show.</param>
/// <param name="ColumnWidth">A column's width with the gap after it.</param>
public readonly record struct CompactGrid(int Columns, int Rows, int Shown, double ColumnWidth)
{
    public const double LeastColumn = 260;

    /// <summary>Between two columns.</summary>
    public const double Gap = 12;

    public const int MostRows = 4;

    /// <summary>A row: a 44 epx cover, 6 from the row's edges.</summary>
    public const double RowHeight = 56;

    /// <summary>The least room above and below that cover.</summary>
    private const double LeastRoom = 4;

    /// <summary>A row's height at a look's density: never lower than its cover with a little room.</summary>
    public static double Row(double density) => Math.Max(RowHeight * density, 44 + (2 * LeastRoom));

    /// <summary>How many entries a section asks the core for: enough for ten columns.</summary>
    public const uint Most = 40;

    public static CompactGrid For(double width, int count)
    {
        var columns = Math.Max(1, (int)Math.Floor((width + Gap) / (LeastColumn + Gap)));
        var rows = Math.Min(MostRows, (int)Math.Ceiling(count / (double)columns));

        // Every column has the gap after it, the last one too: the shelf is that much wider than its place.
        return new(columns, rows, Math.Min(count, columns * rows), Math.Floor((width + Gap) / columns));
    }
}
