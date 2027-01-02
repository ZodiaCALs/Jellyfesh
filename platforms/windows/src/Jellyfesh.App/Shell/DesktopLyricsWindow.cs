using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Theming;
using Jellyfesh.Drawing;
using Jellyfesh.Formatting;
using Microsoft.UI;
using Microsoft.UI.Input;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.Graphics;
using WinRT.Interop;

namespace Jellyfesh.App.Shell;

/// <summary>
/// Desktop Lyrics (docs/ui.md, "Discover, details, comments and the lyrics bar"): the line being
/// sung and the next one in a small window of its own that stays above other apps, on a sheet of glass
/// with the panels' round corners (LyricsGlass), at the bottom of the screen. It is dragged anywhere on
/// its glass and sized by its edges; Lock lets clicks pass through to what lies beneath (a layered
/// window with WS_EX_TRANSPARENT), unlocked again from the player's More menu or by turning Desktop
/// Lyrics off; its close button turns the setting off. What it shows is the lyrics bar's
/// (LyricsBarPresenter); it draws only while open.
/// </summary>
internal sealed partial class DesktopLyricsWindow : Window
{
    /// <summary>The least room both lines need, in epx.</summary>
    private const double LeastWidth = 320;
    private const double LeastHeight = 104;

    /// <summary>The line being sung and the next one, as on the Mac.</summary>
    private const double CurrentSize = 30;
    private const double NextSize = 20;

    /// <summary>The tools' size (Styles/Buttons.xaml, JfSmallCircleStyle).</summary>
    private const double Tools = 28;

    private readonly LyricsBarPresenter _bar;
    private readonly LyricsBarLine _current = new() { LineFontSize = CurrentSize };
    private readonly LyricsBarLine _next = new() { LineFontSize = NextSize, Dim = true };
    private readonly StackPanel _tools = new() { Orientation = Orientation.Horizontal, Spacing = 4, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Top, Opacity = 0 };
    private readonly LyricsGlass _glass = new();
    private readonly nint _hwnd;

    /// <summary>A press on the glass: where the pointer and the window were then, in the displays' pixels, and the edge it is on.</summary>
    private (PixelRect Pointer, PixelRect Window, MiniEdge? Edge)? _press;

    /// <summary>The colour the current line's words light up in (the look's, or the accent).</summary>
    public Brush? Highlight
    {
        get => _current.Highlight;
        set => _current.Highlight = value;
    }

    /// <summary>The app's appearance: its lines have the app's colours, so its glass has to be as light or dark, whatever Windows is.</summary>
    public ElementTheme Theme
    {
        set => _glass.RequestedTheme = value;
    }

    /// <summary>Its lines are this many times their size: the look's text size (the Lyrics Size is Now Playing's alone).</summary>
    public double TextSize
    {
        set
        {
            _current.LineFontSize = CurrentSize * value;
            _next.LineFontSize = NextSize * value;
        }
    }

    /// <summary>The corner radius of its glass, in epx: the panels' (Customize's Corners changes it).</summary>
    public double Corner
    {
        set
        {
            _glass.Corner = value;
            _tools.Margin = new Thickness(WindowOutline.CornerInset(value, Tools, 8));
        }
    }

