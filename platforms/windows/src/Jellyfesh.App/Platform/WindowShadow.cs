using System.Runtime.InteropServices;
using Jellyfesh.App.Shell;
using Jellyfesh.Drawing;
using Microsoft.UI.Dispatching;

namespace Jellyfesh.App.Platform;

/// <summary>
/// The shadow of a window whose frame the app draws (RoundFrame): four windows of its own around it, above,
/// below and beside it, each a picture Windows blends over what is there (WS_EX_LAYERED), which take no
/// click and no focus. The window owns them, so they go where it goes: over other windows with it, to
/// another desktop, away as it is minimised. The pictures are parts of one (Drawing.WindowShade), so sizing
/// the window copies a few rows and draws nothing again. What the shadow looks like is worked out in the
/// background; until it is there the last one stays.
/// </summary>
internal sealed unsafe partial class WindowShadow : IDisposable
{
    private const uint Popup = 0x80000000;
    private const uint Disabled = 0x08000000;
    private const uint LayeredToolWindow = 0x00080000 | 0x00000020 | 0x00000080 | 0x08000000; // clicks pass through it; not in Alt+Tab; never the active one
    private const uint HideIt = 0x0080;
    private const uint ShowIt = 0x0040;

    private readonly DispatcherQueue _queue = DispatcherQueue.GetForCurrentThread();
    private readonly Strip[] _strips = new Strip[4];
    private readonly Dictionary<(double Radius, bool Active, bool Dark, double Scale), BoxShadowImage> _images = [];
    private (double Radius, bool Active, bool Dark, double Scale)? _wanted;
    private BoxShadowImage? _image;
    private PixelRect _window;
    private bool _drawn;
    private bool _shown;
    private bool _disposed;

    public WindowShadow(nint owner)
    {
        for (var i = 0; i < _strips.Length; i++)
        {
            var hwnd = CreateWindowEx(LayeredToolWindow, "STATIC", null, Popup | Disabled, 0, 0, 0, 0, owner, 0, 0, 0);
            if (hwnd == 0)
            {
                var error = Marshal.GetLastPInvokeError();
                Dispose();
                throw new InvalidOperationException($"Windows made no window for the shadow (error {error})");
            }

            _strips[i] = new Strip(hwnd);
        }
    }

    /// <summary>The shadow for a window of this corner radius (epx), as light or dark as the app, on a display of this scale.</summary>
    public void Draw(double radius, bool active, bool dark, double scale)
    {
        var wanted = (radius, active, dark, scale);
        if (wanted == _wanted)
        {
            return;
        }

        _wanted = wanted;
        if (_images.TryGetValue(wanted, out var known))
        {
            Use(known);
            return;
        }

        Task.Run(() => BoxShadowImage.Render(WindowShade.Layers(active, dark, scale), radius * scale)).ContinueWith(
            drawn => _queue.TryEnqueue(() =>
            {
                if (_disposed || drawn.IsFaulted)
                {
                    return;
                }

                if (_images.Count >= 8)
                {
                    _images.Clear();
                }

                _images[wanted] = drawn.Result;
                if (_wanted == wanted)
                {
                    Use(drawn.Result);
                }
            }),
            TaskScheduler.Default);
    }

    /// <summary>Around a window that is here now, in the displays' pixels.</summary>
    public void Place(PixelRect window)
    {
        var moved = _drawn && _shown && window.Width == _window.Width && window.Height == _window.Height;
        if (moved && window == _window)
        {
            return;
        }

        _window = window;
        if (_image is not { } image)
        {
            _shown = true; // it shows once it is drawn
            return;
        }

        var places = WindowShade.Strips(image, window);
        if (moved)
        {
            // All four at once, so that none of them is a frame behind.
            var together = BeginDeferWindowPos(_strips.Length);
            for (var i = 0; i < _strips.Length && together != 0; i++)
            {
                together = DeferWindowPos(together, _strips[i].Window, 0, places[i].X, places[i].Y, 0, 0, Win32.SWP_NOSIZE | Win32.SWP_NOZORDER | Win32.SWP_NOACTIVATE);
            }

            if (together != 0)
            {
                EndDeferWindowPos(together);
            }

            return;
        }

        for (var i = 0; i < _strips.Length; i++)
        {
            _strips[i].Show(image, window, places[i]);
            Win32.SetWindowPos(_strips[i].Window, 0, 0, 0, 0, 0, ShowIt | Win32.SWP_NOMOVE | Win32.SWP_NOSIZE | Win32.SWP_NOZORDER | Win32.SWP_NOACTIVATE);
        }

        (_drawn, _shown) = (true, true);
    }

