namespace Jellyfesh.Drawing;

/// <summary>
/// Corner radii as SwiftUI draws a rounded rectangle (the macOS app, the visual reference): each
/// radius at most half the shorter side, so a full radius (r-full, 999) makes a capsule and a
/// large radius on a small element a rounded rectangle. WinUI instead keeps a corner within half
/// the width across and half the height down separately, which turns a capsule into a flat
/// ellipse; the app draws the radii from here (Theming/Corners).
/// </summary>
public static class CornerFit
{
    /// <summary>One radius for a <paramref name="width"/> by <paramref name="height"/> element: within 0 and half the shorter side.</summary>
    public static double Fit(double width, double height, double radius)
    {
        var most = Math.Max(0, Math.Min(width, height) / 2);
        return double.IsNaN(radius) ? 0 : Math.Clamp(radius, 0, most);
    }

    /// <summary>The four radii (top left, top right, bottom right, bottom left), each fitted alone.</summary>
    public static (double TopLeft, double TopRight, double BottomRight, double BottomLeft) Fit(
        double width, double height, double topLeft, double topRight, double bottomRight, double bottomLeft) =>
        (Fit(width, height, topLeft), Fit(width, height, topRight), Fit(width, height, bottomRight), Fit(width, height, bottomLeft));

    /// <summary>
    /// Whether WinUI draws this radius as part of a circle: kept within half the width across and half
    /// the height down, it is the same both ways. A square with a radius that is too large still gets a
    /// circle; a wide row with one gets the flat ellipse of v0.1.1 (the smoke test looks for those).
    /// </summary>
    public static bool IsRound(double width, double height, double radius)
    {
        var across = Math.Clamp(radius, 0, Math.Max(0, width / 2));
        var down = Math.Clamp(radius, 0, Math.Max(0, height / 2));
        return Math.Abs(across - down) < Tolerance;
    }

    /// <summary>A difference nobody sees: sizes are rounded to the screen's pixels, radii are not.</summary>
    private const double Tolerance = 0.75;
}
