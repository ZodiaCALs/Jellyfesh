using System.Globalization;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Theming;
using Jellyfesh.App.Views;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Services;
using Jellyfesh.ViewModels;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.Graphics;
using WinRT.Interop;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The mini player's window (ADR-0026 §4, ADR-0049): a clear window without a frame, whose content gives it
/// its outline (ClearWindow, MiniPlayerView), above other windows while Keep on Top is on and out of the
/// taskbar, where the app's own button stays. It is as large as the core says, is moved by its background
/// and sized by its edge, and opens where it was the last time (a place belongs to this computer's
/// displays, so it is kept on this device); the first time at the top corner at the end of the screen.
/// With Jellyfesh Pro it hides at the screen's edge: dropped at the left, right or top one it stays there,
/// slides out of sight once the pointer has left it, and a small tab, a window of its own, brings it back.
/// Where it shows, hides and leaves its tab is the core's (MiniDesktop), when it does is EdgeHiding's.
/// </summary>
internal sealed partial class MiniPlayerWindow : Window
{
    /// <summary>Where the window was, "x,y,width,height" in the displays' pixels.</summary>
    private const string PlaceKey = "mini-player-place";

    private readonly AppViewModel _app;
    private readonly DevicePreferences _device;
    private readonly MiniPlayerView _view;
    private readonly nint _hwnd;
    private readonly EdgeHiding _hiding = new((int)TokenValues.Number("MiniWindow.HideDelayMs"), (int)TokenValues.Number("MiniWindow.ShowDelayMs"));
    private readonly DispatcherQueueTimer _wait;
    private MiniPlayerTab? _tab;
    private EdgeDue? _due;
    private MiniDock? _dock;
    private PixelRect _place;
    private PixelRect _start;
    private EventHandler<object>? _slide;
    private bool _open;
    private bool _hidesForSmokeTest;

    public MiniPlayerWindow(AppViewModel app, DevicePreferences device)
    {
        _app = app;
        _device = device;
        Title = AppHost.L.Get("MiniPlayer_Title");
        _hwnd = WindowNative.GetWindowHandle(this);
        _view = new MiniPlayerView();
        Content = _view;
        ClearWindow.Make(this);
        AppWindow.SetPresenter(Frameless());
        AppWindow.IsShownInSwitchers = false;

        _wait = DispatcherQueue.CreateTimer();
        _wait.IsRepeating = false;
        _wait.Tick += (_, _) => TakeDue();
        _view.OpenRequested += () => OpenRequested?.Invoke();
        _view.CloseRequested += () => CloseRequested?.Invoke();
        _view.MenuRequested += ShowMenu;
        _view.PointedChanged += on => Change(() => _hiding.Pointed = on && !_hiding.Hidden);
        _view.FocusedChanged += on => Change(() => _hiding.Focused = on);
        _view.Dragging += OnDragging;
        _view.Dragged += OnDragged;
        app.MiniWindow.PropertyChanged += OnMiniChanged;
        app.PropertyChanged += OnAppChanged;
        ClearWindow.DisplaysChanged += OnDisplaysChanged;
        Closed += OnClosed;
        Follow();
    }

    /// <summary>The cover, or Open Jellyfesh: the app's window again.</summary>
    public event Action? OpenRequested;

    /// <summary>Its Close button, Close Mini Player or Esc.</summary>
    public event Action? CloseRequested;

    /// <summary>The smoke test sees it hide without Pro.</summary>
    internal bool HidesForSmokeTest
    {
        get => _hidesForSmokeTest;
        set
        {
            _hidesForSmokeTest = value;
            DockAgain();
        }
    }

    internal MiniPlayerView View => _view;

    internal nint Handle => _hwnd;

    internal bool IsHidden => _hiding.Hidden;

    internal MiniPlayerTab? Tab => _tab;