    public DesktopLyricsWindow(LyricsBarPresenter bar, ILocalizer l, Action close)
    {
        _bar = bar;
        Title = l.Get("DesktopLyrics_Title");
        _hwnd = WindowNative.GetWindowHandle(this);

        var lines = new StackPanel { Spacing = 6, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(24, 12, 24, 12) };
        lines.Children.Add(_current);
        lines.Children.Add(_next);
        var lockButton = Tool("IconLock", l.Get("DesktopLyrics_Lock"), () => Lock(true));
        var closeButton = Tool("IconClose", l.Get("DesktopLyrics_Close"), close);
        _tools.Children.Add(lockButton);
        _tools.Children.Add(closeButton);
        CloseForSmokeTest = closeButton;
        _glass.Children.Add(lines);
        _glass.Children.Add(_tools);
        AutomationProperties.SetName(_glass, Title);
        Presses.Follow(_glass);

        // The tools show while the pointer is over the window; the glass drags it.
        _glass.PointerEntered += (_, _) => _tools.Opacity = 1;
        _glass.PointerExited += (_, _) => _tools.Opacity = 0;
        _glass.PointerPressed += OnPointerPressed;
        _glass.PointerMoved += OnPointerMoved;
        _glass.PointerReleased += (_, e) => _glass.ReleasePointerCapture(e.Pointer);
        _glass.PointerCaptureLost += (_, _) => _press = null;
        Content = _glass;
        Corner = TokenValues.Number("Radius.2xl");
        ClearWindow.Make(this);
        AppWindow.SetPresenter(MiniPlayerWindow.Frameless());
        AppWindow.IsShownInSwitchers = false;
        Place();

        _bar.PropertyChanged += OnBarChanged;
        _bar.SweepChanged += OnSweep;
        _bar.Show(true);
        ShowLines();
        Closed += (_, _) =>
        {
            _bar.PropertyChanged -= OnBarChanged;
            _bar.SweepChanged -= OnSweep;
            _bar.Show(false);
        };
    }

    /// <summary>Clicks pass through to the apps beneath while locked.</summary>
    public bool IsLocked { get; private set; }

    /// <summary>Its close button, for the smoke test to click.</summary>
    internal FrameworkElement CloseForSmokeTest { get; }

    /// <summary>Raised when locked or unlocked (the More menu offers Unlock while locked).</summary>
    public event Action? LockChanged;

    /// <summary>Locks (clicks pass through) or unlocks the window.</summary>
    public void Lock(bool locked)
    {
        var style = Win32.GetWindowLongPtr(_hwnd, Win32.GWL_EXSTYLE);
        if (locked)
        {
            Win32.SetWindowLongPtr(_hwnd, Win32.GWL_EXSTYLE, style | Win32.WS_EX_LAYERED | Win32.WS_EX_TRANSPARENT);
            Win32.SetLayeredWindowAttributes(_hwnd, 0, 255, Win32.LWA_ALPHA); // fully drawn, only hit testing changes
            _tools.Opacity = 0;
        }
        else
        {
            Win32.SetWindowLongPtr(_hwnd, Win32.GWL_EXSTYLE, style & ~(Win32.WS_EX_LAYERED | Win32.WS_EX_TRANSPARENT));
        }

        IsLocked = locked;
        LockChanged?.Invoke();
    }

    /// <summary>The bar's lines now, then as they change.</summary>
    private void ShowLines()
    {
        _current.Line = _bar.Line;
        _next.Line = _bar.Next;
        _current.ApplySweep(_bar.Sweep);
    }

