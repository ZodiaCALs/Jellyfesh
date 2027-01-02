using System.Runtime.InteropServices;
using Jellyfesh.Drawing;
using Microsoft.UI;
using Microsoft.UI.Input;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;
using Windows.Graphics;

namespace Jellyfesh.App.Platform;

/// <summary>The computer's displays, each with its scale, and where the pointer is, in the displays' own pixels.</summary>
internal static partial class Displays
{
    /// <summary>Every display there is, the main one among them.</summary>
    public static IReadOnlyList<DesktopDisplay> All()
    {
        var areas = DisplayArea.FindAll();
        var all = new List<DesktopDisplay>(areas.Count);

        // By index: the list does not enumerate in C# (microsoft-ui-xaml#6454).
        for (var i = 0; i < areas.Count; i++)
        {
            all.Add(Of(areas[i]));
        }

        return all;
    }

    /// <summary>The display a window is on.</summary>
    public static DesktopDisplay Of(WindowId window) => Of(DisplayArea.GetFromWindowId(window, DisplayAreaFallback.Primary));

    public static PixelRect Pointer() => GetCursorPos(out var at) ? new(at.X, at.Y, 1, 1) : default;

    /// <summary>Where the mouse is in a window's content, in its epx; null when Windows does not say.</summary>
    public static Windows.Foundation.Point? Pointer(XamlRoot root)
    {
        if (!GetCursorPos(out var at))
        {
            return null;
        }

        var window = AppWindow.GetFromWindowId(root.ContentIslandEnvironment.AppWindowId).Position;
        return new((at.X - window.X) / root.RasterizationScale, (at.Y - window.Y) / root.RasterizationScale);
    }

    /// <summary>
    /// Where the pointer of an event on <paramref name="element"/> is. A mouse is where Windows says; its place does not
    /// follow a finger or a pen, whose own is worked out of their place in the window, wherever that has moved to.
    /// </summary>
    public static PixelRect Pointer(PointerRoutedEventArgs e, UIElement element)
    {
        if (e.Pointer.PointerDeviceType == PointerDeviceType.Mouse)
        {
            return Pointer();
        }

        var root = element.XamlRoot;
        var at = e.GetCurrentPoint(null).Position;
        var window = AppWindow.GetFromWindowId(root.ContentIslandEnvironment.AppWindowId).Position;
        return new(window.X + (int)Math.Round(at.X * root.RasterizationScale), window.Y + (int)Math.Round(at.Y * root.RasterizationScale), 1, 1);
    }

    private static DesktopDisplay Of(DisplayArea area) => new(Rect(area.OuterBounds), Rect(area.WorkArea), Scale(area));

    private static PixelRect Rect(RectInt32 r) => new(r.X, r.Y, r.Width, r.Height);

    private static double Scale(DisplayArea area) =>
        GetDpiForMonitor(Win32Interop.GetMonitorFromDisplayId(area.DisplayId), 0, out var dpi, out _) == 0 && dpi > 0 ? dpi / 96.0 : 1;

    [StructLayout(LayoutKind.Sequential)]
    private struct Position
    {
        public int X;
        public int Y;
    }

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool GetCursorPos(out Position at);

    [LibraryImport("shcore.dll")]
    private static partial int GetDpiForMonitor(nint monitor, int kind, out uint x, out uint y);
}
