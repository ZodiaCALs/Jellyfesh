using System.Runtime.InteropServices;
using Jellyfesh.Drawing;

namespace Jellyfesh.App.Platform;

/// <summary>
/// What is under the main window's content (RoundFrame): the window's own surface, which Windows changes
/// together with the window's size, while the content, which is drawn on its own time, follows a moment
/// later. In the colour of the sky and in the window's outline, it stands in for the content that is still
/// to come: as the window opens, and along the edge a person drags. Drawn by GDI from one small picture,
/// whose alpha the compositor blends by; the corners' arcs keep a little inside the content's own.
/// </summary>
internal sealed unsafe partial class WindowGround : IDisposable
{
    private const uint Copy = 0x00CC0020;

    /// <summary>How much larger its radius is than the content's (epx): at the arcs' middle it stands about one inside.</summary>
    private const double Inside = 3;

    private nint _context;
    private nint _bitmap;
    private nint _before;
    private int _side;
    private (uint Colour, double Radius)? _shown;

    /// <summary>Its colour (0xRRGGBB) and the outline's radius, in the display's pixels.</summary>
    public void Set(uint colour, double radius, double scale)
    {
        if (_shown == (colour, radius))
        {
            return;
        }

        Release();
        _shown = (colour, radius);
        var round = radius + (Inside * scale);
        _side = 2 * ((int)Math.Ceiling(round) + 1);
        var info = new BitmapHeader { Size = (uint)sizeof(BitmapHeader), Width = _side, Height = -_side, Planes = 1, BitCount = 32 };
        _context = CreateCompatibleDC(0);
        void* pixels;
        _bitmap = CreateDIBSection(0, &info, 0, &pixels, 0, 0);
        if (_context == 0 || _bitmap == 0)
        {
            Release();
            return;
        }

        _before = SelectObject(_context, _bitmap);
        WindowOutline.Fill(new Span<uint>(pixels, _side * _side), _side, round, colour);
    }

    /// <summary>All of the window's surface; false when there is nothing to draw it with.</summary>
    public bool Paint(nint context, int width, int height, bool round)
    {
        if (_context == 0)
        {
            return false;
        }

        var half = _side / 2;
        if (!round || width < _side || height < _side)
        {
            return Fill(context, 0, 0, width, height);
        }

        // The corners as they are, with what is clear outside them; the rest from the picture's middle.
        return BitBlt(context, 0, 0, half, half, _context, 0, 0, Copy)
            && BitBlt(context, width - half, 0, half, half, _context, half, 0, Copy)
            && BitBlt(context, 0, height - half, half, half, _context, 0, half, Copy)
            && BitBlt(context, width - half, height - half, half, half, _context, half, half, Copy)
            && Fill(context, half, 0, width - _side, half)
            && Fill(context, 0, half, width, height - _side)
            && Fill(context, half, height - half, width - _side, half);
    }

    public void Dispose() => Release();

    /// <summary>A brush of GDI's would leave the alpha at 0; a pixel of a picture brings its own.</summary>
    private bool Fill(nint context, int x, int y, int width, int height) =>
        width <= 0 || height <= 0 || AlphaBlend(context, x, y, width, height, _context, _side / 2, _side / 2, 1, 1, new BlendFunction { Alpha = 255, Format = 1 });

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

        (_context, _bitmap, _before, _shown) = (0, 0, 0, null);
    }

    /// <summary>BLENDFUNCTION: over what is there, by the picture's own alpha.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct BlendFunction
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

    [LibraryImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool BitBlt(nint to, int x, int y, int width, int height, nint from, int fromX, int fromY, uint how);

    [LibraryImport("gdi32.dll", EntryPoint = "GdiAlphaBlend")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool AlphaBlend(nint to, int x, int y, int width, int height, nint from, int fromX, int fromY, int fromWidth, int fromHeight, BlendFunction how);
}
