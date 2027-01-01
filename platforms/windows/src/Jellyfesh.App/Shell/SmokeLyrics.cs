using System.Globalization;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Views;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at the lyrics (docs/ui.md, "Lyrics that stay still"), in the sample song that
/// has everything lyrics can have (tools/screenshots/sample-music.mjs, "The Long Way Round"): a picture
/// of each state, and what no picture shows. No line's height or letters may move when it becomes the
/// one that is sung; a click, a drag, the wheel and the keyboard do what they should.
/// </summary>
internal sealed class SmokeLyrics(MainWindow window, SmokeScreenshots shots)
{
    private const string Album = "Word for Word";

    /// <summary>How each line was laid out the first time it was seen: its height, and where its letters stand.</summary>
    private readonly Dictionary<int, (double Height, string Letters)> _layouts = [];

    private static Drawing.LyricsPresenter Presenter => AppHost.App.Lyrics;

    private static double PositionMs => AppHost.Services.Ticker.PositionUsNow() / 1000.0;

    /// <summary>Plays the song, then shows and checks its lyrics in Now Playing, in both appearances, and in the bars.</summary>
    public async Task RunAsync(SmokeShapes shapes)
    {
        Startup.EnterStage("smoke test: the lyrics");
        if (!await PlayAsync())
        {
            AppLog.Write("smoke test: the sample song with lyrics is not there, so the lyrics are not pictured");
            return;
        }

        // CI's machine has animations off, as Reduce Motion: words are lit one by one only without it.
        AppHost.App.SetSystemPreferences(isDark: false, standsStill: false);
        SmokeShapes.Collect();
        window.OpenNowPlaying(NowPlayingPanel.Lyrics);
        await Task.Delay(1500);
        AppHost.Services.Send(new CoreCommand.Pause());
        await SmokeTest.UntilAsync(() => !AppHost.App.Player.IsPlaying, "the song pauses");
        await shapes.CheckAsync(window, "the lyrics");
        if (shots.ForWords)
        {
            // With Windows' larger text: a line in two rows, one with what stands under it, and the narrowest window.
            await AtAsync(5250, "wrapped");
            await AtAsync(33_300, "joined");
            await new SmokeWords(window).MenuAsync(shots);
            await SmallAsync();
            window.CloseNowPlaying();
            return;
        }

        // In the middle of a word in a line's first row, then in its second; between two lines; the dots;
        // right-to-left text; words that join, with their romanization; a long pause.
        await AtAsync(3300, "word");
        await AtAsync(5250, "wrapped");
        await AtAsync(10_800, "pause");
        await AtAsync(18_000, "dots");
        await AtAsync(27_600, "right-to-left");
        await AtAsync(33_300, "joined");
        await AtAsync(45_000, "long-pause");
        await PointAndPressAsync();

        await shots.SetAppearanceAsync(AppearancePreference.Dark);
        await AtAsync(33_300, "dark");
        await shots.SetAppearanceAsync(AppearancePreference.Light);

        // A low window, and the smallest: the artwork gives way to the title, which may take two lines.
        window.ResizeForSmokeTest(968, 655);
        await shots.CaptureAsync(window, "lyrics-low", settle: 1200);
        await SmallAsync();

        // Gradual Change off (ADR-0051): a sharp edge, and lines that fade out over half as much of the pane.
        await GradualAsync(false);
        await AtAsync(5250, "gradual-off");
        await GradualAsync(true);

        // Windows' animations off: a word lights when it begins, without a fill.
        AppHost.App.SetSystemPreferences(isDark: false, standsStill: true);
        await AtAsync(5250, "still");
        AppHost.App.SetSystemPreferences(isDark: false, standsStill: false);
        window.CloseNowPlaying();
        await Task.Delay(600);
        await BarsAsync();
        AppLog.Write($"smoke test: {_layouts.Count} lyric lines kept their layout while they were sung");
    }

