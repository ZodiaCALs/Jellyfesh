namespace Jellyfesh.Drawing;

/// <summary>What Windows is told a point of the main window is (WM_NCHITTEST), by Windows' own numbers.</summary>
public enum WindowPart
{
    Content = 1,
    Title = 2,
    Minimise = 8,
    Maximise = 9,
    Left = 10,
    Right = 11,
    Top = 12,
    TopLeft = 13,
    TopRight = 14,
    Bottom = 15,
    BottomLeft = 16,
    BottomRight = 17,
    Close = 20,
}

/// <summary>
/// The main window's outline (docs/windows.md, "The window's corners"). The panels inside stand
/// <see cref="Gap"/> from the window's edges with round corners of their own, so the window's corners are
/// concentric with them: the panel's radius and the gap. The app draws that outline itself, and so says
/// where the window is sized: along the whole outline, the clear corners outside it included, and
/// diagonally on most of each corner's arc. Lengths are of one kind throughout, effective pixels or a
/// display's own, y downwards.
/// </summary>
public static class WindowOutline
{
    /// <summary>Between the window's edges and the panels in it (space.s3).</summary>
    public const double Gap = 12;

    /// <summary>How far inside the outline the window is sized by it.</summary>
    public const double Grip = 6;

    /// <summary>How far from a side a corner begins where the outline has no rounding, as on Windows' own windows.</summary>
    private const double Corner = 16;

    /// <summary>The least room a round button in a corner leaves to the arc.</summary>
    private const double Clear = 6;

    /// <summary>The height of the steps a corner's arc is covered in (<see cref="Grips"/>).</summary>
    private const int Step = 3;

    /// <summary>The window's corner radius around panels of corner radius <paramref name="panel"/>.</summary>
    public static double Radius(double panel) => Math.Max(0, panel) + Gap;

    /// <summary>The side or corner a point sizes the window by; null further inside.</summary>
    /// <param name="x">From the window's left edge.</param>
    /// <param name="y">From its top edge.</param>
    /// <param name="width">The window's width.</param>
    /// <param name="height">The window's height.</param>
    /// <param name="radius">Its corner radius; 0 while it is square.</param>
    /// <param name="scale">How many of these lengths' units an effective pixel is.</param>
    public static WindowPart? EdgeAt(double x, double y, double width, double height, double radius, double scale = 1)
    {
        if (MiniEdge.Inside(x, y, width, height, radius) > Grip * scale)
        {
            return null;
        }

        var zone = Math.Max(Corner * scale, radius * 0.75);
        var (left, right, top, bottom) = (x < zone, x > width - zone, y < zone, y > height - zone);
        return (left, right, top, bottom) switch
        {
            (true, _, true, _) => WindowPart.TopLeft,
            (_, true, true, _) => WindowPart.TopRight,
            (true, _, _, true) => WindowPart.BottomLeft,
            (_, true, _, true) => WindowPart.BottomRight,
            (true, _, _, _) => WindowPart.Left,
            (_, true, _, _) => WindowPart.Right,
            (_, _, true, _) => WindowPart.Top,
            _ => WindowPart.Bottom,
        };
    }

