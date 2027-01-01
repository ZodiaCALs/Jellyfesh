using System.Diagnostics;
using System.Runtime.InteropServices;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Views;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at what moves (ADR-0056; docs/ui.md, "Movement"), of which a picture at rest shows nothing: a strip of
/// twelve moments through each of the main movements, in Lively and in Calm, in one picture each. The screen is read on
/// a thread of its own while the window goes on, as neither may wait for the other, and the log has the times the moments
/// are from. It also goes through the places faster than they come, and looks whether the last one is there.
/// </summary>
internal sealed class SmokeMotion(MainWindow window, SmokeScreenshots shots)
{
    /// <summary>The moments of a strip, and how far apart they are meant to be.</summary>
    private const int Moments = 12;
    private const int Apart = 30;

    public async Task RunAsync()
    {
        if (!SmokeDesktop.IsThere || !AppHost.App.Player.HasTrack)
        {
            AppLog.Write("smoke test: no desktop, or nothing plays: nothing that moves is filmed");
            return;
        }

        SmokeDesktop.Animate();
        await SmokeTest.UntilAsync(() => !AppHost.App.SystemStandsStill, "Windows' animations are on");
        foreach (var (level, name) in new[] { (Animations.Lively, "lively"), (Animations.Calm, "calm") })
        {
            AppHost.Services.Send(new CoreCommand.SetSettings(AppHost.App.Settings with { Animations = level }));
            await SmokeTest.UntilAsync(() => Motion.Moving == (level == Animations.Lively ? Moving.Lively : Moving.Calm), $"Animations is {name}");
            await SmokeTest.StepAsync($"what moves, {name}", () => LevelAsync(name));
        }

        AppHost.Services.Send(new CoreCommand.SetSettings(AppHost.App.Settings with { Animations = Animations.Lively }));
    }

    private async Task LevelAsync(string level)
    {
        await RestAsync(() => window.ShowSection("home"));
        await FilmAsync($"motion-place-down-{level}", () => window.ShowSection("songs"));
        await FilmAsync($"motion-place-up-{level}", () => window.ShowSection("albums"));

        // A cover into its page and back: a click on the card, as a person's, and Back.
        if (Visuals.All<GridView>(window.ShownPage!).FirstOrDefault()?.ContainerFromIndex(1) is GridViewItem card)
        {
            await SmokeDesktop.PointAtAsync(window, card, 0.5, 0.3);
            await FilmAsync($"motion-cover-open-{level}", () => _ = SmokeDesktop.ClickAsync());
            SmokeDesktop.Park();
            await Task.Delay(400);
            await FilmAsync($"motion-cover-back-{level}", window.BackForSmokeTest);
        }

        await RestAsync(() => window.ShowSection("settings"));
        if (window.ShownPage is SettingsPage settings)
        {
            await FilmAsync($"motion-section-{level}", () => settings.ShowSection(SettingsSection.Library));
            await FilmAsync($"motion-section-back-{level}", () => settings.ShowSection(SettingsSection.Appearance));
        }

        await RestAsync(() => window.ShowSection("home"));
        await FilmAsync($"motion-player-open-{level}", () => window.OpenNowPlaying(NowPlayingPanel.Lyrics));
        await Task.Delay(300);
        await FilmAsync($"motion-pane-{level}", () => window.OpenNowPlaying(NowPlayingPanel.Queue));
        await Task.Delay(200);
        window.OpenNowPlaying(NowPlayingPanel.Lyrics);
        await Task.Delay(500);
        var playing = AppHost.App.Player.TrackKey;
        await FilmAsync($"motion-next-{level}", () => AppHost.App.Player.NextCommand.Execute(null));
        await SmokeTest.UntilAsync(() => AppHost.App.Player.TrackKey != playing, "the next song plays");
        await Task.Delay(400);
        await FilmAsync($"motion-previous-{level}", () => AppHost.App.Player.PreviousCommand.Execute(null));
        await Task.Delay(400);
        await FilmAsync($"motion-player-close-{level}", window.CloseNowPlaying);

        // A sheet and a menu, there and away.
        await Task.Delay(300);
        Task<bool>? asked = null;
        var dialog = new ContentDialog { Title = "Jellyfesh", Content = new TextBlock { Text = "1 2 3" }, CloseButtonText = AppHost.L.Get("Action_Cancel") };
        await FilmAsync($"motion-sheet-{level}", () => asked = AskAsync(dialog));
        await FilmAsync($"motion-sheet-away-{level}", dialog.Hide);
        if (asked is not null)
        {
            await asked;
        }

        if (Visuals.All<Button>(window.BarForSmokeTest).LastOrDefault(b => b.IsLoaded && b.ActualWidth > 0) is { } more)
        {
            await SmokeDesktop.PointAtAsync(window, more);
            await FilmAsync($"motion-menu-{level}", () => _ = SmokeDesktop.ClickAsync(), BarPart());
            await FilmAsync($"motion-menu-away-{level}", () => _ = SmokeDesktop.KeyAsync(Windows.System.VirtualKey.Escape), BarPart());
        }

        SmokeDesktop.Park();
        await Task.Delay(300);
        await FilmAsync($"motion-heart-{level}", () => AppHost.App.Player.ToggleFavoriteCommand.Execute(null), BarPart());
        AppHost.App.Player.ToggleFavoriteCommand.Execute(null);

        await RestAsync(() => window.ShowSection("albums"));
        if (Visuals.All<GridView>(window.ShownPage!).FirstOrDefault()?.ContainerFromIndex(1) is GridViewItem cover)
        {
            var at = SmokeDesktop.PlaceOf(window.Handle, cover);
            await FilmAsync($"motion-pointed-{level}", () => _ = SmokeDesktop.PointAtAsync(window, cover, 0.5, 0.4), new PixelRect(at.X - 24, at.Y - 24, at.Width + 48, at.Height + 48));
            SmokeDesktop.Park();
        }

        // Faster than they come: the last one is there, and whole.
        foreach (var place in new[] { "home", "songs", "albums", "home", "artists", "albums", "songs" })
        {
            window.ShowSection(place);
            await Task.Delay(45);
        }

        await Task.Delay(600);
        await shots.CaptureAsync(window, $"motion-after-haste-{level}", settle: 100);
    }