    /// <summary>The player in the smallest window, whose title may take two lines and whose dock has all its buttons.</summary>
    private async Task SmallAsync()
    {
        window.ResizeForSmokeTest(ShellLayout.LeastWidth, ShellLayout.LeastHeight);
        await SmokeTest.FramesAsync(3);
        ((NowPlayingView)window.NowPlayingElement).ShowPlayerForSmokeTest();
        await shots.CaptureAsync(window, "now-playing-smallest", settle: 1200);
        window.ResizeForSmokeTest(1280, 860);
        window.OpenNowPlaying(NowPlayingPanel.Lyrics);
        await Task.Delay(600);
    }

    private static async Task GradualAsync(bool on)
    {
        AppHost.Services.Send(new CoreCommand.SetSettings(AppHost.App.Settings with { LyricsGradual = on }));
        await SmokeTest.UntilAsync(() => AppHost.App.Settings.LyricsGradual == on, "Gradual Change changes");
    }

    private static async Task<bool> PlayAsync()
    {
        var album = AppHost.Services.Core.Albums(0, 50).FirstOrDefault(a => a.Title == Album);
        if (album is null)
        {
            return false;
        }

        AppHost.Services.Send(new CoreCommand.PlayCollection(new Collection.Album(album.Id), 0, false));
        for (var i = 0; i < 150 && !(Presenter.IsSynced && Presenter.HasWordTiming); i++)
        {
            await Task.Delay(100);
        }

        return Presenter.IsSynced;
    }

    /// <summary>The paused song at <paramref name="ms"/>: every line laid out as before, and a picture when it has a name for one.</summary>
    private async Task AtAsync(int ms, string? name = null)
    {
        AppHost.App.Player.SeekToUs(ms * 1000L);
        await SmokeTest.UntilAsync(() => Math.Abs(PositionMs - ms) < 40, $"the song goes to {ms} ms");
        await Task.Delay(900); // the scroll and the change of colours end
        CheckLayouts($"at {ms} ms");
        if (name is not null)
        {
            await shots.CaptureAsync(window, "lyrics-" + name, settle: 0);
        }
    }

    /// <summary>No line may be laid out in another way than the first time it was seen, whatever is sung.</summary>
    private void CheckLayouts(string where)
    {
        foreach (var line in Views())
        {
            if (line.Line is not { } shown || line.LayoutForSmokeTest() is not { } letters)
            {
                continue;
            }

            if (!_layouts.TryGetValue(shown.Index, out var first))
            {
                _layouts[shown.Index] = (line.ActualHeight, letters);
            }
            else if (Math.Abs(first.Height - line.ActualHeight) > 0.01 || first.Letters != letters)
            {
                throw new InvalidOperationException(string.Create(CultureInfo.InvariantCulture,
                    $"the lyric line \"{shown.Text}\" moved while it was sung ({where}): {first.Height:0.##} epx high before, {line.ActualHeight:0.##} now"));
            }
        }
    }