    /// <summary>
    /// Rectangles that together cover every point <see cref="EdgeAt"/> has an answer for, and as little else as
    /// steps along the arcs allow: what is below them does not see the pointer there.
    /// </summary>
    public static IReadOnlyList<PixelRect> Grips(int width, int height, double radius, double scale = 1)
    {
        var grip = (int)Math.Ceiling(Grip * scale);
        if (width <= 2 * grip || height <= 2 * grip)
        {
            return [new(0, 0, Math.Max(0, width), Math.Max(0, height))];
        }

        var grips = new List<PixelRect>
        {
            new(0, 0, width, grip),
            new(0, height - grip, width, grip),
            new(0, grip, grip, height - (2 * grip)),
            new(width - grip, grip, grip, height - (2 * grip)),
        };
        radius = Math.Min(radius, Math.Min(width, height) / 2.0);
        var step = Math.Max(1, (int)Math.Round(Step * scale));
        for (var y = grip; y < radius; y += step)
        {
            // The arc's own grip in this step, widest at the step's far side from the middle.
            var (inner, down) = (radius - (Grip * scale), radius - y);
            var across = (int)Math.Ceiling(radius - (down < inner ? Math.Sqrt((inner * inner) - (down * down)) : 0));
            if (across <= grip)
            {
                break;
            }

            var tall = Math.Min(step, (height / 2) - y);
            if (tall <= 0)
            {
                break;
            }

            grips.Add(new(grip, y, across - grip, tall));
            grips.Add(new(width - across, y, across - grip, tall));
            grips.Add(new(grip, height - y - tall, across - grip, tall));
            grips.Add(new(width - across, height - y - tall, across - grip, tall));
        }

        return grips;
    }

    /// <summary>
    /// What of a square a round button in it takes, in rectangles: all of the square in the window's corner would
    /// take that from the window, whose size it changes.
    /// </summary>
    public static PixelRect[] Disc(PixelRect square)
    {
        // Rectangles whose corners are on the circle, one every ten degrees of it.
        var discs = new PixelRect[9];
        for (var i = 0; i < discs.Length; i++)
        {
            var (sin, cos) = Math.SinCos((5 + (10 * i)) * Math.PI / 180);
            var (across, down) = ((int)Math.Round(square.Width * (1 - cos) / 2), (int)Math.Round(square.Height * (1 - sin) / 2));
            discs[i] = new(square.X + across, square.Y + down, square.Width - (2 * across), square.Height - (2 * down));
        }

        return discs;
    }

    /// <summary>
    /// How far from the window's side a round button of the title bar stands, <paramref name="side"/> across with
    /// its middle <paramref name="middle"/> below the window's top: the panels' gap, or more where a larger corner
    /// would come closer to it than it may.
    /// </summary>
    public static double ButtonInset(double radius, double side, double middle)
    {
        var half = side / 2;
        var reach = radius - half - Clear;
        var down = Math.Max(0, radius - middle);
        return reach <= down ? Math.Max(Gap, radius - half) : Math.Max(Gap, radius - Math.Sqrt((reach * reach) - (down * down)) - half);
    }

    /// <summary>
    /// How far from both sides of a corner a round button <paramref name="side"/> across stands:
    /// <paramref name="gap"/>, or more where a larger corner would come closer to it than it may.
    /// </summary>
    public static double CornerInset(double radius, double side, double gap)
    {
        var half = side / 2;
        return Math.Max(gap, radius - half - (Math.Max(0, radius - half - Clear) / Math.Sqrt(2)));
    }

    /// <summary>
    /// A square with the outline's four corners in it, in one colour with smooth edges: what the window's own
    /// surface shows under its content is put together from it.
    /// </summary>
    /// <param name="pixels">Its pixels, BGRA with the colours multiplied by the alpha, from the top row.</param>
    /// <param name="side">Its side; at least twice the radius.</param>
    /// <param name="radius">The corners' radius, in the same pixels.</param>
    /// <param name="colour">0xRRGGBB.</param>
    public static void Fill(Span<uint> pixels, int side, double radius, uint colour)
    {
        var (red, green, blue) = ((colour >> 16) & 0xFF, (colour >> 8) & 0xFF, colour & 0xFF);
        for (var y = 0; y < side; y++)
        {
            for (var x = 0; x < side; x++)
            {
                var alpha = (uint)Math.Round(255 * Math.Clamp(MiniEdge.Inside(x + 0.5, y + 0.5, side, side, radius) + 0.5, 0, 1));
                pixels[(y * side) + x] = (alpha << 24) | (Part(red, alpha) << 16) | (Part(green, alpha) << 8) | Part(blue, alpha);
            }
        }

        static uint Part(uint value, uint alpha) => ((value * alpha) + 127) / 255;
    }
}
