using Jellyfesh.Drawing;
using Windows.UI.ViewManagement;

namespace Jellyfesh.App.Theming;

/// <summary>Windows' own text size, for the heights of lines, which WinUI does not make larger with the font (TextSizes).</summary>
internal static class TextScale
{
    private static readonly UISettings Settings = new();

    /// <summary>How large a font of <paramref name="size"/> epx shows now.</summary>
    public static double Shown(double size) => TextSizes.Shown(size, Settings.TextScaleFactor);
}
