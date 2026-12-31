using System.Runtime.InteropServices;
using Jellyfesh.App.Shell;
using Jellyfesh.Drawing;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using WinRT.Interop;

namespace Jellyfesh.App.Platform;

/// <summary>
/// The main window's frame, drawn by the app (docs/windows.md, "The window's corners"). Windows 11 rounds
/// windows by 8 and Windows 10 not at all, while the panels inside are much rounder, so the window is clear
/// (ClearWindow) and its content gives it its outline. To Windows it stays a window with a title bar and a
/// sizing frame that has given all of its room to the content: Windows moves and sizes it, snaps it, shows
/// Snap Layouts, animates it and has its menu, because what a point of it is is answered here
/// (WM_NCHITTEST). The shadow is the app's too (WindowShadow). Maximised or snapped the window is square,
/// as Windows has them. With high contrast, or where a window cannot be clear, it has Windows' own frame.
/// </summary>
internal sealed unsafe partial class RoundFrame : IDisposable
{
    private const uint Activate = 0x0006;
    private const uint SetText = 0x000C;
    private const uint EraseBackground = 0x0014;
    private const uint PlaceChanged = 0x0047;
    private const uint SetIcon = 0x0080;
    private const uint FrameSize = 0x0083;
    private const uint HitTest = 0x0084;
    private const uint FramePaint = 0x0085;
    private const uint FrameActivate = 0x0086;
    private const uint FrameMouseMove = 0x00A0;
    private const uint FrameLeftDown = 0x00A1;
    private const uint FrameLeftUp = 0x00A2;
    private const uint FrameLeftDouble = 0x00A3;
    private const uint ThemedCaption = 0x00AE; // sent by Windows' themes to draw a title bar and a frame
    private const uint ThemedFrame = 0x00AF;
    private const uint FrameMouseLeave = 0x02A2;
    private const uint SystemCommand = 0x0112;
    private const uint FramePointerMove = 0x0241; // the mouse too: WinUI has Windows send it as a pointer
    private const uint FramePointerDown = 0x0242;
    private const uint FramePointerUp = 0x0243;
    private const uint PointerLeave = 0x024A;
    private const uint CompositionChanged = 0x031E;

    private static readonly Dictionary<nint, RoundFrame> Frames = [];

    /// <summary>Whether Windows has snapped a window to a part of the screen; there since Windows 10 1903.</summary>
    private static readonly delegate* unmanaged<nint, int> Arranged = FindArranged();

    private readonly Window _window;
    private readonly nint _hwnd;
    private readonly WindowShadow? _shadow;
    private readonly DispatcherQueueTimer _watch;
    private double _radius = WindowOutline.Radius(0);
    private bool _own;
    private bool _square;
    private bool _active = true;
    private bool _dark;
    private bool _drawn; // the content has been: nothing shows of the window before, so no shadow either
    private bool _tracked;

    public RoundFrame(Window window)
    {
        _window = window;
        _hwnd = WindowNative.GetWindowHandle(window);
        _watch = window.DispatcherQueue.CreateTimer();
        _watch.Interval = TimeSpan.FromMilliseconds(150);
        _watch.Tick += (_, _) => LookAtPointer();
        Frames[_hwnd] = this;
        Win32.SetWindowSubclass(_hwnd, &OnMessage, 4, 0);
        try
        {
            _shadow = new WindowShadow(_hwnd);
        }
        catch (Exception e)
        {
            AppLog.Write("the window goes without its shadow", e);
        }
    }

    /// <summary>The app draws the frame; otherwise Windows does, with its own buttons.</summary>
    public bool IsOwn => _own;

    /// <summary>The window fills the screen: its buttons say Restore, and it has no edges to size it by.</summary>
    public bool IsMaximised { get; private set; }

    /// <summary>The corner radius the content has to have now, in epx: 0 while the window is maximised or snapped, or Windows draws its frame.</summary>
    public double Shown => _own && !_square ? _radius : 0;

    /// <summary>The title bar's buttons where they take the pointer, in the content's pixels.</summary>
    public IReadOnlyList<(WindowPart Part, PixelRect Place)> Buttons { get; set; } = [];