    /// <summary>Shows the window where it was; with the keyboard's focus when it was opened with a key.</summary>
    public void Open(bool withKeyboard)
    {
        _open = true;
        var desktop = Desktop();
        _place = KeptPlace() is { } kept && desktop.Shows(kept)
            ? desktop.Resized(kept, _app.MiniWindow.Window)
            : desktop.FirstPlace(_app.MiniWindow.Window, Displays.Of(AppHost.Window.AppWindow.Id));
        Move(_place);
        _view.SetShown(true);
        Motion.Opens(_view);
        AppWindow.Show(activateWindow: withKeyboard);
        if (withKeyboard)
        {
            Win32.SetForegroundWindow(_hwnd);
            _view.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, _view.FocusPlay);
        }

        _view.UpdateSteps();
        DockAgain();
    }

    // ---- what follows the settings and the look ----

    private void OnMiniChanged(object? sender, System.ComponentModel.PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(MiniWindowViewModel.Window) when _open && !_hiding.Dragged:
                // Another layout, size or shape: it grows into the screen. Hidden, it only has its new place.
                var place = Desktop().Resized(_dock is { } dock && _hiding.Hidden ? dock.Shown : _place, _app.MiniWindow.Window);
                if (!_hiding.Hidden)
                {
                    Move(place);
                }

                _place = place;
                DockAgain();
                KeepPlace();
                break;
            case nameof(MiniWindowViewModel.KeepOnTop):
                Follow();
                break;
            case nameof(MiniWindowViewModel.HideAtEdge) when _open:
                DockAgain();
                break;
        }
    }

    private void OnAppChanged(object? sender, System.ComponentModel.PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(AppViewModel.Look) or nameof(AppViewModel.Appearance))
        {
            Follow();
        }
    }

    private void Follow()
    {
        var family = new FontFamily(LookRules.FontFamily(_app.Look));
        _view.FontFamily = family;
        _view.RequestedTheme = _app.Appearance == Core.Appearance.Dark ? ElementTheme.Dark : ElementTheme.Light;
        if (_tab?.Content is FrameworkElement tab)
        {
            tab.RequestedTheme = _view.RequestedTheme; // its glass is the app's, not Windows'
        }

        foreach (var window in new[] { AppWindow, _tab?.AppWindow })
        {
            if (window?.Presenter is OverlappedPresenter presenter)
            {
                presenter.IsAlwaysOnTop = _app.MiniWindow.KeepOnTop;
            }
        }
    }

    internal static OverlappedPresenter Frameless()
    {
        var presenter = OverlappedPresenter.CreateForToolWindow();
        presenter.IsMaximizable = false;
        presenter.IsMinimizable = false;
        presenter.IsResizable = false;
        presenter.IsAlwaysOnTop = true;
        presenter.SetBorderAndTitleBar(false, false);
        return presenter;
    }

    // ---- its place ----

    private MiniDesktop Desktop() => new(_app.Services.Core, Displays.All());

    private void Move(PixelRect place)
    {
        _place = place;
        AppWindow.MoveAndResize(new RectInt32(place.X, place.Y, place.Width, place.Height));
    }

    private PixelRect? KeptPlace()
    {
        var parts = _device.Get(PlaceKey)?.Split(',') ?? [];
        var numbers = parts.Select(p => int.TryParse(p, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var n) ? n : (int?)null).ToArray();
        return numbers is [{ } x, { } y, > 0 and { } width, > 0 and { } height] ? new(x, y, width, height) : null;
    }

    /// <summary>Where it opens the next time: where it shows, never where it is hidden.</summary>
    private void KeepPlace()
    {
        var place = _dock?.Shown ?? _place;
        _device.Set(PlaceKey, string.Create(CultureInfo.InvariantCulture, $"{place.X},{place.Y},{place.Width},{place.Height}"));
    }

    private void OnDisplaysChanged() => DispatcherQueue.TryEnqueue(() =>
    {
        if (!_open)
        {
            return;
        }

        var desktop = Desktop();
        var was = _dock?.Shown ?? _place;
        var place = desktop.Shows(was) ? desktop.Resized(was, _app.MiniWindow.Window) : desktop.FirstPlace(_app.MiniWindow.Window, Displays.All()[0]);
        if (place != was)
        {
            _hiding.Moved(); // it shows there first, at an edge too
        }

        if (!_hiding.Hidden && place != _place)
        {
            Move(place);
        }

        _place = place;
        DockAgain();
    });

    // ---- moving it, and dragging its edge ----

    private void OnDragging(bool on)
    {
        if (on)
        {
            StopSlide();
            _start = _place;
        }
        else
        {
            _app.MiniWindow.EndDrag();
        }

        Change(() => _hiding.Dragged = on);
        if (!on)
        {
            _place = Desktop().Resized(_place, _app.MiniWindow.Window); // of a display of another scale
            Move(_place);
            DockAgain();
            KeepPlace();
        }
    }

    private void OnDragged(MiniEdge? edge, int x, int y)
    {
        if (edge is { } side)
        {
            var scale = Desktop().ScaleAt(_start);
            var (width, height) = side.Size(_start.Width / scale, _start.Height / scale, x / scale, y / scale, _app.MiniWindow.Window.Limits.Square);
            var window = _app.MiniWindow.Drag(width, height);
            Move(side.Place(_start, (int)Math.Round(window.Width * scale), (int)Math.Round(window.Height * scale)));
        }
        else
        {
            var scale = Desktop().ScaleAt(_start with { X = _start.X + x, Y = _start.Y + y });
            var window = _app.MiniWindow.Window;
            Move(new(_start.X + x, _start.Y + y, (int)Math.Round(window.Width * scale), (int)Math.Round(window.Height * scale)));
        }
    }

    // ---- its menu ----

    private void ShowMenu(Point at)
    {
        // Windows closes a menu when its window is left, so the window has to be the active one first.
        Win32.SetForegroundWindow(_hwnd);
        var menu = MiniPlayerMenu.Make(_app.MiniWindow, () => OpenRequested?.Invoke(), () => CloseRequested?.Invoke());
        Change(() => _hiding.MenuOpen = true);
        menu.Closed += (_, _) => Change(() => _hiding.MenuOpen = false);
        menu.ShowAt(_view, new Microsoft.UI.Xaml.Controls.Primitives.FlyoutShowOptions { Position = at });
        LastMenu = menu;
    }

    internal MenuFlyout? LastMenu { get; private set; }

    // ---- hiding at the screen's edge ----

    /// <summary>Whether the window hides at an edge where it is now: asked when a drag ends, the window changes or the displays do.</summary>
    private void DockAgain()
    {
        var place = _dock is { } before && _hiding.Hidden ? before.Shown : _place;
        var next = _app.MiniWindow.Window.HideAtEdge || HidesForSmokeTest ? Desktop().Dock(place) : null;
        _dock = next;
        if (next is not null && !_hiding.Hidden && next.Shown != _place)
        {
            Move(next.Shown);
        }
        else if (next is not null && _hiding.Hidden)
        {
            Move(next.Hidden);
            _tab?.Place(next, Desktop().ScaleAt(next.Shown));
        }

        Change(() => _hiding.Docked = next is not null);
    }

    /// <summary>Something happened to the window: what is due next waits for as long as it has to.</summary>
    private void Change(Action happened)
    {
        happened();
        if (_hiding.Due != _due)
        {
            Await(_hiding.Due);
        }
    }

    private void Await(EdgeDue? due)
    {
        _due = due;
        _wait.Stop();
        if (due is { } next)
        {
            _wait.Interval = TimeSpan.FromMilliseconds(Math.Max(1, next.AfterMs));
            _wait.Start();
        }
    }

    private void TakeDue()
    {
        _wait.Stop();
        if (!_open || _due is not { } due)
        {
            return;
        }

        if (due.Step == EdgeStep.Hide)
        {
            if (_dock is not { } dock)
            {
                return;
            }

            // Between the window and the edge, or on a window that came to it, the pointer is with it still.
            var pointer = Displays.Pointer();
            if (pointer.Shared(dock.Shown) > 0 || pointer.Shared(dock.Tab) > 0)
            {
                Await(due);
                return;
            }

            _hiding.Take(EdgeStep.Hide);
            _due = _hiding.Due;
            Slide(dock.Shown, dock.Hidden, leaving: true, () =>
            {
                AppWindow.Hide();
                ShowTab(dock);
            });
        }
        else
        {
            ComeBack(withKeyboard: false);
        }
    }

    /// <summary>The window back from the edge: at its tab, a click on it, or a key.</summary>
    public void ComeBack(bool withKeyboard)
    {
        if (!_hiding.Hidden)
        {
            return;
        }

        _tab?.AppWindow.Hide();
        _hiding.Take(EdgeStep.Show);
        var to = _dock?.Shown ?? Desktop().Resized(_place, _app.MiniWindow.Window);
        var from = _dock?.Hidden ?? to;
        Move(from);
        AppWindow.Show(activateWindow: withKeyboard);
        if (withKeyboard)
        {
            Win32.SetForegroundWindow(_hwnd);
            _view.FocusPlay();
        }

        Slide(from, to, leaving: false, KeepPlace);
        Change(static () => { });
    }

    /// <summary>Moves the window past the edge or back, frame by frame, or fades it where it is under Reduce Motion.</summary>
    private void Slide(PixelRect from, PixelRect to, bool leaving, Action then)
    {
        StopSlide();
        if (_app.ReduceMotion)
        {
            // It does not move while it can be seen.
            Move(leaving ? from : to);
            var pace = (leaving ? Movement.Leaves(_app.Moving) : Movement.Arrives(_app.Moving)).Fade;
            Motion.Fade(_view, leaving ? 0 : 1, pace);
            var wait = DispatcherQueue.CreateTimer();
            wait.IsRepeating = false;
            wait.Interval = TimeSpan.FromMilliseconds(Math.Max(1, pace.Ms));
            wait.Tick += (_, _) =>
            {
                if (_hiding.Hidden == leaving)
                {
                    Move(to);
                    then();
                }
            };
            wait.Start();
            return;
        }

        _view.Opacity = 1;
        var curve = leaving ? TokenValues.Exit : TokenValues.Fluid;
        var length = TokenValues.Number(leaving ? "MiniWindow.SlideOutMs" : "MiniWindow.SlideInMs");
        var began = System.Diagnostics.Stopwatch.GetTimestamp();
        _slide = (_, _) =>
        {
            var share = Math.Min(1, System.Diagnostics.Stopwatch.GetElapsedTime(began).TotalMilliseconds / length);
            var done = curve.Ease(share);
            Move(new(
                from.X + (int)Math.Round((to.X - from.X) * done),
                from.Y + (int)Math.Round((to.Y - from.Y) * done),
                to.Width,
                to.Height));
            if (share >= 1)
            {
                StopSlide();
                then();
            }
        };
        CompositionTarget.Rendering += _slide;
    }

    private void StopSlide()
    {
        if (_slide is not null)
        {
            CompositionTarget.Rendering -= _slide;
            _slide = null;
        }
    }

    private void ShowTab(MiniDock dock)
    {
        if (!_hiding.Hidden || !_open)
        {
            return;
        }

        if (_tab is null)
        {
            _tab = new MiniPlayerTab();
            _tab.Pointed += on => Change(() => _hiding.Pointed = on && _hiding.Hidden);
            _tab.Pressed += withKeyboard => ComeBack(withKeyboard);
            Follow();
        }

        _tab.Place(dock, Desktop().ScaleAt(dock.Shown));
        _tab.AppWindow.Show(activateWindow: false);

        // A pointer that came before the tab could hear of it, and rests there, is seen once it could.
        var look = DispatcherQueue.CreateTimer();
        look.IsRepeating = false;
        look.Interval = TimeSpan.FromMilliseconds(250);
        look.Tick += (_, _) =>
        {
            if (_open && _hiding.Hidden && _dock is { } at && Displays.Pointer().Shared(at.Tab) > 0)
            {
                Change(() => _hiding.Pointed = true);
            }
        };
        look.Start();
    }

    private void OnClosed(object sender, WindowEventArgs args)
    {
        _open = false;
        _wait.Stop();
        StopSlide();
        _app.MiniWindow.PropertyChanged -= OnMiniChanged;
        _app.PropertyChanged -= OnAppChanged;
        ClearWindow.DisplaysChanged -= OnDisplaysChanged;
        _view.Leave();
        _tab?.Close();
        _tab = null;
    }
}

