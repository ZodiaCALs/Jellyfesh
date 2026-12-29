using Jellyfesh.App.Controls;
using Jellyfesh.Appearance;
using Jellyfesh.Core;
using Jellyfesh.ViewModels;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at the opening animation (ADR-0047), which no other step has: it plays to its end
/// and is gone, a moment of it is pictured in each of its parts, and a click ends it and reaches nothing
/// underneath.
/// </summary>
internal sealed class SmokeOpening(MainWindow window, SmokeScreenshots? shots)
{
    public async Task RunAsync()
    {
        Startup.EnterStage("smoke test: the opening animation");
        window.PlayOpening(AppIcons.Automatic, still: false);
        Require(window.OpeningPlays, "the opening animation did not start");
        await SmokeTest.UntilAsync(() => !window.OpeningPlays, "the opening animation ends");
        if (shots is null)
        {
            return;
        }

        await PictureAsync("opening-1", 260);
        await PictureAsync("opening-2", 520);
        await PictureAsync("opening-3", 780);
        await PictureAsync("opening-4", 1130);
        await PictureAsync("opening-lagoon", 1130, "lagoon");
        await PictureAsync("opening-still", 450, still: true);
        await shots.SetAppearanceAsync(AppearancePreference.Dark);
        await PictureAsync("opening-dark", 1130);
        window.ResizeForSmokeTest(ShellLayout.LeastWidth, 760);
        await PictureAsync("opening-dark-phone", 1130);
        window.ResizeForSmokeTest(1280, 860);
        await shots.SetAppearanceAsync(AppearancePreference.Light);
        if (SmokeDesktop.IsThere)
        {
            await ClickAsync();
        }
    }

    /// <summary>The screen this long after it has begun.</summary>
    private async Task PictureAsync(string name, int after, string icon = AppIcons.Automatic, bool still = false)
    {
        window.PlayOpening(icon, still);
        await SmokeTest.FramesAsync(2);
        await Task.Delay(after);
        await shots!.CaptureAsync(window, name, settle: 0);
        await SmokeTest.UntilAsync(() => !window.OpeningPlays, "the opening animation ends");
    }

    /// <summary>A click where a place stands ends it, and does not open that place.</summary>
    private async Task ClickAsync()
    {
        window.ShowSection("home");
        await SmokeTest.FramesAsync(3);
        var albums = SmokeTest.All<SidebarItem>(window.ContentRoot).First(p => p is { Place: "albums", ActualWidth: > 0 });
        window.PlayOpening(AppIcons.Automatic, still: false);
        await SmokeDesktop.PointAtAsync(window, albums);
        await SmokeDesktop.ClickAsync();
        await SmokeTest.UntilAsync(() => !window.OpeningPlays, "a click ends the opening animation");
        await SmokeTest.FramesAsync(3);
        Require(window.Section == "home", "the click on the opening animation reached the sidebar");
        SmokeDesktop.Park();
    }

    private static void Require(bool holds, string otherwise)
    {
        if (!holds)
        {
            throw new InvalidOperationException(otherwise);
        }
    }
}