    /// <summary>The button under the pointer, and the one that is held down.</summary>
    public (WindowPart? Pointed, WindowPart? Pressed) Pointer { get; private set; }

    /// <summary>Raised when the radius shown, who draws the frame or whether the window is maximised has changed.</summary>
    public event Action? Changed;

    /// <summary>Raised when <see cref="Pointer"/> has.</summary>
    public event Action? PointerChanged;

    /// <summary>The corner radius of the window while it stands free, in epx.</summary>
    public double Radius
    {
        get => _radius;
        set
        {
            if (value != _radius)
            {
                _radius = value;
                DrawShadow();
                Changed?.Invoke();
            }
        }
    }

    /// <summary>The app's appearance, for the shadow.</summary>
    public bool Dark
    {
        get => _dark;
        set
        {
            if (value != _dark)
            {
                _dark = value;
                DrawShadow();
            }
        }
    }

    /// <summary>
    /// Has the app draw the frame, or Windows. The app's needs a clear window: where Windows does not make it
    /// one, its own frame stays, which is how the window looked before.
    /// </summary>
    public void Use(bool own)
    {
        own = own && ClearWindow.Compose(_hwnd, clear: true, frame: true);
        if (!own)
        {
            ClearWindow.Compose(_hwnd, clear: false, frame: true);
        }

        if (own != _own)
        {
            _own = own;
            _window.SystemBackdrop = own ? new ClearWindow.NoBackdrop() : null;
        }

        var bar = _window.AppWindow.TitleBar;
        bar.ExtendsContentIntoTitleBar = true; // the AppWindow's: XAML's own leaves a row of pixels above the content for Windows' frame
        bar.PreferredHeightOption = own ? TitleBarHeightOption.Collapsed : TitleBarHeightOption.Tall;

        _square = IsSquare();
        Win32.SetWindowPos(_hwnd, 0, 0, 0, 0, 0, Win32.SWP_FRAMECHANGED | Win32.SWP_NOMOVE | Win32.SWP_NOSIZE | Win32.SWP_NOZORDER | Win32.SWP_NOACTIVATE);
        Win32.InvalidateRect(_hwnd, 0, true);
        AppLog.Write($"the window's frame: {(own ? "the app's" : "Windows' own")}");
        Changed?.Invoke();
        PlaceShadow();
    }

    /// <summary>The window's content has been drawn: its shadow may show.</summary>
    public void ShowShadow()
    {
        _drawn = true;
        DrawShadow();
    }

    /// <summary>Minimises, maximises, restores or closes the window as Windows' own buttons do.</summary>
    public void Press(WindowPart button)
    {
        nint command = button switch
        {
            WindowPart.Minimise => 0xF020,
            WindowPart.Maximise => Win32.IsZoomed(_hwnd) ? 0xF120 : 0xF030,
            WindowPart.Close => 0xF060,
            _ => 0,
        };
        if (command != 0)
        {
            Win32.PostMessage(_hwnd, SystemCommand, command, 0);
        }
    }

    public void Dispose()
    {
        Frames.Remove(_hwnd);
        Win32.RemoveWindowSubclass(_hwnd, &OnMessage, 4);
        _shadow?.Dispose();
    }

    [UnmanagedCallersOnly]
    private static nint OnMessage(nint hwnd, uint message, nint wParam, nint lParam, nuint id, nuint data)
    {
        try
        {
            if (Frames.TryGetValue(hwnd, out var frame) && frame.Take(message, wParam, lParam) is { } answer)
            {
                return answer;
            }
        }
        catch (Exception e)
        {
            // Never let an exception cross into the window procedure.
            AppLog.Write($"the window's frame: message {message:X4} failed", e);
        }

        return Win32.DefSubclassProc(hwnd, message, wParam, lParam);
    }

    /// <summary>What the frame has to do with a message; null leaves it to Windows and WinUI.</summary>
    private nint? Take(uint message, nint wParam, nint lParam)
    {
        switch (message)
        {
            case PlaceChanged:
                // Before the content is laid out for the new size, which comes with it; Windows says that it has
                // snapped the window only afterwards.
                LookAtShape();
                var placed = Win32.DefSubclassProc(_hwnd, message, wParam, lParam);
                PlaceShadow();
                _window.DispatcherQueue.TryEnqueue(LookAtShape);
                return placed;
            case Activate:
                _active = Win32.LoWord(wParam) != 0;
                DrawShadow();
                return null;
            case Win32.WM_DPICHANGED:
                var scaled = Win32.DefSubclassProc(_hwnd, message, wParam, lParam); // the window gets its size on the other display
                DrawShadow();
                return scaled;
        }

        return _own ? TakeOwn(message, wParam, lParam) : null;
    }

