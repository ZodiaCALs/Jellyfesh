namespace Jellyfesh.Drawing;

/// <summary>
/// How large a picture is decoded: as large as it is shown on the sharpest screen there is, and no larger, as its pixels are
/// four bytes each, here and on the graphics card. In steps, so that a cover that grows with its column by a few pixels
/// needs no other picture, and the rows of two lists share theirs.
/// </summary>
public static class PictureSize
{
    /// <summary>The step up to <see cref="Small"/> pixels, and the one above.</summary>
    private const int Fine = 16;
    private const int Coarse = 64;
    private const int Small = 128;

    /// <summary>The side of the picture, in pixels, for a place of <paramref name="side"/> epx on a screen of this scale.</summary>
    public static int Pixels(double side, double scale)
    {
        var shown = Math.Max(1, side * Math.Max(1, scale));
        var step = shown <= Small ? Fine : Coarse;
        return (int)Math.Ceiling(shown / step) * step;
    }

    /// <summary>What a decoded picture takes (bytes).</summary>
    public static long Bytes(int pixels) => 4L * pixels * pixels;
}