/// <summary>
/// The tab that stays at the screen's edge while the mini player is hidden there: a pill of its glass with a
/// grip along it. Pointing at it, or a click, brings the window back.
/// </summary>
internal sealed partial class MiniPlayerTab : Window
{
    private readonly Border _grip = new() { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, CornerRadius = new CornerRadius(1.5) };
    private readonly Border _pill = new() { BorderThickness = new Thickness(1) };
    private readonly SystemBackdropElement _material = new() { SystemBackdrop = new DesktopAcrylicBackdrop() };
    private readonly Button _button;

    public MiniPlayerTab()
    {
        var resources = Application.Current.Resources;
        var name = AppHost.L.Get("MiniPlayer_Show");
        Title = name;
        _pill.Background = (Brush)resources["JfVeilSurface"];
        _pill.BorderBrush = (Brush)resources["JfGlassEdge"];
        _pill.Child = _grip;
        var face = new Grid();
        face.Children.Add(_material);
        face.Children.Add(_pill);
        _button = new Button { Content = face, Style = (Style)resources["JfBareButtonStyle"], MinWidth = 0, MinHeight = 0 };
        AutomationProperties.SetName(_button, name);
        ToolTipService.SetToolTip(_button, name);
        _button.Click += (_, _) => Pressed?.Invoke(_button.FocusState == FocusState.Keyboard);
        _button.PointerEntered += (_, _) => Point(true);
        _button.PointerMoved += (_, _) => Point(true); // it is hidden under the pointer, which then comes a second time without entering
        _button.PointerExited += (_, _) => Point(false);
        Content = new Grid { Children = { _button } };
        ClearWindow.Make(this);
        AppWindow.SetPresenter(MiniPlayerWindow.Frameless());
        AppWindow.IsShownInSwitchers = false;
        Point(false);
    }

