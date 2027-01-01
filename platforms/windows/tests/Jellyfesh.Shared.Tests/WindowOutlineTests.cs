using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// The main window's outline (docs/windows.md, "The window's corners"): corners concentric with the panels', the
/// window sized along the whole outline, and round buttons that keep clear of a corner.
/// </summary>
public class WindowOutlineTests
{
    [Fact]
    public void The_windows_corners_are_the_panels_and_the_gap_between_them()
    {
        Assert.Equal(ShellLayout.S3, WindowOutline.Gap);
        Assert.Equal(36, WindowOutline.Radius(24)); // r-2xl at the standard Corners
        Assert.Equal(12, WindowOutline.Radius(0));
        Assert.Equal(60, WindowOutline.Radius(48)); // Customize's roundest
        Assert.Equal(12, WindowOutline.Radius(-4));
    }

    [Theory]
    [InlineData(600, 3, WindowPart.Top)]
    [InlineData(600, 797, WindowPart.Bottom)]
    [InlineData(2, 400, WindowPart.Left)]
    [InlineData(1197, 400, WindowPart.Right)]
    // On the arc itself, and in the clear corner outside it.
    [InlineData(11, 11, WindowPart.TopLeft)]
    [InlineData(1, 1, WindowPart.TopLeft)]
    [InlineData(1189, 11, WindowPart.TopRight)]
    [InlineData(1199, 0, WindowPart.TopRight)]
    [InlineData(11, 789, WindowPart.BottomLeft)]
    [InlineData(1189, 789, WindowPart.BottomRight)]
    // Where the arc runs almost straight, the side.
    [InlineData(1, 31, WindowPart.Left)]
    [InlineData(31, 1, WindowPart.Top)]
    public void The_outline_sizes_the_window(double x, double y, WindowPart part) =>
        Assert.Equal(part, WindowOutline.EdgeAt(x, y, 1200, 800, 36));

    [Theory]
    [InlineData(7, 400)]
    [InlineData(600, 7)]
    [InlineData(600, 400)]
    [InlineData(16, 16)] // inside the arc, where a square window's corner would not be reached either
    [InlineData(1184, 784)]
    public void Further_in_is_the_content(double x, double y) =>
        Assert.Null(WindowOutline.EdgeAt(x, y, 1200, 800, 36));

    [Fact]
    public void A_square_window_has_corners_of_16()
    {
        Assert.Equal(WindowPart.TopLeft, WindowOutline.EdgeAt(3, 15, 1200, 800, 0));
        Assert.Equal(WindowPart.Left, WindowOutline.EdgeAt(3, 17, 1200, 800, 0));
        Assert.Equal(WindowPart.BottomRight, WindowOutline.EdgeAt(1185, 797, 1200, 800, 0));
        Assert.Null(WindowOutline.EdgeAt(10, 10, 1200, 800, 0));

        // On a display of 150 % the same lengths are half as many pixels more.
        Assert.Equal(WindowPart.TopLeft, WindowOutline.EdgeAt(3, 23, 1800, 1200, 0, 1.5));
        Assert.Equal(WindowPart.Top, WindowOutline.EdgeAt(900, 9, 1800, 1200, 0, 1.5));
        Assert.Null(WindowOutline.EdgeAt(900, 10, 1800, 1200, 0, 1.5));
    }

    [Theory]
    [InlineData(1200, 800, 36, 1)]
    [InlineData(1200, 800, 12, 1)]
    [InlineData(1200, 800, 0, 1)]
    [InlineData(1800, 1201, 54, 1.5)]
    [InlineData(700, 945, 105, 1.75)]
    public void The_grips_cover_the_outline_and_little_else(int width, int height, double radius, double scale)
    {
        var grips = WindowOutline.Grips(width, height, radius, scale);
        var most = 6 * Math.Max(1, scale);
        for (var y = 0; y < height; y++)
        {
            // All of the top and the bottom, and beside them only what is near the sides.
            var step = y < radius + 8 || y > height - radius - 8 ? 1 : 7;
            for (var x = 0; x < width; x += x < radius + 8 || x > width - radius - 8 ? 1 : step * 5)
            {
                var covered = grips.Any(g => x >= g.X && x < g.X + g.Width && y >= g.Y && y < g.Y + g.Height);
                var (px, py) = (x + 0.5, y + 0.5);
                if (WindowOutline.EdgeAt(px, py, width, height, radius, scale) is not null)
                {
                    Assert.True(covered, $"{x},{y} sizes the window and is not covered");
                }
                else if (covered)
                {
                    Assert.True(MiniEdge.Inside(px, py, width, height, radius) < (6 * scale) + most, $"{x},{y} is covered, far inside");
                }
            }
        }

        // None of them reaches out of the window.
        Assert.All(grips, g => Assert.True(g is { X: >= 0, Y: >= 0, Width: > 0, Height: > 0 } && g.X + g.Width <= width && g.Y + g.Height <= height, $"{g}"));
        Assert.True(grips.Count < 80, $"{grips.Count} rectangles");
    }

