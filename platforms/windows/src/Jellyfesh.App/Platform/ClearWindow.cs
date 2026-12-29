using System.Runtime.InteropServices;
using Microsoft.UI.Composition;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using WinRT.Interop;

namespace Jellyfesh.App.Platform;

/// <summary>
/// A window that is only what its content draws (the mini player and its tab, ADR-0049): no frame, no
/// shadow, and clear wherever the content draws nothing, so that the content gives it its outline, with
/// smooth edges. WinUI leaves the content's background clear once the window has a system backdrop, here
/// one that draws nothing; behind it is the window's own surface, which is painted with GDI's black, whose
/// alpha is 0, and Windows' compositor blends by that alpha as soon as the window asks for blur (of an
/// empty region: none is drawn).
/// </summary>
internal static unsafe partial class ClearWindow
{
    private const uint EraseBackground = 0x0014;
    private const uint MinMaxInfo = 0x0024;
    private const uint SettingChange = 0x001A;
    private const uint DisplayChange = 0x007E;
    private const uint CompositionChanged = 0x031E;
    private const uint FrameSize = 0x0083;
    private const uint FramePaint = 0x0085;
    private const uint FrameActivate = 0x0086;
    private const int BlackBrush = 4;
    private const uint NoFrameRendering = 2;
    private const uint CornerPreference = 33;
    private const uint BorderColor = 34;

    /// <summary>The displays, or the part of them windows may use, have changed: raised for every window made here that is open.</summary>
    public static event Action? DisplaysChanged;

    /// <summary>Makes <paramref name="window"/> one, and keeps it from taking the keyboard when it is clicked.</summary>
    public static void Make(Window window)
    {
        window.SystemBackdrop = new NoBackdrop();
        var hwnd = WindowNative.GetWindowHandle(window);
        Win32.SetWindowLongPtr(hwnd, Win32.GWL_EXSTYLE, Win32.GetWindowLongPtr(hwnd, Win32.GWL_EXSTYLE) | NoActivate);
        Win32.SetWindowSubclass(hwnd, &OnMessage, 2, 0);
        window.Closed += (_, _) => Win32.RemoveWindowSubclass(hwnd, &OnMessage, 2);
        Compose(hwnd);
        SetWindowPos(hwnd, 0, 0, 0, 0, 0, FrameChanged | NoMove | NoSize | NoOrder | NoActivation);
        InvalidateRect(hwnd, 0, true);
    }

    private const nint NoActivate = 0x08000000;
    private const uint NoSize = 0x0001;
    private const uint NoMove = 0x0002;
    private const uint NoOrder = 0x0004;
    private const uint NoActivation = 0x0010;
    private const uint FrameChanged = 0x0020;

    private static void Compose(nint hwnd)
    {
        var (off, square, none) = (1, 1, unchecked((int)0xFFFFFFFE));
        DwmSetWindowAttribute(hwnd, NoFrameRendering, ref off, sizeof(int)); // no shadow of the rectangle
        DwmSetWindowAttribute(hwnd, CornerPreference, ref square, sizeof(int)); // Windows 11's own corners and edge
        DwmSetWindowAttribute(hwnd, BorderColor, ref none, sizeof(int));
        var nothing = CreateRectRgn(-2, -2, -1, -1);
        var blur = new BlurBehind { Flags = 3, Enable = 1, Region = nothing };
        DwmEnableBlurBehindWindow(hwnd, ref blur);
        DeleteObject(nothing);
    }

    [UnmanagedCallersOnly]
    private static nint OnMessage(nint hwnd, uint message, nint wParam, nint lParam, nuint id, nuint data)
    {
        switch (message)
        {
            case EraseBackground when GetClientRect(hwnd, out var all):
                FillRect(wParam, ref all, GetStockObject(BlackBrush));
                return 1;
            case FrameSize or FramePaint:
                return 0; // no frame: the content reaches the window's edges (a tool window keeps 3 px of one otherwise)
            case FrameActivate:
                return Win32.DefSubclassProc(hwnd, message, wParam, -1); // nor one drawn as the window becomes the active one
            case MinMaxInfo:
                // As small as its content: the least size Windows gives windows is for ones with a title.
                var result = Win32.DefSubclassProc(hwnd, message, wParam, lParam);
                ((MinMax*)lParam)->LeastTrackWidth = 1;
                ((MinMax*)lParam)->LeastTrackHeight = 1;
                return result;
            case CompositionChanged:
                Compose(hwnd);
                break;
            case DisplayChange or SettingChange:
                try
                {
                    DisplaysChanged?.Invoke();
                }
                catch (Exception)
                {
                    // Never let an exception cross into the window procedure.
                }

                break;
        }

        return Win32.DefSubclassProc(hwnd, message, wParam, lParam);
    }

    /// <summary>
    /// A system backdrop that draws nothing, whatever the theme and whether its window is the active one: what
    /// WinUI does by itself when one of them changes fails for a window without a backdrop of WinUI's.
    /// </summary>
    private sealed partial class NoBackdrop : SystemBackdrop
    {
        protected override void OnDefaultSystemBackdropConfigurationChanged(ICompositionSupportsSystemBackdrop target, XamlRoot xamlRoot)
        {
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Bounds
    {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BlurBehind
    {
        public uint Flags;
        public int Enable;
        public nint Region;
        public int OnMaximized;
    }

    /// <summary>MINMAXINFO: five points.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct MinMax
    {
        public int ReservedX;
        public int ReservedY;
        public int MaxWidth;
        public int MaxHeight;
        public int MaxLeft;
        public int MaxTop;
        public int LeastTrackWidth;
        public int LeastTrackHeight;
        public int MostTrackWidth;
        public int MostTrackHeight;
    }

    [LibraryImport("dwmapi.dll")]
    private static partial int DwmSetWindowAttribute(nint window, uint attribute, ref int value, int size);

    [LibraryImport("dwmapi.dll")]
    private static partial int DwmEnableBlurBehindWindow(nint window, ref BlurBehind blur);

    [LibraryImport("gdi32.dll")]
    private static partial nint CreateRectRgn(int left, int top, int right, int bottom);

    [LibraryImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool DeleteObject(nint item);

    [LibraryImport("gdi32.dll")]
    private static partial nint GetStockObject(int index);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool GetClientRect(nint window, out Bounds bounds);

    [LibraryImport("user32.dll")]
    private static partial int FillRect(nint context, ref Bounds bounds, nint brush);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SetWindowPos(nint window, nint after, int x, int y, int width, int height, uint flags);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool InvalidateRect(nint window, nint bounds, [MarshalAs(UnmanagedType.Bool)] bool erase);
}
