using Jellyfesh.App.Platform;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at the mini player (ADR-0049): its window in each layout and shape, pointed at,
/// dark, with its menu; and what a person does with it: it is moved, its edge is dragged for a size of its
/// own, and dropped at the screen's edge it slides away and comes back at its tab.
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
            if (SmokeDesktop.IsThere)
            {
                await ProbeAsync(mini);
            }

            await PicturesAsync(mini);
            if (SmokeDesktop.IsThere)
            {
                try
                {
                    await UseAsync(mini);
                }
                catch (InvalidOperationException e)
                {
                    AppLog.Write("smoke test: the mini player does not answer the pointer", e);
                }
            }
        }

        Startup.EnterStage("smoke test: closing the mini player");
        window.ExitCompact();
        await SmokeTest.UntilAsync(() => window.MiniPlayerShown is null && window.IsShownForSmokeTest, "the app's window comes back");
        await SmokeTest.FramesAsync(3);
    }

    /// <summary>For the log: whether the pointer reaches the window, and what is there, as it is and with one thing after another changed.</summary>
    private static async Task ProbeAsync(MiniPlayerWindow mini)
    {
        var seen = 0;
        mini.View.AddHandler(UIElement.PointerMovedEvent, new PointerEventHandler((_, _) => seen++), true);
        mini.View.AddHandler(UIElement.PointerEnteredEvent, new PointerEventHandler((_, _) => seen++), true);
        async Task TryAsync(string what)
        {
            SmokeDesktop.Park();
            await Task.Delay(300);
            seen = 0;
            await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.6, 0.3);
            await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.65, 0.4);
            AppLog.Write($"smoke test: the mini player {what}: {seen} pointer events; {SmokeDesktop.UnderPointer()}");
            SmokeDesktop.Park();
        }

        AppLog.Write($"smoke test: the mini player's window: {SmokeDesktop.Inside(mini.Handle)}");
        await TryAsync("as it is");
        Win32.SetForegroundWindow(mini.Handle);
        await TryAsync("in front");
        var style = Win32.GetWindowLongPtr(mini.Handle, Win32.GWL_EXSTYLE);
        Win32.SetWindowLongPtr(mini.Handle, Win32.GWL_EXSTYLE, style & ~0x08000000);
        await TryAsync("that may be activated");
        mini.Activate();
        await TryAsync("activated");
        var backdrop = mini.SystemBackdrop;
        mini.SystemBackdrop = null;
        await TryAsync("not clear");
        mini.SystemBackdrop = backdrop;
        Win32.SetWindowLongPtr(mini.Handle, Win32.GWL_EXSTYLE, style);
        await TryAsync("as it was");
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
            await shots.CaptureAsync(mini.Handle, mini.View, name + "-pointed", settle: 300);
            SmokeDesktop.Park();
        }
    }

    private async Task UseAsync(MiniPlayerWindow mini)
    {
        // Moved by what is no button.
        await SetAsync(MiniPlayerSettings.Default);
        var before = mini.AppWindow.Position;
        await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.75, 0.85);
        await SmokeDesktop.DragAsync(60);
        await SmokeTest.UntilAsync(() => mini.AppWindow.Position.Y == before.Y + 60, "a drag moves the mini player");

        // Its lower edge dragged: a size of its own, kept as Custom.
        await SmokeDesktop.PointAtAsync(mini.Handle, mini.View, 0.5, 0.985);
        await SmokeDesktop.DragAsync(40);
        await SmokeTest.UntilAsync(() => AppHost.App.MiniPlayer is { Size: MiniPlayerSize.Custom, Height: 162 }, "a drag of its edge gives it a size of its own");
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
    }

    private static async Task SetAsync(MiniPlayerSettings settings)
    {
        AppHost.Services.Send(new CoreCommand.SetSettings(AppHost.App.Settings with { MiniPlayer = settings }));
        await SmokeTest.UntilAsync(() => AppHost.App.MiniPlayer == settings, "the mini player's settings change");
        await Task.Delay(150);
    }
}
