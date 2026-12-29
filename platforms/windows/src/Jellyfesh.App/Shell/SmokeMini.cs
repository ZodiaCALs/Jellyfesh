using Jellyfesh.App.Platform;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at the mini player (ADR-0049): its window in each layout and shape, pointed at,
/// dark, with its menu; and what a person does with it, by a mouse: Play is clicked, it is moved, its edge is
/// dragged for a size of its own, dropped at the screen's edge it slides away and comes back at its tab, and
/// a click on its cover opens Jellyfesh.
/// </summary>
internal sealed class SmokeMini(MainWindow window, SmokeScreenshots? shots, SmokeShapes shapes)
{
    public async Task RunAsync()
    {
        Startup.EnterStage("smoke test: opening the mini player");
        SmokeShapes.Collect();
        window.EnterCompact(evenWithoutTrack: true);
        var mini = window.MiniPlayerShown ?? throw new InvalidOperationException("the mini player did not open");
        await SmokeTest.FramesAsync(3);
        shapes.Check(mini.View, "the mini player");
        if (shots is { ForWords: true })
        {
            // Windows' larger text in the lines' rooms.
            await PictureAsync(mini, "mini-card", m => m);
            await PictureAsync(mini, "mini-bar", m => m with { Layout = MiniPlayerLayout.Bar });
            await PictureAsync(mini, "mini-cover", m => m with { Layout = MiniPlayerLayout.Cover });
        }
        else if (shots is not null)
        {
            await PicturesAsync(mini);
            if (SmokeDesktop.IsThere)
            {
                await UseAsync(mini);
            }
        }

        Startup.EnterStage("smoke test: closing the mini player");
        window.ExitCompact();
        await SmokeTest.UntilAsync(() => window.MiniPlayerShown is null && window.IsShownForSmokeTest, "the app's window comes back");
        await SmokeTest.FramesAsync(3);
    }

    private async Task PicturesAsync(MiniPlayerWindow mini)
    {
        await PictureAsync(mini, "mini-card", m => m);
        await PictureAsync(mini, "mini-card-capsule", m => m with { Shape = MiniPlayerShape.Capsule });
        await PictureAsync(mini, "mini-card-large-square", m => m with { Shape = MiniPlayerShape.Square, Size = MiniPlayerSize.Large });
        await PictureAsync(mini, "mini-card-small", m => m with { Size = MiniPlayerSize.Small });
        await PictureAsync(mini, "mini-bar", m => m with { Layout = MiniPlayerLayout.Bar });
        await PictureAsync(mini, "mini-bar-capsule", m => m with { Layout = MiniPlayerLayout.Bar, Shape = MiniPlayerShape.Capsule, Size = MiniPlayerSize.Large });
        await PictureAsync(mini, "mini-cover", m => m with { Layout = MiniPlayerLayout.Cover });
        await PictureAsync(mini, "mini-circle", m => m with { Layout = MiniPlayerLayout.Cover, Shape = MiniPlayerShape.Capsule });
        await shots!.SetAppearanceAsync(AppearancePreference.Dark);
        await PictureAsync(mini, "mini-card-dark", m => m);
        await shots.SetAppearanceAsync(AppearancePreference.Light);
    }