    /// <summary>The mouse and the keyboard on the lines, as a person uses them.</summary>
    private async Task PointAndPressAsync()
    {
        if (!SmokeDesktop.IsThere)
        {
            AppLog.Write("smoke test: no desktop to point and click on, so the lyrics are not clicked");
            return;
        }

        // Pointed at, a line brightens over its fill.
        await AtAsync(13_000);
        var pointed = Row(1) ?? throw new InvalidOperationException("the lyrics do not show their second line");
        await SmokeDesktop.PointAtAsync(window, pointed);
        await Task.Delay(400);
        await shots.CaptureAsync(window, "lyrics-hover", settle: 0);

        // A press that moves plays nothing.
        await SmokeDesktop.DragAsync(40);
        await Task.Delay(500);
        Require(!AppHost.App.Player.IsPlaying && Math.Abs(PositionMs - 13_000) < 60, "a drag on a lyric line played from it");

        // Scrolled away, a click plays from the line and the lyrics come back to the music.
        await SmokeDesktop.PointAtAsync(window, pointed);
        await SmokeDesktop.WheelAsync(-6);
        await Task.Delay(700);
        var clicked = Views().Where(v => v.Line!.Index > 4 && IsClear(v)).MinBy(v => v.Line!.Index)
            ?? throw new InvalidOperationException("the wheel did not scroll the lyrics");
        var index = clicked.Line!.Index;
        var start = clicked.Line.StartMs!.Value;
        await SmokeDesktop.PointAtAsync(window, clicked, across: 0.9);
        await SmokeDesktop.ClickAsync();
        await SmokeTest.UntilAsync(() => AppHost.App.Player.IsPlaying && Presenter.ScrollIndex == index, $"a click on line {index} plays from it");
        Require(PositionMs >= start && PositionMs < start + 3000, "a click on a lyric line played from somewhere else");
        await Task.Delay(700);
        Require(Row(index) is { } current && IsAtAnchor(current), "after a click the lyrics did not come back to the line that is sung");
        SmokeDesktop.Park();
        await shots.CaptureAsync(window, "lyrics-playing", settle: 0);
        AppHost.Services.Send(new CoreCommand.Pause());
        await SmokeTest.UntilAsync(() => !AppHost.App.Player.IsPlaying, "the song pauses");

        // The keyboard: to the line that is sung, one down, and Enter plays from it.
        await AtAsync(13_000);
        Require(Row(2)?.Focus(FocusState.Keyboard) == true, "a lyric line takes no keyboard focus");
        await Task.Delay(300);
        await SmokeDesktop.KeyAsync(VirtualKey.Down);
        await Task.Delay(600);
        await shots.CaptureAsync(window, "lyrics-focus", settle: 0);
        await SmokeDesktop.KeyAsync(VirtualKey.Enter);
        await SmokeTest.UntilAsync(() => AppHost.App.Player.IsPlaying && Presenter.ScrollIndex == 3, "Enter on a lyric line plays from it");
        AppHost.Services.Send(new CoreCommand.Pause());
        await SmokeTest.UntilAsync(() => !AppHost.App.Player.IsPlaying, "the song pauses");
    }

    /// <summary>The same line in the player bar, and Desktop Lyrics' window: moved, sized, locked and closed with the mouse.</summary>
    private async Task BarsAsync()
    {
        window.ShowSection("albums");
        await AtAsync(5250, "bar");
        AppHost.Services.Send(new CoreCommand.SetSettings(AppHost.App.Settings with { DesktopLyrics = true }));
        await SmokeTest.UntilAsync(() => window.DesktopLyrics is not null, "Desktop Lyrics opens");
        await Task.Delay(1200);
        if (window.DesktopLyrics is { } desktop)
        {
            SmokeDesktop.Park();
            await shots.CaptureAsync(WinRT.Interop.WindowNative.GetWindowHandle(desktop), (FrameworkElement)desktop.Content, "lyrics-desktop", settle: 0);
            if (SmokeDesktop.IsThere)
            {
                await SmokeTest.StepAsync("Desktop Lyrics, with the mouse", () => UseDesktopLyricsAsync(desktop));
                SmokeDesktop.Park();
            }
        }

        AppHost.Services.Send(new CoreCommand.SetSettings(AppHost.App.Settings with { DesktopLyrics = false }));
        await SmokeTest.UntilAsync(() => window.DesktopLyrics is null, "Desktop Lyrics closes");
    }

