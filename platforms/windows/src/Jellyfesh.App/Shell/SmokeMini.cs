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
        if (shots is not null)
        {
            // Over and over: when the last song is over, the mini player closes, and the sample album is shorter than this.
            await shots.PlayAsync();
            AppHost.Services.Send(new CoreCommand.SetRepeat(RepeatMode.All));
        }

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
        AppHost.Services.Send(new CoreCommand.SetRepeat(RepeatMode.Off));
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

    /// <summary>What a person does with it, each step from the window's place and size at the start.</summary>
    private async Task UseAsync(MiniPlayerWindow mini)
    {
        await StepAsync(mini, "a click on the mini player's Play", async () =>
        {
            await SmokeDesktop.PointAtAsync(mini.Handle, mini.View.PartForSmokeTest("PlayButton"));
            Require(SmokeDesktop.IsOver(mini.Handle), $"Play is not under the pointer: {SmokeDesktop.UnderPointer()}");
            var player = AppHost.App.Player;
            var played = player.IsPlaying;
            foreach (var plays in new[] { !played, played })
            {
                await SmokeDesktop.ClickAsync();
                await SmokeTest.UntilAsync(() => player.IsPlaying == plays, $"it {(plays ? "plays" : "pauses")}");
            }
        });

        // By what is no button.
        await StepAsync(mini, "the mini player is moved", async () =>
        {
            var before = mini.AppWindow.Position;
            await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.75, 0.85);
            await SmokeDesktop.DragAsync(60);
            await SmokeTest.UntilAsync(() => mini.AppWindow.Position is { } now && now.X == before.X && Math.Abs(now.Y - before.Y - 60) <= 1, "it is 60 further down");
        });

        // Down as far as the core lets a card of this width be high; and by a corner, which is wider then too.
        await StepAsync(mini, "the mini player's lower edge is dragged", () => ResizeAsync(mini, 0.5, 1 - (1.5 / 122), 0, 40, 340, 142));
        await StepAsync(mini, "the mini player's corner is dragged", async () =>
        {
            var right = mini.AppWindow.Position.X + mini.AppWindow.Size.Width;
            await ResizeAsync(mini, 6.0 / 340, 1 - (6.0 / 122), -60, 20, 400, 142);
            Require(Math.Abs(mini.AppWindow.Position.X + mini.AppWindow.Size.Width - right) <= 1, "its other side did not stay where it was");
            await shots!.CaptureAsync(mini.Handle, mini.View, "mini-card-custom", settle: 300);
        });

        await StepAsync(mini, "the mini player's menu", async () =>
        {
            await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.4, 0.5);
            await SmokeDesktop.ClickAsync(right: true);
            await SmokeTest.UntilAsync(() => mini.LastMenu is { IsOpen: true }, "a click of the other button opens it");
            await shots!.CaptureScreenAsync("mini-menu", settle: 400);
            var kept = AppHost.App.MiniPlayer.KeepOnTop;
            await SmokeDesktop.PointAtAsync(mini.Handle, mini.LastMenu!.Items.OfType<Microsoft.UI.Xaml.Controls.ToggleMenuFlyoutItem>().First());
            await SmokeDesktop.ClickAsync();
            await SmokeTest.UntilAsync(() => AppHost.App.MiniPlayer.KeepOnTop != kept, $"a click on Keep on Top changes it; {SmokeDesktop.UnderPointer()}");
            await SmokeTest.UntilAsync(() => !mini.LastMenu.IsOpen, "the choice closes it");
        });
        mini.LastMenu?.Hide();

        foreach (var edge in new[] { WindowEdge.Right, WindowEdge.Left, WindowEdge.Top })
        {
            await StepAsync(mini, $"the mini player hides at the screen's {edge} edge", () => HideAsync(mini, edge));
            mini.HidesForSmokeTest = false;
            mini.ComeBack(withKeyboard: false); // if its tab did not bring it
            await Task.Delay(400);
        }

        await StepAsync(mini, "a click on the mini player's cover", async () =>
        {
            await SmokeDesktop.PointAtAsync(mini.Handle, mini.View.PartForSmokeTest("CoverButton"));
            await SmokeDesktop.ClickAsync();
            await SmokeTest.UntilAsync(() => window.MiniPlayerShown is null, "it opens Jellyfesh");
        });
    }

    /// <summary>Dropped at an edge it slides away once the pointer has left it, and its tab brings it back; a second time too.</summary>
    private async Task HideAsync(MiniPlayerWindow mini, WindowEdge edge)
    {
        var area = Displays.Of(mini.AppWindow.Id).Work;
        await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.75, 0.85);
        mini.HidesForSmokeTest = true;
        var (at, size) = (mini.AppWindow.Position, mini.AppWindow.Size);
        await SmokeDesktop.DragAsync(
            edge switch
            {
                WindowEdge.Right => area.X + area.Width - size.Width - at.X,
                WindowEdge.Left => area.X - at.X,
                _ => area.X + ((area.Width - size.Width) / 2) - at.X,
            },
            edge == WindowEdge.Top ? area.Y - at.Y : 0);
        foreach (var time in new[] { "the first time", "again" })
        {
            SmokeDesktop.Park();
            await SmokeTest.UntilAsync(() => mini.IsHidden && mini.Tab is { AppWindow.IsVisible: true }, $"it goes once the pointer has left it, {time}");
            var face = mini.Tab!.Face;
            var (across, along) = edge == WindowEdge.Top ? (face.ActualHeight, face.ActualWidth) : (face.ActualWidth, face.ActualHeight);
            Require(Math.Abs(across - 12) <= 1 && Math.Abs(along - 72) <= 1, $"its tab is {across} x {along}, not 12 x 72");
            if (time == "the first time")
            {
                await shots!.CaptureScreenAsync($"mini-tab-{edge.ToString().ToLowerInvariant()}", settle: 200);
            }

            await SmokeDesktop.PointAtAsync(mini.Tab.Handle, face);
            await SmokeTest.UntilAsync(() => !mini.IsHidden, $"its tab brings it back, {time}; {SmokeDesktop.UnderPointer()}");
            await Task.Delay(600); // it slides in
        }

        await shots!.CaptureScreenAsync($"mini-back-{edge.ToString().ToLowerInvariant()}", settle: 0);
    }

    /// <summary>Drags what is at a point of the window and looks at the size this gives it, which is kept as Custom.</summary>
    private static async Task ResizeAsync(MiniPlayerWindow mini, double across, double down, int byX, int byY, int width, int height)
    {
        await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, across, down);
        await SmokeDesktop.DragAsync(byX, byY);
        await SmokeTest.UntilAsync(() => AppHost.App.MiniPlayer.Size == MiniPlayerSize.Custom, "it has a size of its own");
        await SmokeTest.FramesAsync(3);
        var (kept, shown, scale) = (AppHost.App.MiniPlayer, mini.AppWindow.Size, mini.View.XamlRoot.RasterizationScale);
        Require(
            Math.Abs(kept.Width - (double)width) <= 1 && Math.Abs(kept.Height - (double)height) <= 1,
            $"it was dragged to {width} x {height}, and {kept.Width} x {kept.Height} is kept");
        Require(
            Math.Abs(shown.Width - (kept.Width * scale)) <= 1 && Math.Abs(shown.Height - (kept.Height * scale)) <= 1,
            $"it is kept at {kept.Width} x {kept.Height}, and shows at {shown.Width} x {shown.Height} pixels");
    }

    private async Task StepAsync(MiniPlayerWindow mini, string what, Func<Task> step)
    {
        await SetAsync(MiniPlayerSettings.Default);
        if (!await SmokeTest.StepAsync(what, step))
        {
            await shots!.CaptureScreenAsync("mini-failed", settle: 0);
        }

        SmokeDesktop.Park();
        await Task.Delay(200);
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
