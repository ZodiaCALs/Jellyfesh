using System.ComponentModel;
using System.Numerics;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Composition;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Views;

public sealed partial class LyricsView : UserControl
{
    /// <summary>A hand scroll pauses following the active line for this long (lyrics model).</summary>
    private static readonly TimeSpan FollowPause = TimeSpan.FromSeconds(4);

    private readonly AppViewModel _app;
    private readonly DispatcherQueueTimer _resume;
    private DateTime _pausedUntil;

    /// <summary>The lyrics have come to their line once: from then on they scroll there; until then they jump.</summary>
    private bool _settled;
    private double _lineSize = 30;
    private double _widthSize = 30;
    private double _textSize = 1;
    private LyricsLook _look;
    private EdgeFade? _edges;

    public LyricsView()
    {
        _app = AppHost.App;
        Presenter = _app.Lyrics;
        Player = _app.Player;
        AiLyrics = _app.AiLyrics;
        _look = LyricsLook.From(_app.Look);
        InitializeComponent();
        Presenter.PropertyChanged += OnPresenterChanged;
        Presenter.LinesReplaced += OnLinesReplaced;
        Presenter.SweepChanged += OnSweepChanged;
        _app.PropertyChanged += OnAppChanged;
        _app.ThemeChanged += OnThemeChanged;
        _resume = DispatcherQueue.GetForCurrentThread().CreateTimer();
        _resume.IsRepeating = false;
        _resume.Tick += (_, _) =>
        {
            _resume.Stop();
            Follow(animate: true);
        };
        Scroller.AddHandler(PointerWheelChangedEvent, new PointerEventHandler((_, _) => PauseFollow()), handledEventsToo: true);
        Scroller.AddHandler(KeyDownEvent, new KeyEventHandler(OnScrollerKey), handledEventsToo: true);
        LayoutUpdated += (_, _) => FadeEdges();
        Scroller.IsTabStop = !Presenter.IsSynced;
    }

    public LyricsPresenter Presenter { get; }

    /// <summary>The player, for the remote session's message.</summary>
    public PlayerViewModel Player { get; }

    /// <summary>AI Lyrics: Create Synced Lyrics, the job, what is needed, who made these lyrics.</summary>
    public AiLyricsViewModel AiLyrics { get; }

    /// <summary>What the lyrics stand on: they fade into it at their top and bottom.</summary>
    public UIElement Backdrop
    {
        set => _edges = EdgeFade.TryCreate(Edges, value);
    }

