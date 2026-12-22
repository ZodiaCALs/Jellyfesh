namespace Jellyfesh.Drawing;

/// <summary>
/// Clips a polygon to one side of a line (Sutherland–Hodgman against one edge): Settings' System
/// picture shows the dark window in the half below its diagonal, as macOS masks it (DiagonalHalf),
/// with shapes only, since WinUI clips elements to rectangles.
/// </summary>
public static class HalfPlane
{
    /// <summary>
    /// The part of <paramref name="polygon"/> (points in order) where the cross product of
    /// (<paramref name="to"/> − <paramref name="from"/>) and (point − <paramref name="from"/>) is
    /// zero or more: from a picture's bottom-left corner to its top-right one, the triangle below
    /// that diagonal. Empty when nothing is left.
    /// </summary>
    public static IReadOnlyList<(double X, double Y)> Clip(IReadOnlyList<(double X, double Y)> polygon, (double X, double Y) from, (double X, double Y) to)
    {
        double Side((double X, double Y) p) => ((to.X - from.X) * (p.Y - from.Y)) - ((to.Y - from.Y) * (p.X - from.X));
        var kept = new List<(double X, double Y)>();
        for (var i = 0; i < polygon.Count; i++)
        {
            var current = polygon[i];
            var next = polygon[(i + 1) % polygon.Count];
            var a = Side(current);
            var b = Side(next);
            if (a >= 0)
            {
                kept.Add(current);
            }

            // Crossing strictly from one side to the other (a point on the line is kept once, above).
            if ((a > 0 && b < 0) || (a < 0 && b > 0))
            {
                var t = a / (a - b);
                kept.Add((current.X + (t * (next.X - current.X)), current.Y + (t * (next.Y - current.Y))));
            }
        }

        return kept.Count >= 3 ? kept : [];
    }

    /// <summary>A rectangle's corners in order, for <see cref="Clip"/>.</summary>
    public static IReadOnlyList<(double X, double Y)> Rect(double x, double y, double width, double height) =>
        [(x, y), (x + width, y), (x + width, y + height), (x, y + height)];
}
