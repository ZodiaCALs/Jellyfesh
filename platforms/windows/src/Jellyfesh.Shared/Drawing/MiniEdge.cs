namespace Jellyfesh.Drawing;

/// <summary>
/// A side or a corner of the mini player's window, which is dragged to change its size (ADR-0049 §1), as
/// on the Mac (MiniWindowEdge): which part of the outline the pointer is on, and the size and the place a
/// drag asks for. The sizes the window can have are the core's (ICoreClient.MiniWindowSized). Desktop
/// Lyrics' window is sized by its glass in the same way. In effective pixels, y downwards.
/// </summary>
/// <param name="Horizontal">-1 the left side, 1 the right one, 0 neither.</param>
/// <param name="Vertical">-1 the top, 1 the bottom, 0 neither.</param>
public readonly record struct MiniEdge(int Horizontal, int Vertical)
{
    /// <summary>How far inside the outline the edge reaches.</summary>
    public const double Depth = 6;

    /// <summary>How far from a side a corner begins, where the outline has no rounding.</summary>
    private const double Corner = 14;

    /// <summary>The edge at a point of a window of this size and corner radius; null inside it and out of it.</summary>
    public static MiniEdge? At(double x, double y, double width, double height, double radius)
    {
        if (Inside(x, y, width, height, radius) is not (>= 0 and <= Depth))
        {
            return null;
        }

        // On a round end the sides are where the outline runs more or less straight up and down.
        var zone = Math.Max(Corner, radius / 2);
        var horizontal = x < zone ? -1 : x > width - zone ? 1 : 0;
        var vertical = y < zone ? -1 : y > height - zone ? 1 : 0;
        return horizontal == 0 && vertical == 0 ? null : new(horizontal, vertical);
    }

    /// <summary>How far inside the outline a point is; negative out of it.</summary>
    public static double Inside(double x, double y, double width, double height, double radius)
    {
        radius = Math.Min(radius, Math.Min(width, height) / 2);
        var dx = Math.Abs(x - (width / 2)) - ((width / 2) - radius);
        var dy = Math.Abs(y - (height / 2)) - ((height / 2) - radius);
        return radius - Math.Sqrt(Square(Math.Max(dx, 0)) + Square(Math.Max(dy, 0))) - Math.Min(Math.Max(dx, dy), 0);
    }

    /// <summary>
    /// The size a drag asks for: the window as it was, the pointer moved by (<paramref name="movedX"/>,
    /// <paramref name="movedY"/>). A square window dragged by one side follows that side.
    /// </summary>
    public (double Width, double Height) Size(double width, double height, double movedX, double movedY, bool square)
    {
        var (w, h) = (width + (Horizontal * movedX), height + (Vertical * movedY));
        return !square ? (w, h) : Vertical == 0 ? (w, w) : Horizontal == 0 ? (h, h) : (w, h);
    }

    /// <summary>
    /// Where a window dragged from <paramref name="start"/> is once it is this large: the opposite side
    /// stays, and in a direction that is not dragged its middle does.
    /// </summary>
    public PixelRect Place(PixelRect start, int width, int height) => new(
        Horizontal switch { -1 => start.X + start.Width - width, 1 => start.X, _ => start.X + ((start.Width - width) / 2) },
        Vertical switch { -1 => start.Y + start.Height - height, 1 => start.Y, _ => start.Y + ((start.Height - height) / 2) },
        width,
        height);

    private static double Square(double x) => x * x;
}
