using Jellyfesh.Core;

namespace Jellyfesh.Drawing;

/// <summary>One layer of a box shadow (CSS's box-shadow; Misty's elevation tokens): offset, blur and spread in epx, and its colour.</summary>
public readonly record struct BoxShadowLayer(double OffsetX, double OffsetY, double Blur, double Spread, Rgba Color);

/// <summary>
/// A box shadow drawn once into a small nine-grid image, as the web's box-shadow draws it: each layer
/// a rounded rectangle offset, grown by its spread and blurred (a Gaussian of half the blur radius,
/// three box passes), the layers composited in order. Nothing is drawn under the element itself, so
/// a translucent glass surface over it never shows its own shadow through it. The glass surfaces
/// use it instead of a projected ThemeShadow, which in-app acrylic does not take safely (v0.0.10).
/// The image is <see cref="Size"/> px square, premultiplied BGRA; the element's rectangle sits
/// <see cref="Extent"/> px in from each side, and a nine-grid of <see cref="Inset"/> px stretches it
/// to any size.
/// </summary>
public sealed record BoxShadowImage(int Size, int Extent, int Inset, byte[] Pixels)
{
    /// <summary>Draws <paramref name="layers"/> around a rounded rectangle of corner radius <paramref name="radius"/> (epx, 1 px each).</summary>
    public static BoxShadowImage Render(IReadOnlyList<BoxShadowLayer> layers, double radius)
    {
        var r = Math.Max(0, (int)Math.Round(radius));
        var extent = 1 + (int)Math.Ceiling(layers.Select(l => l.Blur + Math.Max(0, l.Spread) + Math.Max(Math.Abs(l.OffsetX), Math.Abs(l.OffsetY))).DefaultIfEmpty(0).Max());

        // The element's rectangle, long enough that its straight edges' middles are clear of the
        // corners' shadows: the nine-grid stretches those middles.
        var core = (2 * r) + (2 * extent) + 2;
        var size = core + (2 * extent);
        var red = new float[size * size];
        var green = new float[size * size];
        var blue = new float[size * size];
        var alpha = new float[size * size];
        foreach (var layer in layers)
        {
            var mask = new float[size * size];
            var grow = layer.Spread;
            var x0 = extent + layer.OffsetX - grow;
            var y0 = extent + layer.OffsetY - grow;
            var w = core + (2 * grow);
            var h = core + (2 * grow);
            var lr = Math.Max(0, r + grow);
            for (var y = 0; y < size; y++)
            {
                for (var x = 0; x < size; x++)
                {
                    mask[(y * size) + x] = Coverage(x + 0.5, y + 0.5, x0, y0, w, h, lr);
                }
            }

            Blur(mask, size, layer.Blur / 2);
            var c = layer.Color;
            var ca = c.A / 255f;
            for (var i = 0; i < mask.Length; i++)
            {
                // Source-over: this layer over the ones before it (premultiplied).
                var a = mask[i] * ca;
                red[i] = (c.R / 255f * a) + (red[i] * (1 - a));
                green[i] = (c.G / 255f * a) + (green[i] * (1 - a));
                blue[i] = (c.B / 255f * a) + (blue[i] * (1 - a));
                alpha[i] = a + (alpha[i] * (1 - a));
            }
        }

        var pixels = new byte[size * size * 4];
        for (var y = 0; y < size; y++)
        {
            for (var x = 0; x < size; x++)
            {
                var i = (y * size) + x;

                // Clear under the element itself (its own anti-aliased edge kept).
                var keep = 1 - Coverage(x + 0.5, y + 0.5, extent, extent, core, core, r);
                pixels[(i * 4) + 0] = ToByte(blue[i] * keep);
                pixels[(i * 4) + 1] = ToByte(green[i] * keep);
                pixels[(i * 4) + 2] = ToByte(red[i] * keep);
                pixels[(i * 4) + 3] = ToByte(alpha[i] * keep);
            }
        }

        return new BoxShadowImage(size, extent, extent + r + 1, pixels);
    }

    /// <summary>How much of the pixel centred at (<paramref name="px"/>, <paramref name="py"/>) a rounded rectangle covers (0 to 1).</summary>
    internal static float Coverage(double px, double py, double x, double y, double w, double h, double radius)
    {
        if (w <= 0 || h <= 0)
        {
            return 0;
        }

        var rr = Math.Min(radius, Math.Min(w, h) / 2);
        var cx = Math.Clamp(px, x + rr, x + w - rr);
        var cy = Math.Clamp(py, y + rr, y + h - rr);
        var inside = px >= x && px <= x + w && py >= y && py <= y + h;
        double distance;
        if ((px >= x + rr && px <= x + w - rr) || (py >= y + rr && py <= y + h - rr))
        {
            // Beside a straight edge: the distance to the nearest edge (negative inside).
            var dx = Math.Max(x - px, px - (x + w));
            var dy = Math.Max(y - py, py - (y + h));
            distance = inside ? Math.Max(dx, dy) : Math.Max(Math.Max(dx, 0), Math.Max(dy, 0));
        }
        else
        {
            // In a corner's square: the distance to the corner's arc.
            distance = Math.Sqrt(((px - cx) * (px - cx)) + ((py - cy) * (py - cy))) - rr;
        }

        return (float)Math.Clamp(0.5 - distance, 0, 1);
    }

    /// <summary>A Gaussian of <paramref name="sigma"/> px, as three box blurs each way.</summary>
    private static void Blur(float[] image, int size, double sigma)
    {
        if (sigma < 0.5)
        {
            return;
        }

        // Box widths for three passes (W3C's filter effects approximation).
        var d = (int)Math.Floor((sigma * 3 * Math.Sqrt(2 * Math.PI) / 4) + 0.5);
        var half = Math.Max(1, d / 2);
        var scratch = new float[image.Length];
        for (var pass = 0; pass < 3; pass++)
        {
            BoxPass(image, scratch, size, half, horizontal: true);
            BoxPass(scratch, image, size, half, horizontal: false);
        }
    }

    private static void BoxPass(float[] from, float[] to, int size, int half, bool horizontal)
    {
        var width = (2 * half) + 1;
        for (var line = 0; line < size; line++)
        {
            float sum = 0;
            for (var k = -half; k <= half; k++)
            {
                sum += Sample(from, size, line, k, horizontal);
            }

            for (var i = 0; i < size; i++)
            {
                to[horizontal ? (line * size) + i : (i * size) + line] = sum / width;
                sum += Sample(from, size, line, i + half + 1, horizontal) - Sample(from, size, line, i - half, horizontal);
            }
        }
    }

    private static float Sample(float[] image, int size, int line, int i, bool horizontal) =>
        i < 0 || i >= size ? 0 : image[horizontal ? (line * size) + i : (i * size) + line];

    private static byte ToByte(float value) => (byte)Math.Clamp((int)Math.Round(value * 255), 0, 255);
}