    [Fact]
    public void A_window_too_small_to_have_an_inside_is_all_grip() =>
        Assert.Equal([new PixelRect(0, 0, 10, 300)], WindowOutline.Grips(10, 300, 36));

    [Fact]
    public void A_round_buttons_disc_leaves_the_windows_corner_alone()
    {
        // Back, 36 across, 12 from the left and 10 from the top.
        var disc = WindowOutline.Disc(new(12, 10, 36, 36));
        bool Has(double x, double y) => disc.Any(r => x >= r.X && x < r.X + r.Width && y >= r.Y && y < r.Y + r.Height);
        Assert.False(Has(12.5, 12.5)); // on the window's arc
        Assert.Equal(WindowPart.TopLeft, WindowOutline.EdgeAt(12.5, 12.5, 1200, 800, 36));
        for (var y = 0.5; y < 60; y++)
        {
            for (var x = 0.5; x < 60; x++)
            {
                var from = Math.Sqrt(((x - 30) * (x - 30)) + ((y - 28) * (y - 28)));
                Assert.True(from > 16 || Has(x, y), $"{x},{y} is on the button and not its");
                Assert.True(from < 19 || !Has(x, y), $"{x},{y} is not on the button");
            }
        }
    }

    [Fact]
    public void A_round_button_in_the_corner_keeps_clear_of_it()
    {
        // At the standard Corners and below: the panels' distance.
        Assert.Equal(12, WindowOutline.ButtonInset(0, 32, 28));
        Assert.Equal(12, WindowOutline.ButtonInset(12, 32, 28));
        Assert.Equal(12, WindowOutline.ButtonInset(36, 32, 28));
        Assert.Equal(12, WindowOutline.ButtonInset(36, 36, 28));

        // In a rounder corner it moves in until the arc is 6 away, all round.
        foreach (var radius in new[] { 42.0, 48, 54, 60 })
        {
            foreach (var side in new[] { 32.0, 36 })
            {
                foreach (var middle in new[] { 28.0, 40 })
                {
                    var inset = WindowOutline.ButtonInset(radius, side, middle);
                    Assert.True(inset >= 12);
                    for (var degrees = 0; degrees < 360; degrees += 5)
                    {
                        var angle = degrees * Math.PI / 180;
                        var (x, y) = (inset + (side / 2) + (side / 2 * Math.Cos(angle)), middle + (side / 2 * Math.Sin(angle)));
                        Assert.True(MiniEdge.Inside(x, y, 1200, 800, radius) >= 5.9, $"radius {radius}, side {side}, middle {middle}: {degrees}°");
                    }
                }
            }
        }
    }

    [Fact]
    public void A_round_button_in_a_corner_of_glass_keeps_clear_of_both_its_sides()
    {
        // Desktop Lyrics' buttons, 28 across: 8 from the sides at the standard Corners, further in rounder ones.
        Assert.Equal(8, WindowOutline.CornerInset(0, 28, 8));
        Assert.Equal(8, WindowOutline.CornerInset(24, 28, 8));
        foreach (var radius in new[] { 30.0, 36, 48 })
        {
            var inset = WindowOutline.CornerInset(radius, 28, 8);
            for (var degrees = 0; degrees < 360; degrees += 5)
            {
                var (sin, cos) = Math.SinCos(degrees * Math.PI / 180);
                Assert.True(MiniEdge.Inside(inset + 14 + (14 * cos), inset + 14 + (14 * sin), 900, 150, radius) >= 5.9, $"radius {radius}: {degrees}°");
            }
        }
    }

    [Fact]
    public void The_ground_under_the_content_has_the_outlines_corners()
    {
        const int side = 40;
        var pixels = new uint[side * side];
        WindowOutline.Fill(pixels, side, 19, 0x4080C0);
        uint At(int x, int y) => pixels[(y * side) + x];

        // All of the colour in the middle, up to the sides between the corners, and nothing in the corners.
        Assert.Equal(0xFF4080C0, At(20, 20));
        Assert.Equal(0xFF4080C0, At(20, 0));
        Assert.Equal(0xFF4080C0, At(0, 19));
        Assert.Equal(0u, At(0, 0));
        Assert.Equal(0u, At(side - 1, side - 1));

        // Between them smooth, the colour never stronger than its alpha, and the same in all four.
        Assert.Contains(pixels, p => (p >> 24) is > 40 and < 215);
        Assert.All(pixels, p => Assert.True((p & 0xFF) <= p >> 24 && ((p >> 16) & 0xFF) <= p >> 24));
        for (var y = 0; y < side; y++)
        {
            for (var x = 0; x < side; x++)
            {
                Assert.Equal(At(x, y), At(side - 1 - x, y));
                Assert.Equal(At(x, y), At(x, side - 1 - y));
            }
        }
    }
}
