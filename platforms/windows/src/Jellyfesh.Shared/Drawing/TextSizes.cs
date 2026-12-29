namespace Jellyfesh.Drawing;

/// <summary>
/// Windows' own text size (Settings › Accessibility › Text size). WinUI makes every font larger by the rule
/// below, small ones more than large ones, and leaves a line's height as it was set: whoever sets one sets it
/// for the font as it shows.
/// </summary>
public static class TextSizes
{
    /// <summary>How large WinUI shows a font of <paramref name="size"/> epx at Windows' <paramref name="factor"/> (1 to 2.25).</summary>
    public static double Shown(double size, double factor) =>
        size + (Math.Max(18 - (Math.E * Math.Log(Math.Max(size, 1))), 0) * (factor - 1));
}
