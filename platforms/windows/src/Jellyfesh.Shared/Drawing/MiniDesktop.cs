using Jellyfesh.Core;

namespace Jellyfesh.Drawing;

/// <summary>A rectangle of the desktop in the displays' own pixels, y downwards.</summary>
public readonly record struct PixelRect(int X, int Y, int Width, int Height)
{
    internal int Right => X + Width;

    internal int Bottom => Y + Height;

    /// <summary>How many pixels two rectangles share.</summary>
    public long Shared(PixelRect other) =>
        Math.Max(0L, Math.Min(Right, other.Right) - Math.Max(X, other.X)) * Math.Max(0L, Math.Min(Bottom, other.Bottom) - Math.Max(Y, other.Y));

    /// <summary>How far apart they are, squared; 0 when they touch.</summary>
    internal long Apart(PixelRect other)
    {
        long x = Math.Max(0, Math.Max(other.X - Right, X - other.Right));
        long y = Math.Max(0, Math.Max(other.Y - Bottom, Y - other.Bottom));
        return (x * x) + (y * y);
    }
}

/// <summary>A display: all of it, the part windows may use, and its scale (1.5 for 150 %).</summary>
public readonly record struct DesktopDisplay(PixelRect Bounds, PixelRect Work, double Scale);

/// <summary>
/// The displays for the mini player's window (ADR-0049 §2). Windows places windows in the displays' own
/// pixels, and each display has a scale of its own; the core's geometry (ICoreClient.MiniWindow…) is in
/// effective pixels in one space. That space here is the one of the display the window is on: every
/// display is measured at that display's scale, so displays that touch still do, and the window's own
/// lengths are the core's. Pure: the window gives it the displays there are.
/// </summary>
public sealed class MiniDesktop(ICoreClient core, IReadOnlyList<DesktopDisplay> displays)
{
    /// <summary>The scale of the display the window is on: the one it shares most with, or the nearest.</summary>
    public double ScaleAt(PixelRect window)
    {
        var best = displays.OrderByDescending(d => d.Bounds.Shared(window)).ThenBy(d => d.Bounds.Apart(window)).FirstOrDefault();
        return best.Scale > 0 ? best.Scale : 1;
    }

    /// <summary>Any of the window is on a display: its display is still there.</summary>
    public bool Shows(PixelRect window) => displays.Any(d => d.Bounds.Shared(window) > 0);

    /// <summary>Where the window opens the first time, on <paramref name="display"/>.</summary>
    public PixelRect FirstPlace(MiniWindow window, DesktopDisplay display)
    {
        ArgumentNullException.ThrowIfNull(window);
        return Pixels(core.MiniWindowFirstPlace(window.Width, window.Height, Screen(display, display.Scale)), display.Scale);
    }

    /// <summary>The window at <paramref name="place"/> with the size it has now: it grows into the screen.</summary>
    public PixelRect Resized(PixelRect place, MiniWindow window)
    {
        ArgumentNullException.ThrowIfNull(window);
        var scale = ScaleAt(place);
        var now = Effective(place, scale);
        return Math.Abs(now.Width - window.Width) < 0.5 && Math.Abs(now.Height - window.Height) < 0.5 && Shows(place)
            ? Pixels(now with { Width = window.Width, Height = window.Height }, scale)
            : Pixels(core.MiniWindowResized(now, window.Width, window.Height, Screens(scale)), scale);
    }

    /// <summary>Where a window dropped at <paramref name="place"/> shows, hides and leaves its tab; null clear of every edge it can hide at.</summary>
    public MiniDock? Dock(PixelRect place)
    {
        var scale = ScaleAt(place);
        return core.MiniWindowDock(Effective(place, scale), Screens(scale)) is { } dock
            ? new(dock.Edge, Pixels(dock.Shown, scale), Pixels(dock.Hidden, scale), Pixels(dock.Tab, scale))
            : null;
    }

    private WindowScreen[] Screens(double scale) => [.. displays.Select(d => Screen(d, scale))];

    private static WindowScreen Screen(DesktopDisplay display, double scale) =>
        new(Effective(display.Bounds, scale), Effective(display.Work, scale));

    internal static WindowRect Effective(PixelRect r, double scale) =>
        new((float)(r.X / scale), (float)(r.Y / scale), (float)(r.Width / scale), (float)(r.Height / scale));

    internal static PixelRect Pixels(WindowRect r, double scale) => new(
        (int)Math.Round(r.X * scale, MidpointRounding.AwayFromZero),
        (int)Math.Round(r.Y * scale, MidpointRounding.AwayFromZero),
        (int)Math.Round(r.Width * scale, MidpointRounding.AwayFromZero),
        (int)Math.Round(r.Height * scale, MidpointRounding.AwayFromZero));
}

/// <summary>Where the mini player is while it is kept at an edge, in the displays' pixels (<see cref="WindowDock"/>).</summary>
public sealed record MiniDock(WindowEdge Edge, PixelRect Shown, PixelRect Hidden, PixelRect Tab);
