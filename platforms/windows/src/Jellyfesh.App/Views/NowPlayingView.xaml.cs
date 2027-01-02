using System.ComponentModel;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Appearance;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Foundation;

namespace Jellyfesh.App.Views;

public sealed partial class NowPlayingView : UserControl
{
    /// <summary>The look's Lyrics layout: the small cover beside the titles, above the pane.</summary>
    private const double SmallCoverSize = 72;

    private Image _front;
    private Image _back;
    private string? _backdropPath = string.Empty;
    private bool _open;
    private bool _compact;
    private double _width = 1200;
    private bool _widePane;
    private bool _sungShown;
    private Storyboard? _backdropFade;
    private bool _fluidActive;
    private bool _vinyl;

    /// <summary>The look's corners and text size as they show here.</summary>
    private (double Corners, double TextSize) _measures = (1, 1);

    public NowPlayingView()
    {
        Startup.Step("Now Playing");
        Shell = AppHost.App;
        Player = Shell.Player;
        Comments = Shell.Comments;
        Comments.PropertyChanged += (_, e) =>
        {
            // The song's source has no comments: back to the lyrics.
            if (e.PropertyName == nameof(CommentsViewModel.IsAvailable) && !Comments.IsAvailable && CommentsTab?.IsChecked == true)
            {
                LyricsTab.IsChecked = true;
            }
        };
        InitializeComponent();
        _front = BackdropA;
        _back = BackdropB;
        LyricsPanel.Backdrop = Backdrop;
        Player.Progress.PropertyChanged += OnProgressChanged;
        Player.PropertyChanged += OnPlayerChanged;

        // The stage's shadows (the artwork's shadow-3) fall on its backdrop (ThemeShadow receivers).
        Elevation.AddReceiver(Elevation.Stage, MistyBackdrop);
        Elevation.AddReceiver(Elevation.Stage, BackdropA);
        Elevation.AddReceiver(Elevation.Stage, BackdropB);
        Seek.SeekRequested += OnSeekRequested;
        Seek.ScrubMoved += OnScrubMoved;
        Seek.StepsChanged += (_, steps) => Player.Progress.Steps = steps;

        // The look's Artwork layout shows the line being sung under the cover (the lyrics bar's line).
        var bar = Shell.LyricsBar;
        bar.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(LyricsBarPresenter.Line))
            {
                SungLine.Line = bar.Line;
                SungLine.ApplySweep(bar.Sweep);
            }
        };
        bar.SweepChanged += SungLine.ApplySweep;
        SungLine.Line = bar.Line;
        SungLine.Highlight = LyricsLook.BarHighlight(Shell.Look);

        // The look's Now Playing layout and its vinyl record, live (ADR-0020, ADR-0038).
        Shell.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(AppViewModel.Look))
            {
                SungLine.Highlight = LyricsLook.BarHighlight(Shell.Look);
                UpdatePanels();
                ShowFluid();
                ApplyVinyl();
                FollowLook();
            }
            else if (e.PropertyName == nameof(AppViewModel.ReduceMotion))
            {
                ApplyVinyl();
            }
        };
        Shell.Lyrics.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(LyricsPresenter.HasLyrics))
            {
                OfferLyricsLook();
            }
        };
        Player.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(PlayerViewModel.IsRemote))
            {
                OfferLyricsLook();
            }
        };
        Player.SongChanging += OnSongChanging;
        Player.HeartPressed += given => Pop.Play(Heart, given);
        ShowNames();
        ApplyVinyl();
    }

    public AppViewModel Shell { get; }

    public PlayerViewModel Player { get; }

    /// <summary>The Comments pane (sources with comments).</summary>
    public CommentsViewModel Comments { get; }

    /// <summary>Whether the lyrics are on screen (the lyrics presenter draws only then).</summary>
    public bool ShowsLyrics => _open && SidePanel.Visibility == Visibility.Visible && LyricsPanel.Visibility == Visibility.Visible;

    /// <summary>The person asked to go back to the library.</summary>
    public event EventHandler? CloseRequested;

    /// <summary>The visible panels changed (lyrics shown or hidden).</summary>
    public event EventHandler? ViewsChanged;

    /// <summary>The person asked for the compact mini player.</summary>
    public event EventHandler? CompactRequested;

    public void Open(bool animate, NowPlayingPanel panel = NowPlayingPanel.Default)
    {
        _open = true;
        ApplyVinyl();
        Visibility = Visibility.Visible;
        ShowPanel(panel);
        ApplyTheme();
        SyncSeek();
        ScaleArtwork(animate: false);
        Animate(opening: true, animate);
        PlayButton.Focus(FocusState.Programmatic);
        LyricsPanel.Refresh();
    }

    /// <summary>Shows the lyrics, the queue or the info beside the player (the player bar's buttons).</summary>
    public void ShowPanel(NowPlayingPanel panel)
    {
        switch (panel)
        {
            case NowPlayingPanel.Lyrics:
                LyricsTab.IsChecked = true;
                break;
            case NowPlayingPanel.Queue:
                QueueTab.IsChecked = true;
                break;
            case NowPlayingPanel.Info:
                InfoTab.IsChecked = true;
                break;
        }
    }

    /// <summary>The artwork and the song, a view of its own on a phone's width.</summary>
    internal void ShowPlayerForSmokeTest() => PlayerTab.IsChecked = true;

    /// <summary>A picture of the artwork sets off for the player, which the window shows again (<see cref="PlayerCover"/>). False when none flies.</summary>
    public bool SendArtworkBack() => PlayerScroller.Visibility == Visibility.Visible && PlayerCover.Leave(ArtFrame);

    /// <summary>The artwork rests at 88 % while paused and springs back when playing (Movement.Paused); at full size where nothing may move.</summary>
    private void ScaleArtwork(bool animate) =>
        Motion.Scale(ArtFrame, NowPlayingMotion.ArtworkScale(Player.IsPlaying, Shell.ReduceMotion), animate && _open ? Movement.Paused(Motion.Moving) : Pace.AtOnce);

    /// <summary>
    /// Another song: its artwork comes from the side of the queue it is on and the one before leaves the other way, its names
    /// a moment later (ADR-0056). Called before anything of it shows, so the picture that leaves is still the one there.
    /// </summary>
    private void OnSongChanging(bool forward)
    {
        var moving = Motion.Moving;
        if (!_open || moving is Moving.Nothing || PlayerScroller.Visibility != Visibility.Visible)
        {
            return;
        }

        if (!_vinyl && Art.Source is { } before)
        {
            FindName(nameof(GoneFrame));
            GoneArt.Source = before;
            (GoneFrame.Width, GoneFrame.Height) = (ArtBorder.ActualWidth, ArtBorder.ActualHeight);
            GoneFrame.CornerRadius = ArtBorder.CornerRadius;
            GoneFrame.Visibility = Visibility.Visible;
            GoneFrame.Opacity = 1;
            GoneFrame.Translation = default;
            GoneFrame.Scale = ArtFrame.Scale;
            GoneFrame.CenterPoint = new((float)(ArtBorder.ActualWidth / 2), (float)(ArtBorder.ActualHeight / 2), 0);
            Motion.Go(GoneFrame, Movement.SongLeaves(moving, forward), () =>
            {
                GoneFrame.Visibility = Visibility.Collapsed;
                GoneArt.Source = null; // frees the decoded picture
            });
        }

        // The artwork's size says whether music plays: it comes to that one.
        Motion.Come(ArtFrame, Movement.SongComes(moving, forward), size: NowPlayingMotion.ArtworkScale(Player.IsPlaying, Shell.ReduceMotion));
        foreach (var part in new FrameworkElement[] { TitleRow, SungLine })
        {
            Motion.Come(part, Movement.NamesCome(moving, forward));
        }
    }

    private void OnArtSizeChanged(object sender, SizeChangedEventArgs e) =>
        ArtFrame.CenterPoint = new System.Numerics.Vector3((float)e.NewSize.Width / 2, (float)e.NewSize.Height / 2, 0);

    public void Close(bool animate)
    {
        _open = false;
        _lyricsLook?.Hide();
        ApplyVinyl();
        Animate(opening: false, animate);
    }

    /// <summary>
    /// Whether Now Playing can be seen (open, the window shown, not the compact player): the Fluid
    /// backdrop moves only then (ADR-0039).
    /// </summary>
    public bool FluidActive
    {
        get => _fluidActive;
        set
        {
            if (_fluidActive != value)
            {
                _fluidActive = value;
                ShowFluid();
            }
        }
    }

    /// <summary>
    /// The background (Artwork, Blurred Cover or Misty; v0.0.10) for the current theme: the core's
    /// baked picture, scaled up to fill the window and crossfaded like Artwork, never blurred here;
    /// none shows the Misty field behind it, and Fluid (v0.1.1, Pro) its glows over the field.
    /// </summary>
    public void ApplyTheme()
    {
        ApplyFrame();
        ShowFluid();

        var path = Shell.NowPlayingBackdropPath;
        if (path != _backdropPath)
        {
            _backdropPath = path;
            ShowBackdrop(path, animate: _open);
        }
    }

    // ---- backdrop ----

    /// <summary>The Fluid backdrop while the look draws it (Jellyfesh Pro): its glows in the theme's colours, at rest under reduced motion.</summary>
    private void ShowFluid()
    {
        var drawn = NowPlayingBackdrops.Drawn(Shell.Settings, Shell.Look) == NowPlayingBackground.Fluid;
        Fluid.Visibility = drawn ? Visibility.Visible : Visibility.Collapsed;
        if (drawn && Shell.Look.Fluid is { } spec)
        {
            Fluid.Show(spec, Shell.FluidColors, moving: _fluidActive && !Shell.ReduceMotion);
        }
        else if (Fluid.Visibility == Visibility.Collapsed && Shell.Look.Fluid is { } resting)
        {
            Fluid.Show(resting, Shell.FluidColors, moving: false);
        }
    }

    /// <summary>Crossfades to the baked backdrop over dur-4 with the Fluid curve; blur never animates (MAT-10).</summary>
    private void ShowBackdrop(string? path, bool animate)
    {
        // A fade still running (a quick skip) ends where it is; its completion must not clear the new image.
        _backdropFade?.Stop();
        (_front, _back) = (_back, _front);
        _front.Source = path is null ? null : new BitmapImage(new Uri(FileUris.From(path)!));
        var storyboard = new Storyboard();
        var length = animate ? TimeSpan.FromMilliseconds(Movement.Colours(Motion.Moving).Ms) : TimeSpan.Zero;
        storyboard.Children.Add(Fade(_front, path is null ? 0 : 1, length, TokenValues.Fluid));
        storyboard.Children.Add(Fade(_back, 0, length, TokenValues.Fluid));
        var old = _back;
        storyboard.Completed += (_, _) =>
        {
            if (ReferenceEquals(old, _back))
            {
                old.Source = null; // free the decoded image that faded out
            }
        };
        _backdropFade = storyboard;
        storyboard.Begin();
    }

    private static DoubleAnimationUsingKeyFrames Fade(DependencyObject target, double to, TimeSpan duration, CubicBezierCurve curve)
    {
        var animation = new DoubleAnimationUsingKeyFrames();
        animation.KeyFrames.Add(Motion.Key(to, duration, curve));
        Storyboard.SetTarget(animation, target);
        Storyboard.SetTargetProperty(animation, "Opacity");
        return animation;
    }

    /// <summary>
    /// Opens out of the player and goes back into it (ADR-0056). With Lively the backdrop fades in, the artwork flies, and the
    /// names, the controls, the pane and what is at the top rise after one another; with Calm all of it rises and sinks. The
    /// stage takes clicks from its first frame, and what is under it from the moment it closes.
    /// </summary>
    private void Animate(bool opening, bool animate)
    {
        var moving = animate ? Motion.Moving : Moving.Nothing;
        Surface.IsHitTestVisible = opening;
        if (opening)
        {
            Visibility = Visibility.Visible;
            Motion.Come(Surface, Movement.NowPlayingComes(moving));
            var flies = PlayerScroller.Visibility == Visibility.Visible && PlayerCover.Arrive(ArtFrame);
            if (!flies)
            {
                PlayerCover.Forget();
            }

            var parts = new FrameworkElement[] { ArtFrame, TitleRow, Dock, SidePanel, TopBar };
            for (var i = flies ? 1 : 0; i < parts.Length; i++)
            {
                Motion.Come(
                    parts[i], Movement.StageComes(moving, Math.Min(i, 3)), size: i == 0 ? NowPlayingMotion.ArtworkScale(Player.IsPlaying, Shell.ReduceMotion) : 1);
            }
        }
        else
        {
            Motion.Go(Surface, Movement.NowPlayingLeaves(moving), () => Visibility = Visibility.Collapsed);
        }

        ViewsChanged?.Invoke(this, EventArgs.Empty);
    }

    // ---- seek bar ----

    private void OnProgressChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(Jellyfesh.Drawing.ProgressPresenter.Fraction) or nameof(Jellyfesh.Drawing.ProgressPresenter.DurationText))
        {
            SyncSeek();
        }
    }

    /// <summary>The seek bar shows the presenter's position, except while the person drags it.</summary>
    private void SyncSeek()
    {
        if (Seek.IsDragging)
        {
            return;
        }

        var progress = Player.Progress;
        Seek.Maximum = progress.DurationUs / 1_000_000.0;
        Seek.Value = Math.Min(Seek.Maximum, progress.PositionUs / 1_000_000.0);
    }

    private void OnScrubMoved(object? sender, double seconds)
    {
        Player.Progress.IsScrubbing = true;
        Player.Progress.Show((long)(seconds * 1_000_000));
    }

    private void OnSeekRequested(object? sender, double seconds)
    {
        Player.Progress.IsScrubbing = false;
        Player.SeekToUs((long)(seconds * 1_000_000));
    }

    // ---- volume and output ----

    private void OnVolumeChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        // The binding's own updates match the view model; only the person's moves are sent.
        if (Math.Abs(e.NewValue - Player.Volume) >= 0.5)
        {
            Player.SetVolumeFromUser(e.NewValue);
        }
    }

    /// <summary>The output devices, or Devices in a remote session (it asks the service for its devices).</summary>
    private void OnDeviceClick(object sender, RoutedEventArgs e) => PlayerMenus.ShowDevices(DeviceButton, Player, Shell.Services);

    /// <summary>The quality menu, as from the player bar's badge.</summary>
    private void OnQualityClick(object sender, RoutedEventArgs e) => PlayerMenus.ShowQuality(QualityBadge, Player, Shell.Services);

    /// <summary>More: Open in {Service}, Stop Controlling.</summary>
    private void OnMoreClick(object sender, RoutedEventArgs e) => PlayerMenus.ShowMore(MoreButton, Player, Shell.Services);

    // ---- panels ----

    private void OnViewChecked(object sender, RoutedEventArgs e) => UpdatePanels();

    private void OnSizeChanged(object sender, SizeChangedEventArgs e)
    {
        var width = e.NewSize.Width;
        _width = width;
        _compact = width < NowPlayingStage.CompactWidth;
        var medium = width < NowPlayingStage.MediumWidth;
        Body.Padding = _compact ? new Thickness(24, 12, 24, 12) : medium ? new Thickness(32, 20, 32, 20) : new Thickness(64, 24, 48, 24);
        Body.ColumnSpacing = _compact ? 0 : medium ? 32 : 56;
        ArrangeDock(_compact, medium);
        // Narrow, the four views take a row of their own: beside the way back and the round buttons they would not fit.
        Grid.SetRow(SegmentTrack, _compact ? 1 : 0);
        Grid.SetColumn(SegmentTrack, _compact ? 0 : 1);
        Grid.SetColumnSpan(SegmentTrack, _compact ? 3 : 1);
        TopBar.RowSpacing = _compact ? 10 : 0;
        PlayerTab.Visibility = _compact ? Visibility.Visible : Visibility.Collapsed;
        if (!_compact && PlayerTab.IsChecked == true)
        {
            LyricsTab.IsChecked = true;
        }

        UpdatePanels();
    }

    /// <summary>
    /// The dock in one row (wide), or the scrubber above the transport, the device button and More
    /// without the volume (narrow windows, where one row would not fit).
    /// </summary>
    private void ArrangeDock(bool narrow, bool medium)
    {
        Grid.SetColumn(ScrubRow, narrow ? 0 : 1);
        Grid.SetColumnSpan(ScrubRow, narrow ? 5 : 1);
        Grid.SetRow(Transport, narrow ? 1 : 0);
        Grid.SetColumnSpan(Transport, narrow ? 3 : 1);
        Transport.HorizontalAlignment = narrow ? HorizontalAlignment.Center : HorizontalAlignment.Left;
        Grid.SetRow(DeviceButton, narrow ? 1 : 0);
        Grid.SetRow(MoreButton, narrow ? 1 : 0);
        VolumeGroup.Visibility = narrow ? Visibility.Collapsed : Visibility.Visible;
        VolumeSlider.Width = medium ? 100 : 140;
        DockGrid.ColumnSpacing = narrow ? NowPlayingStage.DockSpacing : medium ? 14 : 20;
        Transport.Spacing = narrow ? NowPlayingStage.TransportGap(_width) : 8;
        // Narrow: a card with Jellyfesh Web's, Android's and Linux's 32 px corners (off the radius
        // scale, as there); wide: the capsule.
        Dock.CornerRadius = new CornerRadius(narrow ? 32 * Shell.Look.Corners : TokenValues.Number("Radius.Full"));
        Dock.Margin = narrow ? new Thickness(NowPlayingStage.DockMargin, 0, NowPlayingStage.DockMargin, 12) : medium ? new Thickness(32, 0, 32, 20) : new Thickness(64, 0, 64, 24);
        Dock.Padding = narrow ? new Thickness(NowPlayingStage.DockPadding, 8, NowPlayingStage.DockPadding, 8) : new Thickness(20, 8, 24, 8);
    }

    /// <summary>
    /// Wide: the player and one side panel, arranged by the look's Now Playing layout (ADR-0020):
    /// side by side (Stage), a large cover with the sung line instead of the Lyrics pane (Artwork),
    /// or the pane across the window under a small cover (Lyrics). Compact: one of the four at a time.
    /// </summary>
    private void UpdatePanels()
    {
        if (LyricsPanel is null || PlayerScroller is null)
        {
            return; // during InitializeComponent
        }

        var arrangement = _compact ? NowPlayingArrangement.Stage : LookRules.Arrangement(Shell.Look.NowPlaying, LyricsTab.IsChecked == true);
        var cover = arrangement == NowPlayingArrangement.Cover;
        var widePane = arrangement == NowPlayingArrangement.WidePane;
        var showPlayer = !_compact || PlayerTab.IsChecked == true;
        var showSide = (!_compact || PlayerTab.IsChecked != true) && !cover;
        PlayerScroller.Visibility = showPlayer ? Visibility.Visible : Visibility.Collapsed;
        SidePanel.Visibility = showSide ? Visibility.Visible : Visibility.Collapsed;
        // Narrow, and with the large cover, one thing shows at a time, in the first column across the window.
        PlayerColumn.Width = _compact || cover ? new GridLength(1, GridUnitType.Star) : GridLength.Auto;
        SideColumn.Width = _compact || cover ? new GridLength(0) : new GridLength(1, GridUnitType.Star);
        Grid.SetColumn(SidePanel, _compact || widePane ? 0 : 1);
        ArrangePlayer(cover, widePane);

        var lyricsWereShown = LyricsPanel.Visibility == Visibility.Visible && SidePanel.Visibility == Visibility.Visible;
        ShowPane();
        if (CommentsTab.IsChecked == true)
        {
            Comments.Open();
        }
        OfferLyricsLook();
        ViewsChanged?.Invoke(this, EventArgs.Empty);
        if (ShowsLyrics && !lyricsWereShown)
        {
            LyricsPanel.Refresh();
        }
    }

    /// <summary>The pane its segment has chosen, from the side the segment is on.</summary>
    private void ShowPane()
    {
        var panes = new (RadioButton Tab, FrameworkElement Pane)[] { (LyricsTab, LyricsPanel), (QueueTab, QueuePanel), (InfoTab, InfoPanel), (CommentsTab, CommentsPanel) };
        var shown = Array.FindIndex(panes, p => p.Pane.Visibility == Visibility.Visible);
        var chosen = Array.FindIndex(panes, p => p.Tab.IsChecked == true);
        if (_open && SidePanel.Visibility == Visibility.Visible && shown >= 0 && chosen >= 0 && shown != chosen)
        {
            Motion.Swap(panes[shown].Pane, Movement.SectionLeaves(Motion.Moving, chosen > shown), panes[chosen].Pane, Movement.SectionComes(Motion.Moving, chosen > shown));
        }

        for (var i = 0; i < panes.Length; i++)
        {
            panes[i].Pane.Visibility = i == chosen ? Visibility.Visible : Visibility.Collapsed;
        }
    }

    /// <summary>The player for the arrangement: beside the pane, a large cover alone with the sung line, or a row above the pane.</summary>
    private void ArrangePlayer(bool cover, bool widePane)
    {
        Grid.SetRowSpan(PlayerScroller, widePane ? 1 : 2);
        Grid.SetColumnSpan(PlayerScroller, widePane ? 2 : 1);
        Grid.SetRow(SidePanel, widePane ? 1 : 0);
        Grid.SetRowSpan(SidePanel, widePane ? 1 : 2);
        Grid.SetColumnSpan(SidePanel, widePane ? 2 : 1);
        Body.RowSpacing = widePane ? 16 : 0;

        // The artwork is 380 epx on wide windows (Luminous), smaller as the window narrows or gets
        // lower (NowPlayingStage); the Artwork layout's cover is larger, the Lyrics layout's a small
        // one beside the titles.
        PlayerPanel.Orientation = widePane ? Orientation.Horizontal : Orientation.Vertical;
        TitleRow.VerticalAlignment = widePane ? VerticalAlignment.Center : VerticalAlignment.Stretch;
        if (widePane != _widePane)
        {
            _widePane = widePane;
            ApplyFrame();
        }

        SungLine.Visibility = cover ? Visibility.Visible : Visibility.Collapsed;
        if (cover != _sungShown)
        {
            _sungShown = cover;
            Shell.LyricsBar.Show(cover);
        }

        SizeArtwork();
    }

    private void OnBodySizeChanged(object sender, SizeChangedEventArgs e) => SizeArtwork();

    /// <summary>The artwork and its column for the room there is (the Lyrics layout's row takes what it needs).</summary>
    private void SizeArtwork()
    {
        if (_widePane)
        {
            PlayerPanel.Width = double.NaN;
            ArtFrame.Width = ArtFrame.Height = SmallCoverSize;
            return;
        }

        var room = Body.ActualHeight - Body.Padding.Top - Body.Padding.Bottom;
        var text = Shell.Look.TextSize;
        var larger = NowPlayingStage.Larger(size => TextScale.Shown(size * text), TokenValues.Number("Type.NowPlayingTitle"), TokenValues.Number("Type.NowPlayingArtist"));
        var stage = NowPlayingStage.For(_width, room > 0 ? room : double.PositiveInfinity, _sungShown, larger);
        PlayerPanel.Width = stage.Column;
        ArtFrame.Width = ArtFrame.Height = stage.Artwork;
        Artwork.SetSide(Art, _sungShown ? NowPlayingStage.Cover : NowPlayingStage.Hero); // the largest of the layout, so a window that grows decodes none again
        ArtPlace.HorizontalAlignment = _compact || _sungShown ? HorizontalAlignment.Center : HorizontalAlignment.Left;
    }

    /// <summary>
    /// Misty: the artwork as hero media on a Clear frame. Artwork: the artwork alone, on shadow-3
    /// (Luminous). The Lyrics layout's small cover has no frame and a smaller radius.
    /// </summary>
    private void ApplyFrame()
    {
        // The record (ADR-0038 §4) is round, on the artwork's shadow, without Misty's frame.
        var misty = NowPlayingBackdrops.Of(Shell.Settings) == NowPlayingBackground.Misty && !_widePane && !_vinyl;
        ArtFrame.Padding = new Thickness(misty ? 12 : 0);
        ArtFrame.BorderThickness = new Thickness(misty ? 1 : 0);
        ArtFrame.Background = misty ? (Brush)Application.Current.Resources["JfGlassClear"] : null;
        ArtBorder.CornerRadius = _vinyl ? (CornerRadius)Application.Current.Resources["JfFullRadius"]
            : new CornerRadius(TokenValues.Number(_widePane ? "Artwork.RadiusGrid" : "Artwork.RadiusHero") * Shell.Look.Corners);
        ArtBorder.Background = _vinyl ? new SolidColorBrush(VinylRecord.DiscColor) : (Brush)Application.Current.Resources["JfFill"];
        Elevation.Cast(ArtBorder, misty ? 0 : Elevation.Shadow3, Elevation.Stage);
    }

    /// <summary>The look's corners and text size where they are set in code: the dock, the artwork and its room, and the names under the title.</summary>
    private void FollowLook()
    {
        var measures = (Shell.Look.Corners, Shell.Look.TextSize);
        if (measures != _measures && _width > 0)
        {
            _measures = measures;
            ArrangeDock(_compact, _width < NowPlayingStage.MediumWidth);
            ApplyFrame();
            ShowNames();
            SizeArtwork();
        }
    }

    /// <summary>
    /// The vinyl record (ADR-0038 §4) in the artwork's place while the look says so (Pro and the
    /// Vinyl setting). Its label turns while music plays and Now Playing is open, unless motion is
    /// reduced; otherwise it holds where it is.
    /// </summary>
    private void ApplyVinyl()
    {
        if (Record is null)
        {
            return; // during InitializeComponent
        }

        var vinyl = LookRules.Vinyl(Shell.Look);
        if (vinyl != _vinyl)
        {
            _vinyl = vinyl;
            Record.Visibility = vinyl ? Visibility.Visible : Visibility.Collapsed;
            Art.Visibility = ArtPlaceholder.Visibility = vinyl ? Visibility.Collapsed : Visibility.Visible;
            if (!vinyl)
            {
                Record.Reset();
            }

            ApplyFrame();
        }

        Record.ArtworkUri = vinyl ? Player.ArtworkUri : null; // not decoded for nobody to see
        Record.SetTurning(VinylMotion.Turns(vinyl, Player.IsPlaying, _open, Shell.ReduceMotion));
    }

    /// <summary>
    /// The title bar's height: Now Playing's backdrop fills the window under the title bar, as on
    /// macOS, and its stage (the way back, the panes, the dock) starts below it.
    /// </summary>
    public double TopInset
    {
        get => Stage.Margin.Top;
        set => Stage.Margin = new Thickness(0, Math.Max(0, value), 0, 0);
    }

    /// <summary>Vinyl: with Pro it switches the setting, without Pro it opens the Pro sheet (and stays as the look is).</summary>
    private void OnVinylClick(object sender, RoutedEventArgs e)
    {
        var on = LookRules.Vinyl(Shell.Look);
        var expected = Shell.Pro.IsActive ? !on : on;
        Shell.ToggleVinylCommand.Execute(null);
        VinylToggle.IsChecked = expected;
    }

    /// <summary>
    /// The artists and the album under the title (ADR-0038 §3): each name with a page a link (a Tab
    /// stop, underlined while pointed at) that closes Now Playing and opens that page, as the player
    /// bar's names do; the others plain text.
    /// </summary>
    private void ShowNames()
    {
        Names.Children.Clear();
        foreach (var part in Player.ArtistParts)
        {
            Names.Children.Add(NamePiece(part, "Menu_GoToArtist"));
        }

        if (Player.AlbumPart is { } album)
        {
            Names.Children.Add(PlainName(Bind.NameSeparator));
            Names.Children.Add(NamePiece(album, "Menu_GoToAlbum"));
        }
    }

    private UIElement NamePiece(NowPlayingName part, string hint)
    {
        if (part.Page is not { } page)
        {
            return PlainName(part.Text);
        }

        var link = new NameLink
        {
            Text = part.Text,
            FontSize = TokenValues.Number("Type.NowPlayingArtist") * Shell.Look.TextSize,
            FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
            IsTabStop = true,
            UseSystemFocusVisuals = true,
            OpensOnTouch = true,
        };
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetHelpText(link, Shell.Services.L.Get(hint));
        link.Click += async (_, _) =>
        {
            try
            {
                SongPlaces.Open(await NowPlayingNames.PageToOpenAsync(Shell.Services, page));
            }
            catch (Exception ex)
            {
                // async void: an exception would end the app.
                AppLog.Write("Opening a name failed", ex);
            }
        };
        return link;
    }

    private static TextBlock PlainName(string text) => new() { Text = text, Style = (Style)Application.Current.Resources["JfNowPlayingArtistText"] };

    private void OnPlayerChanged(object? sender, PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(PlayerViewModel.IsPlaying):
                ScaleArtwork(animate: true);
                ApplyVinyl();
                break;
            case nameof(PlayerViewModel.ArtworkUri):
                ApplyVinyl();
                break;
            case nameof(PlayerViewModel.ArtistParts) or nameof(PlayerViewModel.AlbumPart):
                ShowNames();
                break;
        }
    }

    private void OnBackClick(object sender, RoutedEventArgs e) => CloseRequested?.Invoke(this, EventArgs.Empty);

    private void OnCompactClick(object sender, RoutedEventArgs e) => CompactRequested?.Invoke(this, EventArgs.Empty);

    /// <summary>Get Info for what plays: the core's details, with what the player knows meanwhile.</summary>
    private void OnGetInfoClick(object sender, RoutedEventArgs e)
    {
        var services = AppHost.Services;
        if (services.Hub.State.NowPlaying is not { } np || ItemRef.Of(np.Track) is not { } item)
        {
            return;
        }

        var source = np.Track is TrackRef.Source s ? ItemLinks.ServiceName(services.Hub.State.Sources, s.Track.Plugin) : null;
        var known = new KnownDetails(np.Title, np.Artist, np.Album, null, np.DurationMs, np.Path, source);
        _ = InfoDialog.ShowAsync(AppHost.Platform, new DetailsViewModel(services, item, InfoKind.Song, known), services.L);
    }

    /// <summary>More comments at the end of the list.</summary>
    private void OnCommentsScrolled(object? sender, ScrollViewerViewChangedEventArgs e)
    {
        if (CommentsPanel.VerticalOffset >= CommentsPanel.ScrollableHeight - 200)
        {
            Comments.LoadMoreCommand.Execute(null);
        }
    }
}
