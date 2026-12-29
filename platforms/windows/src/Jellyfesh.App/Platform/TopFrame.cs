using System.Runtime.InteropServices;
using Microsoft.UI.Xaml;
using WinRT.Interop;

namespace Jellyfesh.App.Platform;

/// <summary>
/// A window without a title bar that can be sized keeps the upper edge of its frame in sight: a strip of
/// 8 epx in the system's colour above its content (Desktop Lyrics). This gives the strip to the content, so
/// that its glass goes up to the window's edge. The frame's other edges are out of sight and stay.
/// </summary>
internal static unsafe class TopFrame
{
    private const uint FrameSize = 0x0083; // WM_NCCALCSIZE

    /// <summary>From the next change of the window's size on: call it before the window gets its place.</summary>
    public static void GiveUp(Window window)
    {
        var hwnd = WindowNative.GetWindowHandle(window);
        Win32.SetWindowSubclass(hwnd, &OnMessage, 3, 0);
        window.Closed += (_, _) => Win32.RemoveWindowSubclass(hwnd, &OnMessage, 3);
    }

    [UnmanagedCallersOnly]
    private static nint OnMessage(nint hwnd, uint message, nint wParam, nint lParam, nuint id, nuint data)
    {
        if (message != FrameSize || wParam == 0)
        {
            return Win32.DefSubclassProc(hwnd, message, wParam, lParam);
        }

        // NCCALCSIZE_PARAMS begins with the window's new bounds (left, top, right, bottom), which come back as its content's.
        var bounds = (int*)lParam;
        var top = bounds[1];
        var result = Win32.DefSubclassProc(hwnd, message, wParam, lParam);
        bounds[1] = top;
        return result;
    }
}