    /// <summary>The player bar's end, with room over it for a menu.</summary>
    private PixelRect BarPart()
    {
        var at = SmokeDesktop.PlaceOf(window.Handle, window.BarForSmokeTest);
        return new PixelRect(at.X + (at.Width / 2), at.Y - 220, at.Width / 2, at.Height + 220);
    }

    private static async Task<bool> AskAsync(ContentDialog dialog) => await AppHost.Platform.ShowAsync(dialog) == ContentDialogResult.Primary;

    /// <summary>A view at rest, from which the next movement starts.</summary>
    private static async Task RestAsync(Action show)
    {
        show();
        SmokeDesktop.Park();
        await Task.Delay(900);
    }

    private async Task FilmAsync(string name, Action act, PixelRect? part = null)
    {
        SmokeDesktop.Raise(window.Handle);
        await SmokeTest.FramesAsync(2);
        var (at, size) = (window.AppWindow.Position, window.AppWindow.Size);
        var all = part ?? new PixelRect(at.X, at.Y, size.Width, size.Height);
        var divide = part is null ? 3 : 1;
        var times = new List<long>();
        var pictures = new List<(byte[] Pixels, int Width, int Height)>();
        var clock = Stopwatch.StartNew();
        var filming = Task.Run(() =>
        {
            for (var i = 0; i < Moments; i++)
            {
                var wait = (i * Apart) - clock.ElapsedMilliseconds;
                if (wait > 0)
                {
                    Thread.Sleep((int)wait);
                }

                times.Add(clock.ElapsedMilliseconds);
                if (SmokeDesktop.Picture(all) is { } picture)
                {
                    pictures.Add(SmokeWindow.Smaller(picture, divide));
                }

                if (i == 0)
                {
                    window.DispatcherQueue.TryEnqueue(() => act()); // after the moment before it
                }
            }
        });
        await filming;
        if (pictures.Count > 0)
        {
            var (pixels, width, height) = SmokeWindow.Sheet(pictures, columns: 4, times: 1);
            await shots.SaveAsync(name, pixels, width, height);
        }

        AppLog.Write($"smoke test: {name}: moments at {string.Join(", ", times)} ms");
        await Task.Delay(250);
    }
}
