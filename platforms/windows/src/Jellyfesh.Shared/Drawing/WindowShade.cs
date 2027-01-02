using Jellyfesh.Core;

namespace Jellyfesh.Drawing;

/// <summary>
/// The main window's shadow (docs/windows.md, "The window's corners"). Windows draws one only for its own
/// frame, so the app draws it: a picture of the shadow around a small window of the same corners
/// (<see cref="BoxShadowImage"/>), whose middle stands for the straight part of every side, shown in four
/// strips around the window so that no picture as large as the window is kept. It falls on the desktop and on
/// other apps' windows, so it is black whatever the theme's colour is; its first layer is the thin dark line
/// that keeps a light window apart from a light page behind it.
/// </summary>
public static class WindowShade
{
    /// <summary>The layers for a window that is the active one or not, on a display of this scale, in its pixels.</summary>
    public static IReadOnlyList<BoxShadowLayer> Layers(bool active, bool dark, double scale)
    {
        BoxShadowLayer Layer(double down, double blur, double spread, double alpha) =>
            new(0, down * scale, blur * scale, spread * scale, new Rgba(0, 0, 0, (byte)Math.Round(alpha * 255)));
        var line = new BoxShadowLayer(0, 0, 0, Math.Max(1, Math.Round(scale)), new Rgba(0, 0, 0, (byte)(dark ? 92 : 31)));
        return active
            ? [line, Layer(2, 16, 0, dark ? 0.30 : 0.16), Layer(22, 56, -6, dark ? 0.52 : 0.34)]
            : [line, Layer(1, 8, 0, dark ? 0.18 : 0.09), Layer(12, 32, -6, dark ? 0.34 : 0.20)];
    }

    /// <summary>The strips above, below, left and right of a window at <paramref name="window"/>: together all of the shadow, none of it twice.</summary>
    public static PixelRect[] Strips(BoxShadowImage image, PixelRect window)
    {
        ArgumentNullException.ThrowIfNull(image);
        var (out_, in_) = (image.Extent, image.Inset - image.Extent); // past the window, and as far into it as its corners reach
        var sides = Math.Max(0, window.Height - (2 * in_));
        return
        [
            new(window.X - out_, window.Y - out_, window.Width + (2 * out_), out_ + in_),
            new(window.X - out_, window.Y + window.Height - in_, window.Width + (2 * out_), out_ + in_),
            new(window.X - out_, window.Y + in_, out_, sides),
            new(window.X + window.Width, window.Y + in_, out_, sides),
        ];
    }

    /// <summary>Draws the part of the window's shadow that <paramref name="strip"/> shows into <paramref name="pixels"/>, premultiplied BGRA rows of <paramref name="stride"/> pixels from the top.</summary>
    public static void Draw(BoxShadowImage image, PixelRect window, PixelRect strip, Span<uint> pixels, int stride)
    {
        ArgumentNullException.ThrowIfNull(image);
        var from = System.Runtime.InteropServices.MemoryMarshal.Cast<byte, uint>(image.Pixels);
        var (width, height) = (window.Width + (2 * image.Extent), window.Height + (2 * image.Extent));
        var (left, top) = (strip.X - window.X + image.Extent, strip.Y - window.Y + image.Extent);
        var half = image.Size / 2;
        for (var y = 0; y < strip.Height; y++)
        {
            var row = from.Slice(At(top + y, height, image.Size) * image.Size, image.Size);
            var to = pixels.Slice(y * stride, strip.Width);

            // The picture's first half, its middle column as often as it takes, its second half.
            var x = 0;
            for (; x < to.Length && left + x < half; x++)
            {
                to[x] = row[At(left + x, width, image.Size)];
            }

            var middle = Math.Min(to.Length, width - half - left);
            if (middle > x)
            {
                to[x..middle].Fill(row[half]);
                x = middle;
            }

            for (; x < to.Length; x++)
            {
                to[x] = row[At(left + x, width, image.Size)];
            }
        }
    }

    /// <summary>Where a line of the shadow is in its picture: counted from the nearer end, and in between the middle.</summary>
    private static int At(int line, int length, int size)
    {
        var half = size / 2;
        return length <= size
            ? Math.Clamp(line < length / 2 ? line : size - (length - line), 0, size - 1) // a window smaller than the picture's
            : line < half ? line : line >= length - half ? size - (length - line) : half;
    }
}
