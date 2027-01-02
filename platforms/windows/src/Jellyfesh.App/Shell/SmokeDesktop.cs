using System.Runtime.InteropServices;
using Jellyfesh.App.Platform;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Windows.Foundation;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The desktop, for the smoke test: a window as the screen shows it (with what only the compositor
/// draws: glass, shadows, the lyrics' faded edges, a hand's hover) and a mouse and a keyboard that
/// move and press as a person's do: what they do goes through Windows' input (SendInput). A cursor that is
/// only put somewhere (SetCursorPos) reaches no window. A session without a desktop has neither;
/// <see cref="IsThere"/> says so and the steps that need it are left out, with a line in the log.
/// </summary>
internal static partial class SmokeDesktop
{
    private const uint Move = 0x0001;
    private const uint Anywhere = 0x8000;
    private const uint AllDisplays = 0x4000;
    private const uint LeftDown = 0x0002;
    private const uint LeftUp = 0x0004;
    private const uint RightDown = 0x0008;
    private const uint RightUp = 0x0010;
    private const uint Wheel = 0x0800;
    private const uint KeyUp = 0x0002;
    private const nint AboveAll = 0x0008;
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

    /// <summary>
    /// A larger screen for the pictures where CI's is small (1024 by 768 on a new machine): the smallest
    /// mode of at least this size, until the process ends. Only on CI, never on a person's desk.
    /// </summary>
    public static unsafe void Widen(int width, int height)
    {
        if (Environment.GetEnvironmentVariable("CI") != "true" || (GetSystemMetrics(0) >= width && GetSystemMetrics(1) >= height))
        {
            return;
        }

        var best = default(DisplayMode);
        var mode = new DisplayMode { Size = (ushort)sizeof(DisplayMode) };
        for (var i = 0u; EnumDisplaySettings(null, i, ref mode); i++)
        {
            if (mode.BitsPerPel == 32 && mode.Width >= width && mode.Height >= height
                && (best.Width == 0 || (long)mode.Width * mode.Height < (long)best.Width * best.Height))
            {
                best = mode;
            }
        }

        var said = best.Width == 0 ? "no such mode" : $"{best.Width} by {best.Height}: {ChangeDisplaySettings(ref best, 4)}";
        AppLog.Write($"smoke test: a screen of at least {width} by {height}: {said}");
    }

    /// <summary>Windows' animation effects on, where CI's machine has them off: what moves is looked at too. Only on CI, never on a person's desk.</summary>
    public static void Animate()
    {
        if (Environment.GetEnvironmentVariable("CI") == "true")
        {
            AppLog.Write($"smoke test: Windows' animation effects on: {SystemParametersInfo(0x1043, 0, 1, 2)}");
        }
    }

    /// <summary>Where an element is on the screen, in its pixels.</summary>
    public static PixelRect PlaceOf(nint window, FrameworkElement element)
    {
        var scale = element.XamlRoot.RasterizationScale;
        var at = element.TransformToVisual(null).TransformBounds(new Rect(0, 0, element.ActualWidth, element.ActualHeight));
        var origin = default(Position);
        ClientToScreen(window, ref origin);
        return new PixelRect(origin.X + (int)(at.X * scale), origin.Y + (int)(at.Y * scale), (int)(at.Width * scale), (int)(at.Height * scale));
    }

    /// <summary>The pointer to where it points at nothing, so no picture shows it over something.</summary>
    public static void Park() => MoveTo(0, GetSystemMetrics(1) / 2);

    /// <summary>
    /// The window in front of every other app's (CI's own console, for one). Windows lets an app that the person
    /// did not use last bring none of its windows to the front, but one may be above all others for a moment.
    /// </summary>
    public static void Raise(nint window)
    {
        Win32.SetForegroundWindow(window);
        if ((Win32.GetWindowLongPtr(window, Win32.GWL_EXSTYLE) & AboveAll) == 0)
        {
            SetWindowPos(window, -1, 0, 0, 0, 0, 0x13); // where it is, as large, not activated
            SetWindowPos(window, -2, 0, 0, 0, 0, 0x13);
        }
    }

    /// <summary>All of the main display.</summary>
    public static PixelRect Screen => new(0, 0, GetSystemMetrics(0), GetSystemMetrics(1));

    /// <summary>The window as the screen shows it (0: the whole screen), in BGRA rows from the top; null when it cannot be read.</summary>
    public static unsafe (byte[] Pixels, int Width, int Height)? Picture(nint window)
    {
        Rectangle bounds;
        if (window == 0)
        {
            bounds = new Rectangle { Right = GetSystemMetrics(0), Bottom = GetSystemMetrics(1) }; // the whole screen
        }
        else if (DwmGetWindowAttribute(window, 9, out bounds, sizeof(Rectangle)) != 0 && !GetWindowRect(window, out bounds))
        {
            return null;
        }

        return Picture(new PixelRect(bounds.Left, bounds.Top, bounds.Right - bounds.Left, bounds.Bottom - bounds.Top));
    }

    /// <summary>A part of the screen, in BGRA rows from the top; null when it cannot be read. From any thread.</summary>
    public static unsafe (byte[] Pixels, int Width, int Height)? Picture(PixelRect part)
    {
        var (width, height) = (part.Width, part.Height);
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
            if (!BitBlt(memory, 0, 0, width, height, screen, part.X, part.Y, CopyWithLayers))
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
    public static Task PointAtAsync(MainWindow window, FrameworkElement element, double across = 0.5, double down = 0.5) =>
        PointAtAsync(window.Handle, element, across, down);

    /// <summary>The same for an element of another of the app's windows.</summary>
    public static async Task PointAtAsync(nint window, FrameworkElement element, double across = 0.5, double down = 0.5)
    {
        MoveTo(window, element, across, down);
        await Task.Delay(250);
    }

    /// <summary>The pointer over each of these in turn, as quickly as a hand that only crosses them.</summary>
    public static async Task CrossAsync(MainWindow window, IEnumerable<FrameworkElement> elements)
    {
        foreach (var element in elements)
        {
            MoveTo(window.Handle, element, 0.5, 0.5);
            await Task.Delay(5);
        }
    }

    /// <summary>The pointer at a place of the screen.</summary>
    public static void PointAt(int x, int y) => MoveTo(x, y);

    /// <summary>The left button down, or up again.</summary>
    public static void Press(bool down) => Mouse(down ? LeftDown : LeftUp);

    /// <summary>
    /// What Windows is told a point of the screen is, and by which window: the one a press there would reach
    /// (WindowFromPoint goes on to the window below one that says it is transparent there), asked as Windows asks it.
    /// </summary>
    public static unsafe (WindowPart Part, string Window, bool Ours) PartAt(nint window, int x, int y)
    {
        var there = WindowFromPoint(new Position { X = x, Y = y });
        var name = stackalloc char[80];
        var part = Win32.SendMessage(there, 0x0084, 0, (nint)(((y & 0xFFFF) << 16) | (x & 0xFFFF)));
        return ((WindowPart)(int)part, new string(name, 0, GetClassName(there, name, 80)), GetAncestor(there, 2) == window);
    }

    /// <summary>A window's place, frame and children, for the log.</summary>
    public static unsafe string Describe(nint window)
    {
        GetWindowRect(window, out var at);
        Win32.GetClientRect(window, out var inside);
        var origin = default(Position);
        ClientToScreen(window, ref origin);
        DwmGetWindowAttribute(window, 9, out var seen, sizeof(Rectangle));
        var said = $"window {at.Left},{at.Top} to {at.Right},{at.Bottom}; content {origin.X},{origin.Y} to {origin.X + inside.Right},{origin.Y + inside.Bottom}; "
            + $"Windows' compositor {seen.Left},{seen.Top} to {seen.Right},{seen.Bottom}; style {Win32.GetWindowLongPtr(window, -16):X}, {Win32.GetWindowLongPtr(window, Win32.GWL_EXSTYLE):X}";
        var name = stackalloc char[80];
        for (var child = GetWindow(window, 5); child != 0; child = GetWindow(child, 2))
        {
            GetWindowRect(child, out var place);
            said += $"; in it {new string(name, 0, GetClassName(child, name, 80))} {place.Left},{place.Top} to {place.Right},{place.Bottom}{(Win32.IsWindowVisible(child) ? string.Empty : " (hidden)")}";
        }

        return said;
    }

    public static async Task ClickAsync(bool right = false)
    {
        Mouse(right ? RightDown : LeftDown);
        await Task.Delay(60);
        Mouse(right ? RightUp : LeftUp);
        await Task.Delay(60);
    }

    /// <summary>Presses, moves the pointer <paramref name="down"/> pixels down and lets go there.</summary>
    public static Task DragAsync(int down) => DragAsync(0, down);

    /// <summary>Presses, moves the pointer in ten steps and lets go where it is then.</summary>
    public static async Task DragAsync(int across, int down)
    {
        GetCursorPos(out var from);
        Mouse(LeftDown);
        for (var i = 1; i <= 10; i++)
        {
            await Task.Delay(20);
            MoveTo(from.X + (across * i / 10), from.Y + (down * i / 10));
        }

        await Task.Delay(60);
        Mouse(LeftUp);
        await Task.Delay(60);
    }

    /// <summary>Whether what is under the pointer is <paramref name="window"/> or stands in it: a person's press there reaches it.</summary>
    public static bool IsOver(nint window) => GetCursorPos(out var at) && GetAncestor(WindowFromPoint(at), 2) == window;

    /// <summary>What is under the pointer, for the message of a step that fails: the window there and those it stands in.</summary>
    public static unsafe string UnderPointer()
    {
        GetCursorPos(out var at);
        var said = $"the pointer at {at.X},{at.Y}";
        var name = stackalloc char[80];
        for (var window = WindowFromPoint(at); window != 0 && window != GetDesktopWindow(); window = GetAncestor(window, 1))
        {
            GetWindowRect(window, out var place);
            said += $"; {new string(name, 0, GetClassName(window, name, 80))} {place.Left},{place.Top} to {place.Right},{place.Bottom}";
        }

        return said;
    }

    private static void MoveTo(nint window, FrameworkElement element, double across, double down)
    {
        var at = element.TransformToVisual(null).TransformPoint(new Point(element.ActualWidth * across, element.ActualHeight * down));
        var scale = element.XamlRoot.RasterizationScale;
        var origin = new Position();
        ClientToScreen(window, ref origin);
        MoveTo(origin.X + (int)Math.Round(at.X * scale), origin.Y + (int)Math.Round(at.Y * scale));
    }

    /// <summary>The mouse moved to a place of the screen: it is told in 65536ths of the desktop.</summary>
    private static void MoveTo(int x, int y)
    {
        var (left, top, width, height) = (GetSystemMetrics(76), GetSystemMetrics(77), GetSystemMetrics(78), GetSystemMetrics(79));
        Mouse(Move | Anywhere | AllDisplays, (int)Math.Ceiling((x - left) * 65536.0 / width), (int)Math.Ceiling((y - top) * 65536.0 / height));
    }

    private static unsafe void Mouse(uint what, int x = 0, int y = 0, int data = 0)
    {
        var input = new Input { Mouse = new MouseInput { X = x, Y = y, Data = data, What = what } };
        if (SendInput(1, &input, sizeof(Input)) != 1)
        {
            AppLog.Write($"smoke test: Windows took no input from the test (error {Marshal.GetLastPInvokeError()})");
        }
    }

    /// <summary>Turns the wheel by <paramref name="notches"/>, down when negative.</summary>
    public static async Task WheelAsync(int notches)
    {
        for (var i = 0; i < Math.Abs(notches); i++)
        {
            Mouse(Wheel, data: Math.Sign(notches) * 120);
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

    /// <summary>INPUT with a MOUSEINPUT, whose last member aligns it.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct Input
    {
        public uint Type;
        public MouseInput Mouse;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MouseInput
    {
        public int X;
        public int Y;
        public int Data;
        public uint What;
        public uint Time;
        public nint More;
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

    /// <summary>DEVMODEW, as far as the display's part of it goes.</summary>
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private unsafe struct DisplayMode
    {
        public fixed char DeviceName[32];
        public ushort SpecVersion;
        public ushort DriverVersion;
        public ushort Size;
        public ushort DriverExtra;
        public uint Fields;
        public int PositionX;
        public int PositionY;
        public uint Orientation;
        public uint FixedOutput;
        public short Color;
        public short Duplex;
        public short YResolution;
        public short TrueTypeOption;
        public short Collate;
        public fixed char FormName[32];
        public ushort LogPixels;
        public uint BitsPerPel;
        public uint Width;
        public uint Height;
        public uint Flags;
        public uint Frequency;
        public fixed uint Rest[8];
    }

    [LibraryImport("user32.dll")]
    private static partial int GetSystemMetrics(int index);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SetWindowPos(nint window, nint after, int x, int y, int width, int height, uint flags);

    [LibraryImport("user32.dll")]
    private static partial nint WindowFromPoint(Position at);

    [LibraryImport("user32.dll")]
    private static partial nint GetAncestor(nint window, uint kind);

    [LibraryImport("user32.dll")]
    private static partial nint GetDesktopWindow();

    [LibraryImport("user32.dll")]
    private static partial nint GetWindow(nint window, uint which);

    [LibraryImport("user32.dll", EntryPoint = "GetClassNameW")]
    private static unsafe partial int GetClassName(nint window, char* name, int room);

    [DllImport("user32.dll", EntryPoint = "EnumDisplaySettingsW", CharSet = CharSet.Unicode)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool EnumDisplaySettings(string? device, uint index, ref DisplayMode mode);

    [DllImport("user32.dll", EntryPoint = "ChangeDisplaySettingsW", CharSet = CharSet.Unicode)]
    private static extern int ChangeDisplaySettings(ref DisplayMode mode, uint flags);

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

    [LibraryImport("user32.dll", EntryPoint = "SystemParametersInfoW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SystemParametersInfo(uint action, uint size, nint value, uint change);

    [LibraryImport("dwmapi.dll")]
    private static partial int DwmGetWindowAttribute(nint window, uint attribute, out Rectangle value, int size);

    [LibraryImport("user32.dll", SetLastError = true)]
    private static unsafe partial uint SendInput(uint count, Input* inputs, int size);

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
