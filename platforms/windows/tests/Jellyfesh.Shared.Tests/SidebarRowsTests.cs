using Jellyfesh.Drawing;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>The sidebar's rows: one distance for all of them, also in a low window (docs/ui.md, "Navigation").</summary>
public class SidebarRowsTests
{
    /// <summary>Where every row starts: the places that show, then the foot, which stands at the panel's end.</summary>
    private static List<double> Tops(SidebarRows rows, double room, int library, int others, int foot, double scale)
    {
        var tops = new List<double>();
        double y = 0;
        for (var i = 0; i < library + others; i++)
        {
            if (i == library && library > 0)
            {
                y += Hairline(scale) + (2 * rows.SeparatorMargin) + rows.Gap;
            }

            if (y + rows.Height <= rows.ListHeight + 0.01)
            {
                tops.Add(y);
            }

            y += rows.Height + rows.Gap;
        }

        for (var i = foot; i > 0; i--)
        {
            tops.Add(room - (i * rows.Height) - ((i - 1) * rows.Gap));
        }

        return tops;
    }

    [Fact]
    public void Full_rows_in_a_window_with_room_for_them()
    {
        var rows = SidebarRows.For(700, library: 8, others: 2, foot: 2);
        Assert.Equal((42.0, 3.0, 8.0, false), (rows.Height, rows.Gap, rows.SeparatorMargin, rows.Scrolls));
        Assert.Equal((10 * 42) + (9 * 3) + 1 + 16 + 3, rows.ListHeight);

        // Before the panel is laid out there is no height yet.
        Assert.Equal(rows, SidebarRows.For(double.PositiveInfinity, 8, 2, 2));
    }

    [Theory]
    [InlineData(556, 1)]
    [InlineData(501, 1)] // the smoke test's window, 653 epx high (v0.1.1 hid Sources there)
    [InlineData(501, 1.25)]
    [InlineData(501, 1.5)]
    [InlineData(501, 1.75)]
    [InlineData(480, 2)]
    [InlineData(455, 1)]
    public void Lower_rows_keep_every_place_in_sight_and_one_distance(double room, double scale)
    {
        var rows = SidebarRows.For(room, library: 8, others: 2, foot: 2, scale);
        Assert.False(rows.Scrolls);
        Assert.InRange(rows.Height, SidebarRows.LeastHeight, SidebarRows.FullHeight + (1 / scale));
        var tops = Tops(rows, room, 8, 2, 2, scale);
        Assert.Equal(12, tops.Count);
        for (var i = 1; i < tops.Count; i++)
        {
            // Within a pixel or two of the display that nothing uses up.
            var beside = i == 8 ? rows.Gap + Hairline(scale) + (2 * rows.SeparatorMargin) : 0;
            Assert.InRange(tops[i] - tops[i - 1], rows.Height + rows.Gap + beside - 0.3, rows.Height + rows.Gap + beside + (2.3 / scale));
        }

        // The separator stays the small pause it is.
        Assert.InRange(rows.SeparatorMargin, 3.5, 10.5);
        WholePixels(rows, scale);
    }

    [Theory]
    [InlineData(440, 8, 2, 1)]
    [InlineData(300, 8, 2, 1)]
    [InlineData(300, 8, 2, 1.5)]
    [InlineData(200, 8, 2, 1.25)]
    [InlineData(300, 10, 0, 1)]
    public void A_very_low_window_scrolls_the_places_and_ends_with_a_whole_row(double room, int library, int others, double scale)
    {
        var rows = SidebarRows.For(room, library, others, foot: 2, scale);
        Assert.True(rows.Scrolls);
        Assert.InRange(rows.Height, SidebarRows.LeastHeight, SidebarRows.FullHeight + (1 / scale));
        var tops = Tops(rows, room, library, others, 2, scale);
        Assert.True(tops.Count > 2);

        // The last place that shows is whole, and as far from the foot as rows are from each other,
        // within the pixels that no whole row height uses up.
        var last = tops[^3];
        Assert.Equal(rows.ListHeight, last + rows.Height, 3);
        Assert.InRange(tops[^2] - last - rows.Height, rows.Gap - 0.01, rows.Gap + 12);
        WholePixels(rows, scale);
    }

    /// <summary>The separator's line, which the layout draws a whole number of pixels thick.</summary>
    private static double Hairline(double scale) => Math.Round(scale, MidpointRounding.AwayFromZero) / scale;

    /// <summary>The layout would round a length that is not, and the places would no longer fit by a pixel or two.</summary>
    private static void WholePixels(SidebarRows rows, double scale)
    {
        foreach (var length in new[] { rows.Height, rows.Gap, rows.SeparatorMargin, rows.ListHeight })
        {
            Assert.Equal(Math.Round(length * scale), length * scale, 3);
        }
    }

    [Fact]
    public void No_separator_without_places_on_both_sides()
    {
        var rows = SidebarRows.For(1000, library: 5, others: 0, foot: 2);
        Assert.Equal((5 * 42) + (4 * 3), rows.ListHeight);
        Assert.Equal((2 * 42) + 3, SidebarRows.For(1000, library: 0, others: 2, foot: 2).ListHeight);
        Assert.True(SidebarRows.For(10, 8, 2, 2).ListHeight >= SidebarRows.LeastHeight);
    }
}