    /// <summary>The lyrics came into view: jump to the line being sung once layout has run.</summary>
    public void Refresh()
    {
        _pausedUntil = default;
        _settled = false;
        DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () => Follow(animate: false));
    }

    private void OnPresenterChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(LyricsPresenter.ScrollIndex))
        {
            Follow(animate: true);
        }
    }

    /// <summary>
    /// Another song's lyrics: from their start, or with a jump to the line being sung. Lyrics without
    /// times have no line to focus, so the pane itself takes the keys that scroll.
    /// </summary>
    private void OnLinesReplaced()
    {
        _pausedUntil = default;
        _settled = false;
        Scroller.IsTabStop = !Presenter.IsSynced;
        Scroller.ScrollTo(0, 0, new ScrollingScrollOptions(ScrollingAnimationMode.Disabled));
    }

    private void OnAppChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(AppViewModel.WordStyle))
        {
            ForEachLine(view => view.ApplyInk(TimeSpan.Zero));
        }
        else if (e.PropertyName == nameof(AppViewModel.Settings))
        {
            ApplyLyricsSettings();
        }
        else if (e.PropertyName == nameof(AppViewModel.Look))
        {
            // The look's font, weight and highlight and its text size, live (ADR-0020, ADR-0059).
            _look = LyricsLook.From(_app.Look);
            ForEachLine(view => view.SetLook(_look));
            if (_app.Look.TextSize != _textSize)
            {
                ApplyLyricsSettings();
            }
        }
    }

    /// <summary>The theme's inks cross over in dur-4 by themselves; how strong each is to the others may differ once they have.</summary>
    private async void OnThemeChanged()
    {
        try
        {
            await Task.Delay(TokenValues.Duration(4) + TimeSpan.FromMilliseconds(50));
            ForEachLine(view => view.ApplyInk(TimeSpan.Zero));
        }
        catch (Exception e)
        {
            // async void: an exception would end the app.
            AppLog.Write("the lyrics could not take the theme's inks", e);
        }
    }

    /// <summary>Brings the active line to 38 % of the viewport, unless the person scrolled away a moment ago; the lines glide there when the app moves.</summary>
    private void Follow(bool animate)
    {
        var index = Presenter.ScrollIndex;
        if (index < 0 || index >= Presenter.Lines.Count || !Presenter.IsActive || !Lines.IsLoaded || XamlRoot is null)
        {
            return; // not on screen: Refresh catches up when it is
        }

        var wait = _pausedUntil - DateTime.UtcNow;
        if (wait > TimeSpan.Zero)
        {
            _resume.Interval = wait;
            _resume.Start();
            return;
        }

        try
        {
            if (Lines.GetOrCreateElement(index) is FrameworkElement element)
            {
                element.UpdateLayout();
                element.StartBringIntoView(new BringIntoViewOptions
                {
                    VerticalAlignmentRatio = TokenValues.Number("Lyrics.AnchorPosition"),
                    AnimationDesired = animate && _settled && Glides,
                });
                _settled = true;
            }
        }
        catch (Exception e) when (e is System.Runtime.InteropServices.COMException or ArgumentException or InvalidOperationException)
        {
            // The repeater was between layouts; the next line change scrolls again.
        }
    }

    private void PauseFollow() => _pausedUntil = DateTime.UtcNow + FollowPause;

    private void OnScrollStateChanged(ScrollView sender, object args)
    {
        if (sender.State == ScrollingInteractionState.Interaction)
        {
            PauseFollow();
        }
    }

    private void OnScrollerKey(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key is VirtualKey.PageUp or VirtualKey.PageDown or VirtualKey.Home or VirtualKey.End)
        {
            PauseFollow();
        }
    }

    // ---- the keyboard, from line to line ----

    /// <summary>Tab comes to the line being sung rather than to the first line of the song.</summary>
    private void OnLineGettingFocus(UIElement sender, GettingFocusEventArgs args)
    {
        var fromLine = args.OldFocusedElement is LyricLineView old && Lines.GetElementIndex(old) >= 0;
        if (args.InputDevice == FocusInputDeviceKind.Keyboard && !fromLine
            && Presenter.ScrollIndex >= 0 && Lines.TryGetElement(Presenter.ScrollIndex) is LyricLineView { IsTabStop: true } current
            && !ReferenceEquals(args.NewFocusedElement, current))
        {
            args.TrySetNewFocusedElement(current);
        }
    }

    private void OnLineGotFocus(object sender, RoutedEventArgs e)
    {
        if (e.OriginalSource is LyricLineView { FocusState: FocusState.Keyboard })
        {
            PauseFollow();
        }
    }

    /// <summary>A line the keyboard goes to comes to where the line being sung is, clear of the pane's edges.</summary>
    private void OnLineBringIntoViewRequested(UIElement sender, BringIntoViewRequestedEventArgs args)
    {
        if (double.IsNaN(args.VerticalAlignmentRatio) && args.TargetElement is { } line)
        {
            // The focus asks only for the nearest place that shows it, which may be where the lines fade.
            args.Handled = true;
            line.StartBringIntoView(new BringIntoViewOptions
            {
                VerticalAlignmentRatio = TokenValues.Number("Lyrics.AnchorPosition"),
                AnimationDesired = Glides,
            });
        }
    }

    // ---- scrolling ----

    /// <summary>The lines glide to their next place; where less or nothing is to move they are there at once.</summary>
    private static bool Glides => !Movement.LinesGlide(Motion.Moving).Pace.IsAtOnce;

    /// <summary>The lines glide as Drawing/Movement says, on its spring or its curve, and not as the system scrolls.</summary>
    private void OnScrollAnimationStarting(ScrollView sender, ScrollingScrollAnimationStartingEventArgs args)
    {
        if (args.Animation is not Vector3KeyFrameAnimation animation)
        {
            return;
        }

        var (pace, stagger) = Movement.LinesGlide(Motion.Moving);
        var (from, to) = (new Vector3((float)args.StartPosition.X, (float)args.StartPosition.Y, 0), new Vector3((float)args.EndPosition.X, (float)args.EndPosition.Y, 0));
        if (pace.Spring is { } spring)
        {
            foreach (var (time, at, _, easing) in Motion.Along(spring))
            {
                animation.InsertKeyFrame(time, from + ((to - from) * at), easing);
            }
        }
        else
        {
            animation.InsertKeyFrame(1f, to, Motion.Easing(Motion.Curve(pace.Curve)));
        }

        animation.Duration = TimeSpan.FromMilliseconds(Math.Max(1, pace.Ends));
        Cascade(to.Y - from.Y, pace, stagger);
    }

    /// <summary>
    /// The lines below the new current one follow the scroll one after another, each starting lyrics.stagger
    /// (40 ms) after the one above (Lively, ADR-0059 §3). Each gets a compositor animation of its Translation; nothing
    /// runs per frame here.
    /// </summary>
    private void Cascade(double distance, Pace pace, TimeSpan stagger)
    {
        var active = Presenter.ActiveIndex;
        if (distance <= 0 || active < 0 || stagger <= TimeSpan.Zero)
        {
            return;
        }

        var last = Math.Min(Presenter.Lines.Count - 1, active + NowPlayingMotion.MaxStaggeredLines + 4);
        for (var i = active + 1; i <= last; i++)
        {
            if (Lines.TryGetElement(i) is UIElement element)
            {
                var delay = NowPlayingMotion.CascadeDelay(i, active, stagger);
                Motion.Lag(element, NowPlayingMotion.CascadeLag(distance, delay, pace), TimeSpan.FromMilliseconds(pace.Ends) + delay);
            }
        }
    }

    // ---- the lines ----

    private void OnScrollerSizeChanged(object sender, SizeChangedEventArgs e)
    {
        // Room above and below so the first and last lines can reach the anchor.
        var anchor = TokenValues.Number("Lyrics.AnchorPosition");
        Lines.Margin = new Thickness(0, e.NewSize.Height * anchor, 0, e.NewSize.Height * (1 - anchor));

        // The line size follows the pane's width (Luminous: lyrics.line, 40, from a 640 epx pane, down
        // to the fluid minimum, 28), times the Lyrics Size (0.6 to 2).
        _widthSize = NowPlayingMotion.LyricLineSize(ActualWidth, TokenValues.Number("Lyrics.LineMin"), TokenValues.Number("Lyrics.LineMax"));
        ApplyLyricsSettings();
    }

    /// <summary>The Lyrics size and alignment settings and Gradual Change, applied live; the line being sung goes back to its place at once.</summary>
    private void ApplyLyricsSettings()
    {
        var size = Math.Round(_widthSize * _app.Settings.LyricsScale * _app.Look.TextSize);
        var align = _app.Settings.LyricsAlign;
        _lineSize = size;
        _textSize = _app.Look.TextSize;
        var gradual = _app.Settings.LyricsGradual;
        ForEachLine(view =>
        {
            view.SetLayout(size, align);
            view.Gradual = gradual;
        });
        FadeEdges();
        DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () => Follow(animate: false)); // once the lines have their new heights
    }

    /// <summary>The lines fade out over the pane's top and bottom, over twice as much of it with Gradual Change (ADR-0051).</summary>
    private void FadeEdges() => _edges?.Update(LyricsLook.Fade(_app.Settings.LyricsGradual));

    private void OnElementPrepared(ItemsRepeater sender, ItemsRepeaterElementPreparedEventArgs args)
    {
        if (args.Element is not LyricLineView view)
        {
            return;
        }

        view.Gradual = _app.Settings.LyricsGradual;
        view.SetLayout(_lineSize, _app.Settings.LyricsAlign);
        view.SetLook(_look);
        view.PlayRequested += OnPlayRequested;
        view.ApplySweep(args.Index == Presenter.ActiveIndex ? Presenter.Sweep : null, Presenter.Moment);
    }

    private void OnElementClearing(ItemsRepeater sender, ItemsRepeaterElementClearingEventArgs args)
    {
        if (args.Element is LyricLineView view)
        {
            view.PlayRequested -= OnPlayRequested;
            view.ApplySweep(null, default);
        }
    }

    private void OnSweepChanged(SweepState? sweep)
    {
        var index = sweep?.Line ?? Presenter.ActiveIndex;
        if (index >= 0 && Lines.TryGetElement(index) is LyricLineView view)
        {
            view.ApplySweep(sweep, Presenter.Moment);
        }
    }

    /// <summary>
    /// A line was chosen: the song plays from it, also when it was paused, and the lyrics come back to the
    /// music after a scroll. They follow when the line changes; the line they are at already is followed here.
    /// </summary>
    private void OnPlayRequested(object? sender, uint startMs)
    {
        _pausedUntil = default;
        _resume.Stop();
        Player.PlayFromUs(startMs * 1_000L);
        if (sender is LyricLineView { Line.Index: var index } && index == Presenter.ScrollIndex)
        {
            Follow(animate: true);
        }
    }

    private void ForEachLine(Action<LyricLineView> action)
    {
        for (var i = 0; i < Presenter.Lines.Count; i++)
        {
            if (Lines.TryGetElement(i) is LyricLineView view)
            {
                action(view);
            }
        }
    }
}