    private nint? TakeOwn(uint message, nint wParam, nint lParam)
    {
        switch (message)
        {
            case EraseBackground:
                ClearWindow.Erase(_hwnd, wParam);
                return 1;
            case FrameSize when wParam != 0 && !Win32.IsZoomed(_hwnd):
                return 0; // all of the window is its content's; maximised it reaches past the screen, and Windows takes that off
            case FramePaint when !Win32.IsZoomed(_hwnd):
            case ThemedCaption or ThemedFrame:
                return 0;
            case FrameActivate when !Win32.IsZoomed(_hwnd):
                return Win32.DefSubclassProc(_hwnd, message, wParam, -1); // no frame drawn as it becomes the active one or not
            case SetText or SetIcon:
                // Windows draws them into a title bar that is not there: what it left is cleared.
                var set = Win32.DefSubclassProc(_hwnd, message, wParam, lParam);
                Win32.InvalidateRect(_hwnd, 0, true);
                return set;
            case CompositionChanged:
                ClearWindow.Compose(_hwnd, clear: true, frame: true);
                return null;
            case HitTest:
                return PartAt(lParam) is { } part ? (nint)(int)part : null;
            case FramePointerMove:
                return Moved(ButtonOf(Win32.HiWord(wParam)));
            case FrameMouseMove:
                Track();
                return Moved(ButtonOf(wParam));
            case PointerLeave:
                Point(null, null);
                return null;
            case FrameMouseLeave:
                _tracked = false;
                Point(null, null);
                return null;
            case FramePointerDown when ButtonOf(Win32.HiWord(wParam)) is { } touched:
                return Down(touched, IsFirst(Win32.LoWord(wParam)));
            case FrameLeftDown or FrameLeftDouble when ButtonOf(wParam) is { } clicked:
                return Down(clicked, true);
            case FramePointerUp:
                return Up(ButtonOf(Win32.HiWord(wParam)));
            case FrameLeftUp:
                return Up(ButtonOf(wParam));
            default:
                return null;
        }
    }

    private nint? Moved(WindowPart? over)
    {
        Point(over, Pointer.Pressed);
        return over is null ? null : 0;
    }

    private nint? Down(WindowPart button, bool first)
    {
        if (first)
        {
            Point(button, button);
        }

        return 0;
    }

    /// <summary>Let go over the button it was pressed on, the button does what it is for.</summary>
    private nint? Up(WindowPart? over)
    {
        var pressed = Pointer.Pressed;
        Point(over, null);
        if (pressed is { } button && pressed == over)
        {
            Press(button);
        }

        return over is null ? null : 0;
    }

    /// <summary>Whether a pointer that has gone down is a finger, a pen's tip or the mouse's first button.</summary>
    private static bool IsFirst(int pointer) => !GetPointerInfo((uint)pointer, out var info) || (info.Flags & 0x10) != 0;

    /// <summary>What a point of the screen is where the frame says it: a button, or an edge while the window has any. Null leaves it to the title bar and the content.</summary>
    private WindowPart? PartAt(nint at)
    {
        var screen = new Win32.Point { X = (short)Win32.LoWord(at), Y = (short)Win32.HiWord(at) };
        var point = screen;
        if (!Win32.IsZoomed(_hwnd) && Win32.ScreenToClient(_hwnd, ref point) && Win32.GetClientRect(_hwnd, out var all))
        {
            var scale = Scale;
            if (WindowOutline.EdgeAt(point.X + 0.5, point.Y + 0.5, all.Right, all.Bottom, Shown * scale, scale) is { } edge)
            {
                return edge;
            }
        }

        return ButtonAt(screen);
    }

    private static WindowPart? ButtonOf(nint part) =>
        (WindowPart)(int)part is var button and (WindowPart.Minimise or WindowPart.Maximise or WindowPart.Close) ? button : null;

