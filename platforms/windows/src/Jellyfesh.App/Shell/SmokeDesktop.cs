using System.Runtime.InteropServices;
using Jellyfesh.App.Platform;
using Microsoft.UI.Xaml;
using Windows.Foundation;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The desktop, for the smoke test: a window as the screen shows it (with what only the compositor
/// draws: glass, shadows, the lyrics' faded edges, a hand's hover) and a mouse and a keyboard that
/// press as a person's do. A session without a desktop has neither; <see cref="IsThere"/> says so
/// and the steps that need it are left out, with a line in the log.
/// </summary>
internal static partial class SmokeDesktop
{
    private const uint LeftDown = 0x0002;
    private const uint LeftUp = 0x0004;
    private const uint Wheel = 0x0800;
    private const uint KeyUp = 0x0002;
    private const uint CopyWithLayers = 0x00CC0020 | 0x40000000;

    /// <summary>Whether the pointer goes where it is put.</summary>
    public static bool IsThere
    {
        get
        {
            if (!GetCursorPos(out var before))
            {
                return false;
            }

            var there = SetCursorPos(before.X == 200 ? 210 : 200, 200) && GetCursorPos(out var now) && now.X != before.X;
            SetCursorPos(before.X, before.Y);
            return there;
        }
    }

    /// <summary>The window as the screen shows it, in BGRA rows from the top; null when it cannot be read.</summary>
    public static unsafe (byte[] Pixels, int Width, int Height)? Picture(nint window)
    {
        if (DwmGetWindowAttribute(window, 9, out var bounds, sizeof(Rectangle)) != 0 && !GetWindowRect(window, out bounds))
        {
            return null;
        }

        var (width, height) = (bounds.Right - bounds.Left, bounds.Bottom - bounds.Top);
        if (width <= 0 || height <= 0)
        {
            return null;
        }

        var screen = GetDC(0);
        var memory = CreateCompatibleDC(screen);
        var bitmap = CreateCompatibleBitmap(screen, width, height);
        var before = SelectObject(memory, bitmap);
        try
        {
            if (!BitBlt(memory, 0, 0, width, height, screen, bounds.Left, bounds.Top, CopyWithLayers))
            {
                return null;
            }

            SelectObject(memory, before);
            var info = new BitmapInfo { Size = 40, Width = width, Height = -height, Planes = 1, BitCount = 32 };
            var pixels = new byte[width * height * 4];
            fixed (byte* first = pixels)
            {
                if (GetDIBits(memory, bitmap, 0, (uint)height, first, ref info, 0) == 0)
                {
                    return null;
                }
            }

            for (var i = 3; i < pixels.Length; i += 4)
            {
                pixels[i] = 255; // the screen has no transparency
            }

            return (pixels, width, height);
        }
        finally
        {
            DeleteObject(bitmap);
            DeleteDC(memory);
            ReleaseDC(0, screen);
        }
    }

    /// <summary>Puts the pointer on an element, this far into it (shares of its size).</summary>
    public static async Task PointAtAsync(MainWindow window, FrameworkElement element, double across = 0.5, double down = 0.5)
    {
        var at = element.TransformToVisual(null).TransformPoint(new Point(element.ActualWidth * across, element.ActualHeight * down));
        var scale = element.XamlRoot.RasterizationScale;
        var origin = new Position();
        ClientToScreen(window.Handle, ref origin);
        SetCursorPos(origin.X + (int)Math.Round(at.X * scale), origin.Y + (int)Math.Round(at.Y * scale));
        await Task.Delay(250);
    }

    public static async Task ClickAsync()
    {
        mouse_event(LeftDown, 0, 0, 0, 0);
        await Task.Delay(60);
        mouse_event(LeftUp, 0, 0, 0, 0);
        await Task.Delay(60);
    }

    /// <summary>Presses, moves the pointer <paramref name="down"/> pixels down and lets go there.</summary>
    public static async Task DragAsync(int down)
    {
        mouse_event(LeftDown, 0, 0, 0, 0);
        for (var i = 1; i <= 10 && GetCursorPos(out var at); i++)
        {
            await Task.Delay(20);
            SetCursorPos(at.X, at.Y + (down / 10));
        }

        await Task.Delay(60);
        mouse_event(LeftUp, 0, 0, 0, 0);
        await Task.Delay(60);
    }

    /// <summary>Turns the wheel by <paramref name="notches"/>, down when negative.</summary>
    public static async Task WheelAsync(int notches)
    {
        for (var i = 0; i < Math.Abs(notches); i++)
        {
            mouse_event(Wheel, 0, 0, Math.Sign(notches) * 120, 0);
            await Task.Delay(60);
        }
    }

    public static async Task KeyAsync(params VirtualKey[] keys)
    {
        foreach (var key in keys)
        {
            keybd_event((byte)key, 0, 0, 0);
            await Task.Delay(20);
        }

        foreach (var key in keys.Reverse())
        {
            keybd_event((byte)key, 0, KeyUp, 0);
            await Task.Delay(20);
        }

        await Task.Delay(80);
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Position
    {
        public int X;
        public int Y;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Rectangle
    {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BitmapInfo
    {
        public uint Size;
        public int Width;
        public int Height;
        public ushort Planes;
        public ushort BitCount;
        public uint Compression;
        public uint SizeImage;
        public int XPelsPerMeter;
        public int YPelsPerMeter;
        public uint ClrUsed;
        public uint ClrImportant;
        public uint Colour;
    }

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool GetCursorPos(out Position at);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SetCursorPos(int x, int y);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool ClientToScreen(nint window, ref Position at);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool GetWindowRect(nint window, out Rectangle bounds);

    [LibraryImport("dwmapi.dll")]
    private static partial int DwmGetWindowAttribute(nint window, uint attribute, out Rectangle value, int size);

    [LibraryImport("user32.dll")]
    private static partial void mouse_event(uint flags, int x, int y, int data, nuint extra);

    [LibraryImport("user32.dll")]
    private static partial void keybd_event(byte key, byte scan, uint flags, nuint extra);

    [LibraryImport("user32.dll")]
    private static partial nint GetDC(nint window);

    [LibraryImport("user32.dll")]
    private static partial int ReleaseDC(nint window, nint context);

    [LibraryImport("gdi32.dll")]
    private static partial nint CreateCompatibleDC(nint context);

    [LibraryImport("gdi32.dll")]
    private static partial nint CreateCompatibleBitmap(nint context, int width, int height);

    [LibraryImport("gdi32.dll")]
    private static partial nint SelectObject(nint context, nint item);

    [LibraryImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool BitBlt(nint to, int x, int y, int width, int height, nint from, int fromX, int fromY, uint how);

    [LibraryImport("gdi32.dll")]
    private static unsafe partial int GetDIBits(nint context, nint bitmap, uint start, uint lines, byte* bits, ref BitmapInfo info, uint usage);

    [LibraryImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool DeleteObject(nint item);

    [LibraryImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool DeleteDC(nint context);
}
