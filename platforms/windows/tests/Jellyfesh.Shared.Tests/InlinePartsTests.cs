using Jellyfesh.Drawing;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>"Artist · Album" in a narrow column: whole names, one with an ellipsis, never a lone letter.</summary>
public class InlinePartsTests
{
    private static double[] Fit(double room, params double[] widths) =>
        InlineParts.Fit(room, [.. widths.Select((w, i) => (w, i % 2 == 1))]);

    [Fact]
    public void What_fits_shows_whole()
    {
        Assert.Equal([80, 12, 60], Fit(200, 80, 12, 60));
        Assert.Equal([80, 12, 60], Fit(152, 80, 12, 60));
        Assert.Equal([80, 12, 60], Fit(double.PositiveInfinity, 80, 12, 60));
        Assert.Empty(Fit(100));
    }

    [Fact]
    public void The_last_name_that_shows_ends_with_an_ellipsis()
    {
        Assert.Equal([80, 12, 40], Fit(132, 80, 12, 60));
        Assert.Equal([50, 0, 0], Fit(50, 80, 12, 60)); // the first name takes all there is
        Assert.Equal([10, 0, 0], Fit(10, 80, 12, 60)); // however little that is
    }

    [Fact]
    public void A_name_of_a_letter_or_two_goes_with_its_dot()
    {
        // v0.1.1's bar showed "Glass Harbour · B".
        Assert.Equal([80, 0, 0], Fit(100, 80, 12, 60));
        Assert.Equal([80, 0, 0], Fit(92, 80, 12, 60));
        Assert.Equal([80, 0, 0], Fit(85, 80, 12, 60)); // not even the dot fits
        Assert.Equal([80, 12, 60, 0, 0], Fit(180, 80, 12, 60, 12, 90)); // a third name
    }

    [Fact]
    public void Collapsed_parts_take_nothing()
    {
        Assert.Equal([80, 0, 0], Fit(200, 80, 0, 0));
        Assert.Equal([0, 0, 60], Fit(60, 0, 0, 60));
        Assert.Equal([0, 0, 40], Fit(40, 0, 0, 60));
    }
}