    private void Point(WindowPart? pointed, WindowPart? pressed)
    {
        if (Pointer != (pointed, pressed))
        {
            Pointer = (pointed, pressed);
            PointerChanged?.Invoke();
        }

        if (pointed is null)
        {
            _watch.Stop();
        }
        else
        {
            _watch.Start();
        }
    }

    /// <summary>The pointer is not where it was last heard of: it left without a word, or it was a finger that has gone.</summary>
    private void LookAtPointer()
    {
        if (Pointer.Pointed is { } button && (!Win32.GetCursorPos(out var at) || ButtonAt(at) != button))
        {
            Point(null, null);
        }
    }

    private WindowPart? ButtonAt(Win32.Point at)
    {
        if (!Win32.ScreenToClient(_hwnd, ref at))
        {
            return null;
        }

        foreach (var (part, place) in Buttons)
        {
            if (at.X >= place.X && at.X < place.X + place.Width && at.Y >= place.Y && at.Y < place.Y + place.Height)
            {
                return part;
            }
        }

        return null;
    }

    /// <summary>Windows says when a mouse has left the title bar's buttons.</summary>
    private void Track()
    {
        if (!_tracked)
        {
            var leave = new Leaving { Size = (uint)sizeof(Leaving), Flags = 0x12, Window = _hwnd };
            _tracked = TrackMouseEvent(ref leave);
        }
    }

    /// <summary>Windows animates windows as they open and come back.</summary>
    private static bool Animates
    {
        get
        {
            var animation = new Animation { Size = (uint)sizeof(Animation) };
            return SystemParametersInfo(0x0048, animation.Size, ref animation, 0) && animation.On != 0;
        }
    }

    private double Scale => Win32.GetDpiForWindow(_hwnd) is > 0 and var dpi ? dpi / 96.0 : 1;

    private bool IsSquare() => Win32.IsZoomed(_hwnd) || (Arranged is not null && Arranged(_hwnd) != 0);

    private void LookAtShape()
    {
        if (Win32.IsIconic(_hwnd))
        {
            return;
        }

        var (square, maximised) = (IsSquare(), Win32.IsZoomed(_hwnd));
        if (square != _square || maximised != IsMaximised)
        {
            (_square, IsMaximised) = (square, maximised);
            Changed?.Invoke();
            PlaceShadow();
        }
    }

    private void DrawShadow()
    {
        if (_own && _drawn)
        {
            _shadow?.Draw(_radius, _active, _dark, Scale);
            PlaceShadow();
        }
    }

    private void PlaceShadow()
    {
        if (_shadow is null)
        {
            return;
        }

        if (_own && _drawn && !_square && !Win32.IsIconic(_hwnd) && Win32.IsWindowVisible(_hwnd) && Win32.GetWindowRect(_hwnd, out var at))
        {
            _shadow.Place(new PixelRect(at.Left, at.Top, at.Right - at.Left, at.Bottom - at.Top), atOnce: !Animates);
        }
        else
        {
            _shadow.Hide();
        }
    }

    private static delegate* unmanaged<nint, int> FindArranged() =>
        NativeLibrary.TryLoad("user32.dll", out var library) && NativeLibrary.TryGetExport(library, "IsWindowArranged", out var found)
            ? (delegate* unmanaged<nint, int>)found
            : null;

    /// <summary>TRACKMOUSEEVENT: the pointer leaving what is not the content.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct Leaving
    {
        public uint Size;
        public uint Flags;
        public nint Window;
        public uint Hover;
    }

    /// <summary>ANIMATIONINFO.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct Animation
    {
        public uint Size;
        public int On;
    }

    [LibraryImport("user32.dll", EntryPoint = "SystemParametersInfoW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SystemParametersInfo(uint action, uint size, ref Animation animation, uint change);

    /// <summary>POINTER_INFO, as far as it is read.</summary>
    [StructLayout(LayoutKind.Sequential, Size = 96)]
    private struct PointerInfo
    {
        public uint Kind;
        public uint Id;
        public uint Frame;
        public uint Flags;
    }

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool TrackMouseEvent(ref Leaving what);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool GetPointerInfo(uint pointer, out PointerInfo info);
}
