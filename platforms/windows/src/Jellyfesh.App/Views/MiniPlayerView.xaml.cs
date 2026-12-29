using System.ComponentModel;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI;

namespace Jellyfesh.App.Views;

/// <summary>What the mini player's window shows (MiniPlayerView.xaml), at the core's lengths; the window moves and sizes itself as it asks.</summary>
public sealed partial class MiniPlayerView : UserControl
{
    /// <summary>How far the pointer moves before a press on the window is a drag.</summary>
    private const double Slop = 3;

    private readonly Brush _white = new SolidColorBrush(Microsoft.UI.Colors.White);
    private readonly Brush _faintWhite = new SolidColorBrush(Color.FromArgb(26, 255, 255, 255));
    private MiniWindow _window = MiniWindow.Default;
    private bool _pointed;
    private bool _focused;
    private bool _shown;

    /// <summary>A press on the window: the pointer it captured, where it began (in the displays' pixels), and the edge it is on.</summary>
    private (Pointer Pointer, PixelRect From, MiniEdge? Edge, bool Began)? _press;

    public MiniPlayerView()
    {
        Shell = AppHost.App;
        Player = Shell.Player;
        Mini = Shell.MiniWindow;
        InitializeComponent();
        Material.SystemBackdrop = new DesktopAcrylicBackdrop();
        var dark = Color.FromArgb((byte)Math.Round(255 * TokenValues.Number("MiniWindow.Scrim")), 0, 0, 0);
        var fade = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(0, 1) };
        fade.GradientStops.Add(new GradientStop { Offset = 0, Color = Color.FromArgb(0, 0, 0, 0) });
        fade.GradientStops.Add(new GradientStop { Offset = 1, Color = dark });
        VeilFade.Fill = fade;
        VeilDark.Fill = new SolidColorBrush(dark);
        RingRest.Stroke = new SolidColorBrush(Color.FromArgb(102, 0, 0, 0));
        RingDone.Stroke = new SolidColorBrush(Color.FromArgb(235, 255, 255, 255));

        Player.MiniProgress.PropertyChanged += OnProgressChanged;
        Mini.PropertyChanged += OnMiniChanged;
        Shell.PropertyChanged += OnShellChanged;
        Shell.LyricsBar.PropertyChanged += OnLyricsChanged;
        Shell.LyricsBar.SweepChanged += SungLine.ApplySweep;
        SungLine.Highlight = LyricsLook.BarHighlight(Shell.Look);
        SungLine.LineHeight = MiniPlaces.LineHeight;
        Lines.Spacing = MiniPlaces.LineSpacing;
        GotFocus += (_, _) => FollowFocus();
        LostFocus += (_, _) => FollowFocus();

