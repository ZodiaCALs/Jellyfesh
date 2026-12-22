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
}