    /// <summary>The window with these settings: a picture of it at rest, and one with the pointer on it.</summary>
    private async Task PictureAsync(MiniPlayerWindow mini, string name, Func<MiniPlayerSettings, MiniPlayerSettings> change)
    {
        await SetAsync(change(MiniPlayerSettings.Default));
        await SmokeTest.FramesAsync(3);
        shapes.Check(mini.View, name);
        SmokeDesktop.Park();
        await Task.Delay(400);
        await shots!.CaptureAsync(mini.Handle, mini.View, name, settle: 200);
        if (SmokeDesktop.IsThere)
        {
            await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.5, 0.35);
            await SmokeTest.UntilAsync(() => mini.View.ShowsControlsForSmokeTest, $"the mini player ({name}) shows its controls to the pointer; {SmokeDesktop.UnderPointer()}");
            await shots.CaptureAsync(mini.Handle, mini.View, name + "-pointed", settle: 300);
            SmokeDesktop.Park();
            await SmokeTest.UntilAsync(() => !mini.View.ShowsControlsForSmokeTest, $"the mini player ({name}) hides them when the pointer has gone");
        }
    }

    private async Task UseAsync(MiniPlayerWindow mini)
    {
        // The middle of Play belongs to this window, and a click there plays; another pauses again.
        await SetAsync(MiniPlayerSettings.Default);
        await SmokeDesktop.PointAtAsync(mini.Handle, mini.View.PartForSmokeTest("PlayButton"));
        Require(SmokeDesktop.IsOver(mini.Handle), $"the mini player's Play is not under the pointer: {SmokeDesktop.UnderPointer()}");
        var player = AppHost.App.Player;
        var played = player.IsPlaying;
        foreach (var plays in new[] { !played, played })
        {
            await SmokeDesktop.ClickAsync();
            await SmokeTest.UntilAsync(() => player.IsPlaying == plays, $"a click on the mini player's Play {(plays ? "plays" : "pauses")}");
        }

        // Moved by what is no button.
        var before = mini.AppWindow.Position;
        await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.75, 0.85);
        await SmokeDesktop.DragAsync(60);
        await SmokeTest.UntilAsync(() => mini.AppWindow.Position is { } now && now.X == before.X && Math.Abs(now.Y - before.Y - 60) <= 1, "a drag moves the mini player");

        // Its lower edge dragged: a size of its own, kept as Custom.
        await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.5, 0.985);
        await SmokeDesktop.DragAsync(40);
        await SmokeTest.UntilAsync(() => AppHost.App.MiniPlayer is { Size: MiniPlayerSize.Custom, Height: >= 161 and <= 163 }, "a drag of its edge gives it a size of its own");
        await shots!.CaptureAsync(mini.Handle, mini.View, "mini-card-custom", settle: 300);

        // Its menu, at a click of the other button.
        await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.4, 0.5);
        await SmokeDesktop.ClickAsync(right: true);
        await SmokeTest.UntilAsync(() => mini.LastMenu is { IsOpen: true }, "a click of the other button opens the mini player's menu");
        await shots.CaptureScreenAsync("mini-menu", settle: 400);
        mini.LastMenu!.Hide();
        await SetAsync(MiniPlayerSettings.Default);
        SmokeDesktop.Park();

        // Dropped at the right edge of the screen, it slides away; its tab brings it back.
        mini.HidesForSmokeTest = true;
        var area = Displays.Of(mini.AppWindow.Id).Work;
        var place = mini.AppWindow.Position;
        await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.75, 0.85);
        await SmokeDesktop.DragAsync(area.Width - place.X - mini.AppWindow.Size.Width, 0);
        SmokeDesktop.Park();
        await SmokeTest.UntilAsync(() => mini.IsHidden && mini.Tab is not null, "at the screen's edge the mini player hides");
        await Task.Delay(400);
        await shots.CaptureScreenAsync("mini-tab", settle: 0);
        await SmokeDesktop.PointAtAsync(mini.Tab!.Handle, (FrameworkElement)mini.Tab.Content);
        await SmokeTest.UntilAsync(() => !mini.IsHidden, "its tab brings the mini player back");
        await Task.Delay(400);
        await shots.CaptureScreenAsync("mini-back", settle: 0);
        SmokeDesktop.Park();
        mini.HidesForSmokeTest = false;

        // A click on the cover: the app's window again.
        await SmokeDesktop.PointAtAsync(mini.Handle, mini.View.PartForSmokeTest("CoverButton"));
        await SmokeDesktop.ClickAsync();
        await SmokeTest.UntilAsync(() => window.MiniPlayerShown is null, "a click on the mini player's cover opens Jellyfesh");
    }

    private static void Require(bool holds, string otherwise)
    {
        if (!holds)
        {
            throw new InvalidOperationException(otherwise);
        }
    }

    private static async Task SetAsync(MiniPlayerSettings settings)
    {
        AppHost.Services.Send(new CoreCommand.SetSettings(AppHost.App.Settings with { MiniPlayer = settings }));
        await SmokeTest.UntilAsync(() => AppHost.App.MiniPlayer == settings, "the mini player's settings change");
        await Task.Delay(150);
    }
}
