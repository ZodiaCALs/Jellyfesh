using Jellyfesh.Drawing;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>The main window's shadow in its four strips: the same as one picture of it, and none of it under the window.</summary>
public class WindowShadeTests
{
    private static readonly PixelRect Window = new(100, 60, 640, 400);

    private static uint[,] Drawn(BoxShadowImage image, PixelRect window)
    {
        var (width, height) = (window.Width + (2 * image.Extent), window.Height + (2 * image.Extent));
        var all = new uint[width, height];
        foreach (var strip in WindowShade.Strips(image, window))
        {
            const int more = 9; // a picture wider than the strip, as one that has been wider keeps it
            var pixels = new uint[(strip.Width + more) * strip.Height];
            WindowShade.Draw(image, window, strip, pixels, strip.Width + more);
            for (var y = 0; y < strip.Height; y++)
            {
                for (var x = 0; x < strip.Width; x++)
                {
                    var (atX, atY) = (strip.X - window.X + image.Extent + x, strip.Y - window.Y + image.Extent + y);
                    Assert.Equal(0u, all[atX, atY]); // no pixel twice
                    all[atX, atY] = pixels[(y * (strip.Width + more)) + x];
                }
            }
        }

        return all;
    }

    [Theory]
    [InlineData(true, false, 36)]
    [InlineData(false, true, 12)]
    public void The_strips_make_the_whole_shadow(bool active, bool dark, double radius)
    {
        var image = BoxShadowImage.Render(WindowShade.Layers(active, dark, 1), radius);
        var all = Drawn(image, Window);
        var (width, height) = (all.GetLength(0), all.GetLength(1));

        // What a picture of the whole window's shadow has: the same at every corner …
        var small = System.Runtime.InteropServices.MemoryMarshal.Cast<byte, uint>(image.Pixels).ToArray();
        uint Small(int x, int y) => small[(y * image.Size) + x];
        for (var y = 0; y < image.Inset; y++)
        {
            for (var x = 0; x < image.Inset; x++)
            {
                var (farX, farY) = (image.Size - 1 - x, image.Size - 1 - y);
                Assert.Equal(Small(x, y), all[x, y]);
                Assert.Equal(Small(farX, y), all[width - 1 - x, y]);
                Assert.Equal(Small(x, farY), all[x, height - 1 - y]);
                Assert.Equal(Small(farX, farY), all[width - 1 - x, height - 1 - y]);
            }
        }

        // … and along the sides without a step anywhere.
        for (var x = 1; x < width; x++)
        {
            foreach (var y in new[] { image.Extent - 4, height - image.Extent + 3 })
            {
                Assert.InRange((int)(all[x, y] >> 24) - (int)(all[x - 1, y] >> 24), -8, 8);
            }
        }

        // Nothing under the window, and more below it than above.
        Assert.Equal(0u, all[width / 2, height / 2]);
        Assert.Equal(0u, all[image.Extent + 2, height / 2]);
        Assert.True(all[width / 2, height - image.Extent + 12] >> 24 > all[width / 2, image.Extent - 13] >> 24);
    }

    [Fact]
    public void A_thin_line_runs_around_the_window_and_the_active_one_casts_more()
    {
        uint Alpha(bool active, bool dark, int out_)
        {
            var image = BoxShadowImage.Render(WindowShade.Layers(active, dark, 1), 36);
            var all = Drawn(image, Window);
            return all[image.Extent - out_, all.GetLength(1) / 2] >> 24;
        }

        // Beside the window's edge the line, then only the soft shadow.
        Assert.True(Alpha(true, false, 1) > Alpha(true, false, 2) + 20);
        Assert.True(Alpha(true, false, 12) > Alpha(false, false, 12));
        Assert.True(Alpha(true, true, 12) > Alpha(true, false, 12)); // darker behind it: more is needed to show
    }

    [Fact]
    public void On_a_display_of_twice_the_scale_it_is_twice_as_large()
    {
        var one = BoxShadowImage.Render(WindowShade.Layers(true, false, 1), 36);
        var two = BoxShadowImage.Render(WindowShade.Layers(true, false, 2), 72);
        Assert.InRange(two.Extent, (2 * one.Extent) - 2, 2 * one.Extent);
    }

    [Fact]
    public void A_window_smaller_than_the_picture_still_has_its_corners()
    {
        var image = BoxShadowImage.Render(WindowShade.Layers(true, false, 1), 36);
        var window = new PixelRect(0, 0, 120, 100);
        Assert.True(window.Width + (2 * image.Extent) < image.Size);
        var all = Drawn(image, window);
        Assert.Equal(0u, all[all.GetLength(0) / 2, all.GetLength(1) / 2]);
        Assert.True(all[all.GetLength(0) / 2, all.GetLength(1) - image.Extent + 4] >> 24 > 0);
    }
}