    internal nint Handle => WindowNative.GetWindowHandle(this);

    /// <summary>What shows of it, for the smoke test to point at.</summary>
    internal FrameworkElement Face => _button;

    /// <summary>The pointer came on the tab or left it.</summary>
    public event Action<bool>? Pointed;

    /// <summary>It was clicked, or pressed with a key (true).</summary>
    public event Action<bool>? Pressed;

    /// <summary>
    /// Upright at a side of the screen, lying at its top, on a display of this scale. Windows gives the window a least
    /// size (38 px across, and the tab is 12): what is too much of it stands past the edge, where no display is.
    /// </summary>
    public void Place(MiniDock dock, double scale)
    {
        var (at, edge) = (dock.Tab, dock.Edge);
        (_grip.Width, _grip.Height) = edge == WindowEdge.Top ? (28.0, 3.0) : (3.0, 28.0);
        (_button.Width, _button.Height) = (at.Width / scale, at.Height / scale);
        _button.HorizontalAlignment = edge == WindowEdge.Left ? HorizontalAlignment.Right : HorizontalAlignment.Left;
        _button.VerticalAlignment = edge == WindowEdge.Top ? VerticalAlignment.Bottom : VerticalAlignment.Top;
        _material.CornerRadius = _pill.CornerRadius = _button.CornerRadius = new CornerRadius(Math.Min(at.Width, at.Height) / scale / 2);
        Colour(false);

        // On its display first: one of another scale changes the window's size.
        AppWindow.Move(new PointInt32(at.X, at.Y));
        AppWindow.Resize(new SizeInt32(at.Width, at.Height));
        var size = AppWindow.Size;
        AppWindow.Move(new PointInt32(
            edge == WindowEdge.Left ? at.X + at.Width - size.Width : at.X,
            edge == WindowEdge.Top ? at.Y + at.Height - size.Height : at.Y));
    }

    private void Point(bool on)
    {
        Colour(on);
        Pointed?.Invoke(on);
    }

    private void Colour(bool pointed) => _grip.Background = (Brush)Application.Current.Resources[pointed ? "JfInk70" : "JfInk30"];
}
