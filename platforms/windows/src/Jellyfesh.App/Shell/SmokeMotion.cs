using System.Runtime.InteropServices;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Views;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at what moves (ADR-0056; docs/ui.md, "Movement"): a strip of twelve moments through each of the main
/// movements, in Lively and in Calm, in one picture each (SmokeFilm). It also goes through the places faster than they come,
/// and looks whether the last one is there.
/// </summary>
internal sealed class SmokeMotion(MainWindow window, SmokeScreenshots shots)
{
    /// <summary>How long a movement in slow motion is looked at.</summary>
    private const int SlowMs = 2600;

    public async Task RunAsync()
    {
        if (!SmokeDesktop.IsThere || !AppHost.App.Player.HasTrack)
        {
            AppLog.Write("smoke test: no desktop, or nothing plays: nothing that moves is filmed");
            return;
        }

        SmokeDesktop.Animate();
        await SmokeTest.UntilAsync(() => !AppHost.App.SystemStandsStill, "Windows' animations are on");
        await PlayAlbumsAsync();
        foreach (var (level, name) in new[] { (Animations.Lively, "lively"), (Animations.Calm, "calm") })
        {
            AppHost.Services.Send(new CoreCommand.SetSettings(AppHost.App.Settings with { Animations = level }));
            await SmokeTest.UntilAsync(() => Motion.Moving == (level == Animations.Lively ? Moving.Lively : Moving.Calm), $"Animations is {name}");
            await SmokeTest.StepAsync($"what moves, {name}", () => LevelAsync(name));
        }

        AppHost.Services.Send(new CoreCommand.SetSettings(AppHost.App.Settings with { Animations = Animations.Lively }));
        AppHost.Services.Send(new CoreCommand.SetRepeat(RepeatMode.Off));
    }

