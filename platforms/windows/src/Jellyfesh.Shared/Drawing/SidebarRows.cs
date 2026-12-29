namespace Jellyfesh.Drawing;

/// <summary>
/// The rows of the sidebar (docs/ui.md, "Navigation"), or the circles of the icon rail: the library's
/// places, a separator, Search and Sources, and Open Files… and Settings at the foot, each as far from
/// the next as the others. In a
/// window too low for them they all get lower alike, down to <see cref="LeastHeight"/>, so that every
/// place stays in sight; lower still the places scroll, and what shows of them ends with a whole row.
/// Every length is a whole number of the display's pixels, so that the layout rounds none of them.
/// Pure: the panel gives it its room and lays out what it says.
/// </summary>
/// <param name="Height">Every row's height.</param>
/// <param name="Gap">Between two rows, also between the places and the foot.</param>
/// <param name="SeparatorMargin">Above and below the separator's hairline, beside the gaps.</param>
/// <param name="ListHeight">The height of the places, or of what shows of them while they scroll.</param>
/// <param name="Scrolls">Not every place has room.</param>
public readonly record struct SidebarRows(double Height, double Gap, double SeparatorMargin, double ListHeight, bool Scrolls)
{
    /// <summary>A row with room for it (the web's 42 px, 3 apart, 8 around the separator).</summary>
    public const double FullHeight = 42;

    /// <summary>A circle of the icon rail with room for it.</summary>
    public const double RailHeight = 44;

    /// <summary>A row in a low window: still taller than its icon and its words at the largest text.</summary>
    public const double LeastHeight = 34;

    private const double FullGap = 3;
    private const double FullSeparator = 8;
    private const double LeastSeparator = 4;

    /// <summary>The rows in <paramref name="room"/> epx from the first place to the last row of the foot.</summary>
    /// <param name="room">The panel's height for them; infinite before it is laid out.</param>
    /// <param name="library">The places above the separator (0: there is none).</param>
    /// <param name="others">The places below it.</param>
    /// <param name="foot">The rows at the foot.</param>
    /// <param name="scale">The display's scale (1.5 for 150 %).</param>
    /// <param name="tallest">A row's height with room for it: <see cref="FullHeight"/>, or <see cref="RailHeight"/>.</param>
    public static SidebarRows For(double room, int library, int others, int foot, double scale = 1, double tallest = FullHeight)
    {
        double Whole(double length) => Math.Round(length * scale, MidpointRounding.AwayFromZero) / scale;
        double Down(double length) => Math.Floor((length * scale) + 0.001) / scale;

        var places = library + others;
        var separator = library > 0 && others > 0;
        var (full, gap, hairline, wide, narrow) = (Whole(tallest), Whole(FullGap), Whole(1), Whole(FullSeparator), Whole(LeastSeparator));
        var least = Math.Ceiling(LeastHeight * scale) / scale;

        // The first `shown` places, and the foot with the gap above it.
        double List(int shown, double height, double margin) =>
            (shown * height) + (Math.Max(0, shown - 1) * gap) + (separator && shown > library ? hairline + (2 * margin) + gap : 0);
        double Foot(double height) => foot * (height + gap);

        if (!(room < List(places, full, wide) + Foot(full)))
        {
            return new(full, gap, wide, List(places, full, wide), Scrolls: false);
        }

        for (var step = 0; full - (step / scale) >= least - 0.001; step++)
        {
            var height = Whole(full - (step / scale));
            var left = room - List(places, height, narrow) - Foot(height);
            if (left >= 0)
            {
                // What no whole row height uses up goes to the separator, a pause between rows already.
                var margin = separator ? narrow + Down(left / 2) : narrow;
                return new(height, gap, margin, List(places, height, margin), Scrolls: false);
            }
        }

        var shown = 1;
        while (shown < places && List(shown + 1, least, narrow) + Foot(least) <= room)
        {
            shown++;
        }

        // The rows that show share what is left, so the last one ends where the foot's distance begins.
        var over = room - List(shown, least, narrow) - Foot(least);
        var row = Math.Clamp(Down(least + (over / (shown + foot))), least, full);
        return new(row, gap, narrow, List(shown, row, narrow), Scrolls: true);
    }
}