    private void OnBarChanged(object? sender, System.ComponentModel.PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(LyricsBarPresenter.Line) or nameof(LyricsBarPresenter.Next))
        {
            ShowLines();
        }
    }

    private void OnSweep(SweepState? sweep) => _current.ApplySweep(sweep);

    /// <summary>Bottom centre of the screen the main window is on, above the taskbar.</summary>
    private void Place()
    {
        var area = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary).WorkArea;
        var scale = Win32.GetDpiForWindow(_hwnd) / 96.0;
        var width = (int)Math.Min(area.Width * 0.8, 900 * scale);
        var height = (int)(150 * scale);
        AppWindow.MoveAndResize(new RectInt32(area.X + ((area.Width - width) / 2), area.Y + area.Height - height - (int)(48 * scale), width, height));
    }

    /// <summary>
    /// The window is moved by its glass and sized by its edges, as the mini player's is: it takes the pointer and
    /// goes where that goes. Windows' own way, a press sent to the title bar the window does not have, did not move
    /// it with a real mouse.
    /// </summary>
    private void OnPointerPressed(object sender, PointerRoutedEventArgs e)
    {
        var point = e.GetCurrentPoint(_glass);
        if ((e.OriginalSource is DependencyObject source && IsInside(source, _tools))
            || (e.Pointer.PointerDeviceType == PointerDeviceType.Mouse && !point.Properties.IsLeftButtonPressed))
        {
            return;
        }

        if (_glass.CapturePointer(e.Pointer))
        {
            var (at, size) = (AppWindow.Position, AppWindow.Size);
            _press = (Displays.Pointer(e, _glass), new PixelRect(at.X, at.Y, size.Width, size.Height), _glass.EdgeAt(point.Position));
        }
    }

    private void OnPointerMoved(object sender, PointerRoutedEventArgs e)
    {
        if (_press is not { } press)
        {
            _glass.PointAt(_glass.EdgeAt(e.GetCurrentPoint(_glass).Position));
            return;
        }

        var now = Displays.Pointer(e, _glass);
        var (x, y) = (now.X - press.Pointer.X, now.Y - press.Pointer.Y);
        if (press.Edge is { } edge)
        {
            var scale = Win32.GetDpiForWindow(_hwnd) / 96.0;
            var (width, height) = edge.Size(press.Window.Width, press.Window.Height, x, y, square: false);
            var place = edge.Place(press.Window, (int)Math.Max(width, LeastWidth * scale), (int)Math.Max(height, LeastHeight * scale));
            AppWindow.MoveAndResize(new RectInt32(place.X, place.Y, place.Width, place.Height));
        }
        else
        {
            AppWindow.Move(new PointInt32(press.Window.X + x, press.Window.Y + y));
        }
    }

    private static bool IsInside(DependencyObject element, DependencyObject container)
    {
        for (var e = element; e is not null; e = VisualTreeHelper.GetParent(e))
        {
            if (ReferenceEquals(e, container))
            {
                return true;
            }
        }

        return false;
    }

    private static Button Tool(string glyph, string name, Action click)
    {
        var button = new Button { Content = new StrokeIcon { Data = Bind.Glyph(glyph) }, Style = (Style)Application.Current.Resources["JfSmallCircleStyle"] };
        AutomationProperties.SetName(button, name);
        ToolTipService.SetToolTip(button, name);
        button.Click += (_, _) => click();
        return button;
    }
}

/// <summary>
/// The glass Desktop Lyrics is on, which gives its window (ClearWindow) the outline: the acrylic of what is
/// behind it with the Veil's tint, solid without transparency, in the panels' round corners, and one thin
/// edge, as the mini player's.
/// </summary>
internal sealed partial class LyricsGlass : Grid
{
    private readonly SystemBackdropElement _material = new() { SystemBackdrop = new DesktopAcrylicBackdrop() };
    private readonly Border _veil = new();
    private readonly Border _edge = new() { BorderThickness = new Thickness(1), IsHitTestVisible = false };
    private double _corner;

    public LyricsGlass()
    {
        var resources = Application.Current.Resources;
        Background = new SolidColorBrush(Colors.Transparent); // so that all of it takes the pointer
        _veil.Background = (Brush)resources["JfVeilSurface"];
        _edge.BorderBrush = (Brush)resources["JfGlassEdge"];
        Canvas.SetZIndex(_edge, 1);
        Children.Add(_material);
        Children.Add(_veil);
        Children.Add(_edge);
    }

    /// <summary>The corners' radius, in epx.</summary>
    public double Corner
    {
        get => _corner;
        set
        {
            _corner = value;
            _material.CornerRadius = _veil.CornerRadius = _edge.CornerRadius = new CornerRadius(value);
        }
    }

    /// <summary>The edge at a point of the glass; null inside it.</summary>
    public MiniEdge? EdgeAt(Point at) => MiniEdge.At(at.X, at.Y, ActualWidth, ActualHeight, _corner);

    /// <summary>The pointer is on this edge, or on none: the cursor says so.</summary>
    public void PointAt(MiniEdge? edge) => ProtectedCursor = EdgeCursor.Of(edge);
}