        // The app's keys work here too; Back's closes it.
        PreviewKeyDown += (_, e) => AppHost.Window.OnKey(e, XamlRoot, first: true);
        KeyDown += (_, e) => AppHost.Window.OnKey(e, XamlRoot, first: false);
        Lay();
    }

    public AppViewModel Shell { get; }

    public PlayerViewModel Player { get; }

    public MiniWindowViewModel Mini { get; }

    /// <summary>The cover was clicked, or a Cover double-clicked: the app's window.</summary>
    public event Action? OpenRequested;

    public event Action? CloseRequested;

    /// <summary>Its menu, at a point of the window.</summary>
    public event Action<Point>? MenuRequested;

    /// <summary>The pointer came on the window or left it.</summary>
    public event Action<bool>? PointedChanged;

    /// <summary>The keyboard's focus came into the window or left it.</summary>
    public event Action<bool>? FocusedChanged;

    /// <summary>The person moves the window (no edge) or drags its edge: by how much since the press, in the displays' pixels.</summary>
    public event Action<MiniEdge?, int, int>? Dragged;

    /// <summary>The drag begins, or is over.</summary>
    public event Action<bool>? Dragging;

    /// <summary>Close shows, and over a cover the lines and the buttons.</summary>
    internal bool ShowsControlsForSmokeTest => _pointed || _focused;

    /// <summary>A part of it to point at: PlayButton, CoverButton, CloseButton.</summary>
    internal FrameworkElement PartForSmokeTest(string name) => (FrameworkElement)FindName(name);

    /// <summary>Opened with a key: the focus on Play.</summary>
    public void FocusPlay() => PlayButton.Focus(FocusState.Keyboard);

    /// <summary>The window closed: nothing of the app holds it any more.</summary>
    public void Leave()
    {
        SetShown(false);
        Player.MiniProgress.PropertyChanged -= OnProgressChanged;
        Mini.PropertyChanged -= OnMiniChanged;
        Shell.PropertyChanged -= OnShellChanged;
        Shell.LyricsBar.PropertyChanged -= OnLyricsChanged;
        Shell.LyricsBar.SweepChanged -= SungLine.ApplySweep;
    }

    /// <summary>The window can be seen: the lyrics bar's line runs only while it can.</summary>
    public void SetShown(bool shown)
    {
        if (shown != _shown)
        {
            _shown = shown;
            Shell.LyricsBar.Show(shown);
            ShowSung();
        }
    }

    // ---- the parts, at the core's lengths ----

    private void OnMiniChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(MiniWindowViewModel.Window))
        {
            Lay();
        }
    }

    private void OnShellChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(AppViewModel.Look))
        {
            SungLine.Highlight = LyricsLook.BarHighlight(Shell.Look);
        }
    }

    /// <summary>Every part for the window there is now.</summary>
    private void Lay()
    {
        var w = _window = Mini.Window;
        var places = MiniPlaces.Of(w);
        var cover = w.Layout == MiniPlayerLayout.Cover;
        var corner = new CornerRadius(w.Corner);
        Outline.CornerRadius = Edge.CornerRadius = Material.CornerRadius = corner;
        Edge.Visibility = Bind.Visible(w.Progress != MiniWindowProgress.Ring);

        Picture.Visibility = NoPicture.Visibility = Veil.Visibility = Bind.Visible(cover); // under the picture, which a song may not have
        CoverButton.Visibility = Bind.Visible(!cover);
        CoverButton.CornerRadius = new CornerRadius(w.CoverCorner);
        Put(CoverButton, places.Cover);

        // The lines from the top of their room in a card, to its bottom over a cover, in the middle of a bar.
        Put(LinesRoom, places.Lines);
        Lines.VerticalAlignment = cover ? VerticalAlignment.Bottom : w.Layout == MiniPlayerLayout.Bar ? VerticalAlignment.Center : VerticalAlignment.Top;
        FirstLine.TextAlignment = SecondLine.TextAlignment = cover ? TextAlignment.Center : TextAlignment.Start;
        FirstLine.Foreground = cover ? _white : Ink("JfInk90");
        SecondLine.Foreground = cover ? _white : Ink("JfInk70");
        foreach (var (line, size) in new[] { (FirstLine, w.Title * w.TextScale), (SecondLine, w.Second * w.TextScale) })
        {
            line.FontSize = size;
            line.LineHeight = TextScale.Shown(size) * MiniPlaces.LineHeight;
        }

        SungLine.LineFontSize = w.Lyric * w.TextScale;
        SungLine.OnCover = cover ? _white : null;
        SungLine.HorizontalAlignment = cover ? HorizontalAlignment.Center : HorizontalAlignment.Stretch;
        ShowSung();

        Put(Buttons, places.Buttons);
        Size(PreviousButton, w.Skip);
        Size(NextButton, w.Skip);
        Size(PlayButton, w.Play);
        PreviousIcon.Size = NextIcon.Size = PlayGlyph.Size = StrokeIcon.BoxFor(w.Glyph);
        PreviousButton.Foreground = NextButton.Foreground = cover ? _white : Ink("JfInk90");

        Put(CloseButton, places.Close);
        CloseIcon.Size = StrokeIcon.BoxFor(Math.Round(w.Close * 0.45));
        CloseButton.Background = cover ? VeilDark.Fill : new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        CloseButton.Foreground = cover ? _white : Ink("JfInk70");

        Line.Visibility = Bind.Visible(w.Progress == MiniWindowProgress.Line);
        Put(Line, places.Progress);
        LineRest.Background = cover ? _faintWhite : Ink("JfInk10"); // white like all that lies over a cover
        LineDone.Background = cover ? _white : Ink("JfInk90");
        Ring.Visibility = Bind.Visible(w.Progress == MiniWindowProgress.Ring);
        RingRest.StrokeThickness = RingDone.StrokeThickness = w.ProgressWidth;
        UpdateSteps();
        DrawProgress();
        ShowControls(animate: false);
    }

    private static void Put(FrameworkElement part, WindowRect place)
    {
        Canvas.SetLeft(part, place.X);
        Canvas.SetTop(part, place.Y);
        part.Width = Math.Max(0, place.Width);
        part.Height = Math.Max(0, place.Height);
    }

    private static void Size(Button button, float side) => button.Width = button.Height = side;

    private static Brush Ink(string key) => (Brush)Application.Current.Resources[key];

    // ---- the line being sung ----

    private void OnLyricsChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(LyricsBarPresenter.Line) or nameof(LyricsBarPresenter.HasLine))
        {
            ShowSung();
        }
    }

    /// <summary>The sung line has a row of its own, or the artist's while there is one; where there is room for one line there is none.</summary>
    private void ShowSung()
    {
        var bar = Shell.LyricsBar;
        var lines = MiniPlaces.LinesIn(_window, TextScale.Shown);
        var sings = _window.Lyrics && lines != MiniWindowLines.One && bar.HasLine;
        SungLine.Line = sings ? bar.Line : null;
        SungLine.ApplySweep(bar.Sweep);
        SungLine.Visibility = Bind.Visible(sings);
        SecondLine.Visibility = Bind.Visible(lines == MiniWindowLines.Three || (lines == MiniWindowLines.Two && !sings));
    }

    // ---- the progress ----

    /// <summary>One step per device pixel of the line, or of the ring (the presenter redraws only then).</summary>
    public void UpdateSteps()
    {
        var length = _window.Progress == MiniWindowProgress.Ring ? Math.PI * (_window.Width - _window.ProgressWidth) : Line.Width;
        Player.MiniProgress.Steps = SeekGeometry.LineSteps(double.IsFinite(length) ? length : 0, XamlRoot?.RasterizationScale ?? 1);
    }

    private void OnProgressChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(ProgressPresenter.Fraction))
        {
            DrawProgress();
        }
    }

    private void OnLineSizeChanged(object sender, SizeChangedEventArgs e) => DrawProgress();

    private void DrawProgress()
    {
        var fraction = Math.Clamp(Player.MiniProgress.Fraction, 0, 1);
        if (_window.Progress == MiniWindowProgress.Line)
        {
            LineDone.Width = SeekGeometry.LineLength(fraction, Line.Width);
            return;
        }

        // From the top, clockwise; a whole circle is two halves, since an arc that ends where it begins is none.
        var radius = Math.Max(0, (_window.Width - _window.ProgressWidth) / 2.0);
        var middle = _window.Width / 2.0;
        Point At(double share) => new(middle + (radius * Math.Sin(2 * Math.PI * share)), middle - (radius * Math.Cos(2 * Math.PI * share)));
        ArcSegment Arc(double share) => new() { Size = new Size(radius, radius), Point = At(share), SweepDirection = SweepDirection.Clockwise };
        var figure = new PathFigure { StartPoint = At(0) };
        if (fraction > 0.5)
        {
            figure.Segments.Add(Arc(0.5));
        }

        figure.Segments.Add(Arc(fraction));
        var ring = new PathGeometry();
        ring.Figures.Add(figure);
        RingDone.Data = fraction > 0 ? ring : null;
    }

    // ---- what shows while it is pointed at ----

    private void OnPointerEntered(object sender, PointerRoutedEventArgs e) => Point(true);

    /// <summary>The pointer has left the window: going from the ground to a button on it is no leaving. The event's place may be the last one inside.</summary>
    private void OnPointerExited(object sender, PointerRoutedEventArgs e)
    {
        Point(false);
        ProtectedCursor = null;
    }

    private void Point(bool on)
    {
        if (on != _pointed)
        {
            _pointed = on;
            ShowControls(animate: true);
            PointedChanged?.Invoke(on);
        }
    }

    /// <summary>The keyboard is in the window: it was brought there with it, not with a click.</summary>
    private void FollowFocus()
    {
        var focused = XamlRoot is { } root && FocusManager.GetFocusedElement(root) is Control { FocusState: FocusState.Keyboard };
        if (focused != _focused)
        {
            _focused = focused;
            ShowControls(animate: true);
            FocusedChanged?.Invoke(focused);
        }
    }

    /// <summary>Close, and over a cover the lines and the buttons: there while the window is pointed at or has the keyboard.</summary>
    private void ShowControls(bool animate)
    {
        var shown = _pointed || _focused;
        var duration = !animate ? TimeSpan.Zero : Shell.ReduceMotion ? TokenValues.Duration(1) : TimeSpan.FromMilliseconds(TokenValues.Number("MiniWindow.ControlsMs"));
        Motion.Fade(CloseButton, shown ? 1 : 0, duration, TokenValues.Fluid);
        var over = _window.Layout == MiniPlayerLayout.Cover;
        foreach (var part in new UIElement[] { Veil, LinesRoom, Buttons, Line })
        {
            Motion.Fade(part, shown || !over ? 1 : 0, duration, TokenValues.Fluid);
        }

        if (over)
        {
            LayVeil();
        }
    }

    /// <summary>The dark from 40 above the lines to the window's bottom.</summary>
    private void LayVeil()
    {
        Lines.Measure(new Size(Math.Max(0, LinesRoom.Width), double.PositiveInfinity));
        var top = Math.Max(0, Canvas.GetTop(LinesRoom) + LinesRoom.Height - Lines.DesiredSize.Height - MiniPlaces.Fade);
        Put(Veil, new WindowRect(0, (float)top, _window.Width, _window.Height - (float)top));
    }

    // ---- moving it, and dragging its edge ----

    private void OnPointerPressed(object sender, PointerRoutedEventArgs e)
    {
        var point = e.GetCurrentPoint(Ground);
        if (e.Handled || (e.Pointer.PointerDeviceType == PointerDeviceType.Mouse && !point.Properties.IsLeftButtonPressed))
        {
            return;
        }

        if (Ground.CapturePointer(e.Pointer))
        {
            _press = (e.Pointer, Displays.Pointer(e, Ground), EdgeAt(point.Position), false);
            e.Handled = _press.Value.Edge is not null;
        }
    }

    private void OnPointerMoved(object sender, PointerRoutedEventArgs e)
    {
        if (_press is not { } press)
        {
            ProtectedCursor = Cursor(EdgeAt(e.GetCurrentPoint(Ground).Position));
            return;
        }

        var now = Displays.Pointer(e, Ground);
        var (x, y) = (now.X - press.From.X, now.Y - press.From.Y);
        if (!press.Began)
        {
            var scale = XamlRoot?.RasterizationScale ?? 1;
            if (press.Edge is null && Math.Sqrt((x * x) + (y * y)) < Slop * scale)
            {
                return;
            }

            _press = press with { Began = true };
            Dragging?.Invoke(true);
        }

        Dragged?.Invoke(press.Edge, x, y);
        e.Handled = true;
    }

    private void OnPointerReleased(object sender, PointerRoutedEventArgs e) => EndPress();

    private void OnPointerCaptureLost(object sender, PointerRoutedEventArgs e) => EndPress();

    private void EndPress()
    {
        if (_press is { } press)
        {
            _press = null;
            Ground.ReleasePointerCapture(press.Pointer);
            if (press.Began)
            {
                Dragging?.Invoke(false);
            }
        }
    }

    private MiniEdge? EdgeAt(Point at) => MiniEdge.At(at.X, at.Y, _window.Width, _window.Height, _window.Corner);

    private static InputCursor? Cursor(MiniEdge? edge) => edge switch
    {
        null => null,
        { Horizontal: 0 } => InputSystemCursor.Create(InputSystemCursorShape.SizeNorthSouth),
        { Vertical: 0 } => InputSystemCursor.Create(InputSystemCursorShape.SizeWestEast),
        { } corner => InputSystemCursor.Create(corner.Horizontal == corner.Vertical ? InputSystemCursorShape.SizeNorthwestSoutheast : InputSystemCursorShape.SizeNortheastSouthwest),
    };

    // ---- what it asks for ----

    private void OnOpenClick(object sender, RoutedEventArgs e) => OpenRequested?.Invoke();

    /// <summary>Over a cover, which moves the window at a press, a double click opens Jellyfesh.</summary>
    private void OnDoubleTapped(object sender, DoubleTappedRoutedEventArgs e)
    {
        if (_window.Layout == MiniPlayerLayout.Cover && e.OriginalSource is not Button)
        {
            OpenRequested?.Invoke();
        }
    }

    private void OnCloseClick(object sender, RoutedEventArgs e) => CloseRequested?.Invoke();

    private void OnContextRequested(UIElement sender, ContextRequestedEventArgs args)
    {
        // A point for the mouse or a finger; the middle for the menu key.
        MenuRequested?.Invoke(args.TryGetPosition(Ground, out var at) ? at : new Point(_window.Width / 2, _window.Height / 2));
        args.Handled = true;
    }
}