    private async Task UseDesktopLyricsAsync(DesktopLyricsWindow desktop)
    {
        var handle = WinRT.Interop.WindowNative.GetWindowHandle(desktop);
        var glass = (FrameworkElement)desktop.Content;
        await SmokeDesktop.PointAtAsync(handle, glass, 0.6, 0.12);
        await shots.CaptureAsync(handle, glass, "lyrics-desktop-pointed", settle: 200);
        var before = desktop.AppWindow.Position;
        await SmokeDesktop.DragAsync(-40);
        await SmokeTest.UntilAsync(() => desktop.AppWindow.Position is { } now && now.X == before.X && Math.Abs(before.Y - now.Y - 40) <= 1, "a drag on its glass moves Desktop Lyrics");

        // Sized by its edges: a side, and a corner on its arc, whose other sides stay.
        var (place, size) = (desktop.AppWindow.Position, desktop.AppWindow.Size);
        await SmokeDesktop.PointAtAsync(handle, glass, 1 - (3 / glass.ActualWidth), 0.5);
        await SmokeDesktop.DragAsync(-60, 0);
        await SmokeTest.UntilAsync(() => desktop.AppWindow.Position == place && Math.Abs(desktop.AppWindow.Size.Width - size.Width + 60) <= 1 && desktop.AppWindow.Size.Height == size.Height, "a drag of its right edge sizes Desktop Lyrics");
        await SmokeDesktop.PointAtAsync(handle, glass, 9 / glass.ActualWidth, 9 / glass.ActualHeight);
        await SmokeDesktop.DragAsync(-60, -20);
        await SmokeTest.UntilAsync(() => Math.Abs(desktop.AppWindow.Position.X - place.X + 60) <= 1 && Math.Abs(desktop.AppWindow.Position.Y - place.Y + 20) <= 1, "a drag of its upper corner sizes Desktop Lyrics");
        await SmokeDesktop.PointAtAsync(handle, glass, 0.6, 0.12);

        // As dark as the app, on a Windows that is light.
        await shots.SetAppearanceAsync(AppearancePreference.Dark);
        await shots.CaptureAsync(handle, glass, "lyrics-desktop-dark", settle: 300);
        await shots.SetAppearanceAsync(AppearancePreference.Light);

        // Locked it shows as before, its corners clear, and the pointer goes through it.
        await Task.Delay(300);
        var corner = Corner(desktop);
        desktop.Lock(true);
        await shots.CaptureAsync(handle, glass, "lyrics-desktop-locked", settle: 300);
        Require(corner.SequenceEqual(Corner(desktop)), "locked, Desktop Lyrics' corners are no longer clear");
        Require(!SmokeDesktop.IsOver(handle), $"Desktop Lyrics is locked and takes the pointer: {SmokeDesktop.UnderPointer()}");
        desktop.Lock(false);
        await Task.Delay(100);
        Require(SmokeDesktop.IsOver(handle), $"Desktop Lyrics is unlocked and does not take the pointer: {SmokeDesktop.UnderPointer()}");

        await SmokeDesktop.PointAtAsync(handle, desktop.CloseForSmokeTest);
        await SmokeDesktop.ClickAsync();
        await SmokeTest.UntilAsync(() => window.DesktopLyrics is null && !AppHost.App.Settings.DesktopLyrics, "its Close button turns Desktop Lyrics off");
    }

    /// <summary>What the screen shows in the window's first corner, outside its glass.</summary>
    private static byte[] Corner(DesktopLyricsWindow desktop) =>
        SmokeDesktop.Picture(new Drawing.PixelRect(desktop.AppWindow.Position.X, desktop.AppWindow.Position.Y, 4, 4))?.Pixels ?? [];

    private LyricLineView? Row(int index) => Views().FirstOrDefault(v => v.Line?.Index == index);

    /// <summary>The lines that are made, in Now Playing.</summary>
    private List<LyricLineView> Views() =>
        Visuals.All<LyricLineView>(window.NowPlayingElement).Where(l => l is { Line: not null, ActualHeight: > 0 }).ToList();

    /// <summary>A line's middle, as a share of the pane's height.</summary>
    private static double Place(FrameworkElement line)
    {
        DependencyObject? pane = line;
        while (pane is not null and not ScrollView)
        {
            pane = VisualTreeHelper.GetParent(pane);
        }

        return pane is ScrollView view
            ? line.TransformToVisual(view).TransformPoint(new Windows.Foundation.Point(0, line.ActualHeight / 2)).Y / view.ActualHeight
            : double.NaN;
    }

    private static bool IsClear(FrameworkElement line) => Place(line) is > 0.2 and < 0.85;

    private static bool IsAtAnchor(FrameworkElement line) => Place(line) is > 0.25 and < 0.5;

    private static void Require(bool holds, string otherwise)
    {
        if (!holds)
        {
            throw new InvalidOperationException(otherwise);
        }
    }
}