    public void Hide()
    {
        if (!_shown)
        {
            return;
        }

        (_drawn, _shown) = (false, false);
        foreach (var strip in _strips)
        {
            Win32.SetWindowPos(strip.Window, 0, 0, 0, 0, 0, HideIt | Win32.SWP_NOMOVE | Win32.SWP_NOSIZE | Win32.SWP_NOZORDER | Win32.SWP_NOACTIVATE);
        }
    }

    public void Dispose()
    {
        _disposed = true;
        foreach (var strip in _strips)
        {
            strip?.Dispose();
        }
    }

    private void Use(BoxShadowImage image)
    {
        _image = image;
        _drawn = false;
        if (_shown)
        {
            Place(_window);
        }
    }

    /// <summary>One of the four: its window and the picture it shows, which only grows.</summary>
    private sealed class Strip(nint window) : IDisposable
    {
        private nint _context;
        private nint _bitmap;
        private nint _before;
        private uint* _pixels;
        private int _width;
        private int _height;

        public nint Window { get; } = window;

        public void Show(BoxShadowImage image, PixelRect around, PixelRect at)
        {
            if (at.Width <= 0 || at.Height <= 0 || !Reserve(at.Width, at.Height))
            {
                return;
            }

            WindowShade.Draw(image, around, at, new Span<uint>(_pixels, _width * _height), _width);
            var (place, size, from) = (new Win32.Point { X = at.X, Y = at.Y }, new Win32.Point { X = at.Width, Y = at.Height }, default(Win32.Point));
            var blend = new Blend { Alpha = 255, Format = 1 };
            if (!UpdateLayeredWindow(Window, 0, ref place, ref size, _context, ref from, 0, ref blend, 2) && !_failed)
            {
                _failed = true;
                AppLog.Write($"the window's shadow is not shown (error {Marshal.GetLastPInvokeError()})");
            }
        }

        private static bool _failed;

        public void Dispose()
        {
            Release();
            DestroyWindow(Window);
        }

        /// <summary>A picture at least this large; a larger one is kept, so that sizing the window makes few of them.</summary>
        private bool Reserve(int width, int height)
        {
            if (width <= _width && height <= _height)
            {
                return true;
            }

            var (w, h) = (Math.Max(_width, (width + 63) / 64 * 64), Math.Max(_height, (height + 63) / 64 * 64));
            Release();
            var info = new BitmapHeader { Size = (uint)sizeof(BitmapHeader), Width = w, Height = -h, Planes = 1, BitCount = 32 };
            _context = CreateCompatibleDC(0);
            void* pixels;
            _bitmap = CreateDIBSection(0, &info, 0, &pixels, 0, 0);
            if (_context == 0 || _bitmap == 0)
            {
                Release();
                return false;
            }

            _before = SelectObject(_context, _bitmap);
            _pixels = (uint*)pixels;
            (_width, _height) = (w, h);
            return true;
        }

        private void Release()
        {
            if (_context != 0)
            {
                if (_before != 0)
                {
                    SelectObject(_context, _before);
                }

                DeleteDC(_context);
            }

            if (_bitmap != 0)
            {
                DeleteObject(_bitmap);
            }

            _pixels = null;
            (_context, _bitmap, _before, _width, _height) = (0, 0, 0, 0, 0);
        }
    }

    /// <summary>BLENDFUNCTION: over what is there, by the picture's own alpha.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct Blend
    {
        public byte Operation;
        public byte Flags;
        public byte Alpha;
        public byte Format;
    }

    /// <summary>BITMAPINFOHEADER.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct BitmapHeader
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
    }

    [LibraryImport("user32.dll", EntryPoint = "CreateWindowExW", StringMarshalling = StringMarshalling.Utf16, SetLastError = true)]
    private static partial nint CreateWindowEx(uint extended, string kind, string? title, uint style, int x, int y, int width, int height, nint owner, nint menu, nint instance, nint parameter);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool DestroyWindow(nint window);

    [LibraryImport("user32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool UpdateLayeredWindow(nint window, nint screen, ref Win32.Point place, ref Win32.Point size, nint from, ref Win32.Point at, uint key, ref Blend blend, uint how);

    [LibraryImport("user32.dll")]
    private static partial nint BeginDeferWindowPos(int count);

    [LibraryImport("user32.dll")]
    private static partial nint DeferWindowPos(nint together, nint window, nint after, int x, int y, int width, int height, uint flags);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool EndDeferWindowPos(nint together);

    [LibraryImport("gdi32.dll")]
    private static partial nint CreateCompatibleDC(nint context);

    [LibraryImport("gdi32.dll")]
    private static partial nint CreateDIBSection(nint context, BitmapHeader* info, uint usage, void** bits, nint section, uint offset);

    [LibraryImport("gdi32.dll")]
    private static partial nint SelectObject(nint context, nint item);

    [LibraryImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool DeleteObject(nint item);

    [LibraryImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool DeleteDC(nint context);
}
