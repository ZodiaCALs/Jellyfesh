using Jellyfesh.App.Theming;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at Customize's Corners, Text Size and Density over the whole app (Theming/LookResources):
/// two looks, one large and round and one small and square, changed while the window shows a page, as Customize's
/// sliders do; the places it has, in pictures; and that the window's corners, a song's title and a row follow
/// at once and come back.
/// </summary>
internal sealed class SmokeLook(MainWindow window, SmokeScreenshots shots, SmokeShapes shapes)
{
    public async Task RunAsync()
    {
        var own = AppHost.App.Look;
        window.ResizeForSmokeTest(1280, 860);
        window.ShowSection("songs");
        await Task.Delay(800);
        try
        {
            await ShowAsync("look-large", own with { Customized = true, CornerScale = 1.6f, TextScale = 1.3f, Density = Density.Roomy });
            await ShowAsync("look-small", own with { Customized = true, CornerScale = 0f, TextScale = 0.85f, Density = Density.Compact });
        }
        finally
        {
            AppHost.App.Look = own;
        }

        window.ShowSection("songs");
        await SmokeTest.FramesAsync(3);
        Check(own);
    }

    private async Task ShowAsync(string name, LookState look)
    {
        AppHost.App.Look = look;
        await SmokeTest.FramesAsync(3);
        Check(look);
        await shots.CaptureAsync(window, name + "-songs");
        foreach (var section in new[] { "home", "albums", "settings" })
        {
            window.ShowSection(section);
            await Task.Delay(500);
            await shapes.CheckAsync(window, name + " " + section);
            await shots.CaptureAsync(window, $"{name}-{section}");
        }

        await shots.AlbumAsync(window, name + "-album");
        window.OpenNowPlaying(Views.NowPlayingPanel.Lyrics);
        await shots.CaptureAsync(window, name + "-now-playing", settle: 1500);
        window.CloseNowPlaying();
        await Task.Delay(600);
        window.ShowSection("songs");
        await SmokeTest.FramesAsync(3);
        Check(look);
    }

    /// <summary>The page that shows has the look's measures, in what was there before it changed too.</summary>
    private void Check(LookState look)
    {
        var corner = WindowOutline.Radius(TokenValues.Number("Radius.2xl") * look.Corners);
        Require(Math.Abs(window.Frame.Radius - corner) < 0.01, $"the window's corners are {window.Frame.Radius}, not {corner}");
        var panel = Visuals.All<Border>(window.ContentRoot).FirstOrDefault(b => b.Name == "SidebarSurface")?.CornerRadius.TopLeft;
        Require(panel is { } round && Math.Abs(round - (corner - WindowOutline.Gap)) < 0.01, $"the sidebar's corners are {panel}, not {corner - WindowOutline.Gap}");
        var list = (ListViewBase)window.ShownPage!.FindName("SongList");
        var row = (FrameworkElement)list.ContainerFromIndex(0);
        var height = Math.Max(44, 52 * look.Spacing);
        Require(Math.Abs(row.ActualHeight - height) < 1, $"a song's row is {row.ActualHeight} high, not {height}");
        var title = Visuals.All<TextBlock>(row).First().FontSize;
        Require(Math.Abs(title - (14 * look.TextSize)) < 0.01, $"a song's title is {title} large, not {14 * look.TextSize}");
        var heading = Visuals.All<TextBlock>(list).First().FontSize;
        Require(Math.Abs(heading - AppHost.Metrics.TitleSize) < 0.01, $"the page's title is {heading} large, not {AppHost.Metrics.TitleSize}");
    }

    private static void Require(bool holds, string otherwise)
    {
        if (!holds)
        {
            throw new InvalidOperationException(otherwise);
        }
    }
}