    /// <summary>A song of every album, over and over: covers of their own follow one another, and no song is the last.</summary>
    private static async Task PlayAlbumsAsync()
    {
        var core = AppHost.Services.Core;
        TrackRef[] songs = [.. core.Albums(0, 8).SelectMany(album => core.AlbumTracks(album.Id).Take(1)).Select(song => new TrackRef.Library(song.Id))];
        AppHost.Services.Send(new CoreCommand.PlayTracks(songs, 1));
        AppHost.Services.Send(new CoreCommand.SetRepeat(RepeatMode.All));
        await SmokeTest.UntilAsync(() => AppHost.App.Player is { CanGoNext: true, Repeat: RepeatMode.All }, "a song of every album plays, over and over");
        await Task.Delay(1000); // its cover, and the colours from it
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

        await RowsAsync(level);

        // A sheet and a menu, there and away.
        await Task.Delay(300);
        Task<bool>? asked = null;
        var dialog = new ContentDialog { Title = "Jellyfesh", Content = new TextBlock { Text = "1 2 3" }, CloseButtonText = AppHost.L.Get("Action_Cancel") };
        await FilmAsync($"motion-sheet-{level}", () => asked = AskAsync(dialog), MiddlePart());
        await FilmAsync($"motion-sheet-away-{level}", dialog.Hide, MiddlePart());
        if (asked is not null)
        {
            await asked;
        }

        await SlowedAsync(() => TraceSheetAsync(level));
        if (Visuals.All<Button>(window.BarForSmokeTest).LastOrDefault(b => b.IsLoaded && b.ActualWidth > 0) is { } more)
        {
            await SmokeDesktop.PointAtAsync(window, more);
            await FilmAsync($"motion-menu-{level}", () => _ = SmokeDesktop.ClickAsync(), BarPart(), after: 200);
            await FilmAsync($"motion-menu-away-{level}", () => _ = SmokeDesktop.KeyAsync(Windows.System.VirtualKey.Escape), BarPart());
            await SlowedAsync(() => TraceMenuAsync(level));
        }

        SmokeDesktop.Park();
        await Task.Delay(300);
        await FilmAsync($"motion-heart-{level}", () => AppHost.App.Player.ToggleFavoriteCommand.Execute(null), HeartPart());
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

    /// <summary>A heart taken away in Favourites: its row goes, and those under it come up.</summary>
    private async Task RowsAsync(string level)
    {
        var core = AppHost.Services.Core;
        TrackRef[] songs = [.. core.Tracks(new TrackQuery(0, 6, TrackSort.Title)).Select(song => new TrackRef.Library(song.Id))];
        var loved = core.FavoritesAmong(songs);
        Heart(songs, true);
        await RestAsync(() => window.ShowSection("favorites"));
        var list = (ListViewBase)window.ShownPage!.FindName("FavoriteList");
        await SmokeTest.UntilAsync(() => list.Items.Count >= songs.Length && list.Items.Take(songs.Length).All(row => row is TrackItem { IsLoaded: true }), "the songs with a heart are listed");
        await Task.Delay(500);
        var moved = RowGlide.MovedForSmokeTest;
        var gone = ((TrackItem)list.Items[1]).Ref!;
        await FilmAsync($"motion-rows-{level}", () => Heart([gone], false));
        await SmokeTest.UntilAsync(() => RowGlide.MovedForSmokeTest > moved, "the rows under a heart that was taken come up");
        Heart([.. songs.Where((_, i) => !loved[i])], false);
        if (!songs.Contains(gone) || loved[Array.IndexOf(songs, gone)])
        {
            Heart([gone], true); // it had one before
        }

        static void Heart(IEnumerable<TrackRef> songs, bool on)
        {
            foreach (var song in songs)
            {
                AppHost.Services.Send(new CoreCommand.SetFavorite(song, on));
            }
        }
    }

    /// <summary>In slow motion: this computer draws a frame in some 50 ms while a sheet or a menu comes, which is a third of its way.</summary>
    private static async Task SlowedAsync(Func<Task> look)
    {
        Motion.Slowed = 6;
        try
        {
            await look();
        }
        finally
        {
            Motion.Slowed = 1;
        }
    }

    /// <summary>A sheet again, in numbers: it and what dims the window under it come and go little by little.</summary>
    private async Task TraceSheetAsync(string level)
    {
        var (at, size) = (window.AppWindow.Position, window.AppWindow.Size);
        var (x, y) = (at.X + (size.Width / 2), at.Y + (size.Height / 2));
        (string, PixelRect)[] parts = [("the sheet", new(x + 60, y - 6, 6, 6)), ("the window under it", new(x - 222, y + 104, 6, 6))];
        var dialog = new ContentDialog { Title = "Jellyfesh", Content = new TextBlock { Text = "1 2 3" }, CloseButtonText = AppHost.L.Get("Action_Cancel") };
        Task<bool>? asked = null;
        await SmokeFilm.TraceAsync(window, $"motion-sheet-{level} comes", () => asked = AskAsync(dialog), parts, SlowMs);
        await SmokeFilm.TraceAsync(window, $"motion-sheet-{level} goes", dialog.Hide, parts, SlowMs);
        if (asked is not null)
        {
            await asked;
        }
    }

    /// <summary>The menu that the pointer is on the button of, in numbers.</summary>
    private async Task TraceMenuAsync(string level)
    {
        await SmokeDesktop.ClickAsync();
        await SmokeTest.UntilAsync(() => Menu() is { ActualHeight: > 0 }, "the menu opens");
        await Task.Delay(400);
        var place = SmokeDesktop.PlaceOf(window.Handle, Menu()!);
        (string, PixelRect)[] parts = [("the menu", new(place.X + place.Width - 14, place.Y + (place.Height / 2), 5, 5))]; // beside its words
        await SmokeFilm.TraceAsync(window, $"motion-menu-{level} goes", () => _ = SmokeDesktop.KeyAsync(Windows.System.VirtualKey.Escape), parts, SlowMs);
        await SmokeFilm.TraceAsync(window, $"motion-menu-{level} comes", () => _ = SmokeDesktop.ClickAsync(), parts, SlowMs);
        await SmokeDesktop.KeyAsync(Windows.System.VirtualKey.Escape);
        await Task.Delay(300);

        FrameworkElement? Menu() => VisualTreeHelper.GetOpenPopupsForXamlRoot(window.ContentRoot.XamlRoot).Select(popup => popup.Child as FrameworkElement).FirstOrDefault(child => child is MenuFlyoutPresenter or FlyoutPresenter);
    }

    /// <summary>The player bar's start: the cover, the names and the heart.</summary>
    private PixelRect HeartPart()
    {
        var at = SmokeDesktop.PlaceOf(window.Handle, window.BarForSmokeTest);
        return new PixelRect(at.X, at.Y, Math.Min(400, at.Width / 2), at.Height);
    }

    /// <summary>The middle of the window, where a dialog's sheet stands.</summary>
    private PixelRect MiddlePart()
    {
        var (at, size) = (window.AppWindow.Position, window.AppWindow.Size);
        return new PixelRect(at.X + (size.Width / 2) - 230, at.Y + (size.Height / 2) - 130, 460, 260);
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

    private Task FilmAsync(string name, Action act, PixelRect? part = null, int after = 0) => SmokeFilm.TakeAsync(window, shots, name, act, part, after: after);
}
