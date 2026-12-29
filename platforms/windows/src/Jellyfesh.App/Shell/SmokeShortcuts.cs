using Jellyfesh.App.Views;
using Jellyfesh.Core;
using Jellyfesh.Settings;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at Customize's Shortcut Keys (ADR-0052): the rows at rest, one that listens, a key
/// it cannot have and one another command has, pressed on the keyboard; then a new key, which works at once
/// while it is tried. Customize is the package CI builds from this repository (JF_SMOKE_CUSTOMIZE,
/// scripts/smoke-test.ps1): without the release's signature, so it is installed as an unofficial plugin.
/// </summary>
internal sealed class SmokeShortcuts(MainWindow window, SmokeScreenshots shots, SmokeShapes shapes)
{
    /// <summary>Names the package; without it nothing here is done.</summary>
    private const string PackageVariable = "JF_SMOKE_CUSTOMIZE";

    public async Task RunAsync()
    {
        if (Environment.GetEnvironmentVariable(PackageVariable) is not { Length: > 0 } package)
        {
            AppLog.Write("smoke test: no package of Customize, so its shortcut keys are not looked at");
            return;
        }

        Startup.EnterStage("smoke test: installing Customize");
        AppHost.Services.Send(new CoreCommand.AllowCommunityPlugins());
        AppHost.Services.Send(new CoreCommand.InstallPlugin(package));
        window.ShowSection("settings");
        var settings = (SettingsPage)window.ShownPage!;
        settings.ShowSection(SettingsSection.Extensions);
        await SmokeTest.UntilAsync(() => Customize(settings) is { HasSettings: true, IsEnabled: true }, "Customize is installed", seconds: 40);

        Startup.EnterStage("smoke test: the shortcut keys");
        var plugin = Customize(settings)!;
        var rows = plugin.Form!.Fields.Where(f => f.Shortcut is { IsShown: true }).ToList();
        Require(rows.Count == Enum.GetValues<ShortcutCommand>().Length, $"Customize shows {rows.Count} shortcut keys");
        await ShowAsync(settings, rows[0].Shortcut!, 0.1);
        await shapes.CheckAsync(window, "the shortcut keys");
        await shots.CaptureAsync(window, "shortcut-keys");
        if (SmokeDesktop.IsThere)
        {
            await RecordAsync(settings, rows.Select(f => f.Shortcut!).First(r => r.Shortcut!.Command == ShortcutCommand.Albums));
        }

        // The page may be another by now, so the core's state is asked.
        AppHost.Services.Send(new CoreCommand.UninstallPlugin(plugin.Id));
        await SmokeTest.UntilAsync(() => AppHost.Services.Hub.State.Sources.Find(plugin.Id) is null, "Customize is uninstalled", seconds: 20);
    }

    private async Task RecordAsync(SettingsPage settings, ShortcutField row)
    {
        await ListenAsync(settings, row);
        await shapes.CheckAsync(window, "a shortcut key's row that listens");
        SmokeDesktop.Park();
        await shots.CaptureAsync(window, "shortcut-keys-listening");

        // The page behind does not get the key, and the row goes on listening.
        await SmokeDesktop.KeyAsync(VirtualKey.Control, VirtualKey.C);
        await SmokeTest.UntilAsync(() => row is { IsListening: true, OffersReplace: false, Note: { } note } && note.Contains("Ctrl+C", StringComparison.Ordinal), "Ctrl+C is refused");
        await shots.CaptureAsync(window, "shortcut-keys-refused");

        await SmokeDesktop.KeyAsync(VirtualKey.Control, VirtualKey.F);
        await SmokeTest.UntilAsync(() => row is { IsListening: false, OffersReplace: true }, "Ctrl+F is Search's");
        await shots.CaptureAsync(window, "shortcut-keys-in-use");
        row.CancelCommand.Execute(null);

        await ListenAsync(settings, row);
        await SmokeDesktop.KeyAsync(VirtualKey.Escape);
        await SmokeTest.UntilAsync(() => !row.IsListening && window.Section == "settings", "Esc stops the row and stays on the page");

        // A key of its own is tried at once: it opens Albums, and the page it was tried on lets it go.
        await ListenAsync(settings, row);
        await SmokeDesktop.KeyAsync(VirtualKey.Control, VirtualKey.Shift, VirtualKey.Y);
        await SmokeTest.UntilAsync(() => row is { IsListening: false, CanReset: true } && settings.ViewModel.Trial.IsActive, "Ctrl+Shift+Y is Albums'");
        await ShowAsync(settings, row, 0.4);
        await shots.CaptureAsync(window, "shortcut-keys-tried");
        await Task.Delay(300);
        await SmokeDesktop.KeyAsync(VirtualKey.Control, VirtualKey.Shift, VirtualKey.Y);
        await SmokeTest.UntilAsync(() => window.Section == "albums", "the new key opens Albums");
    }

    private async Task ListenAsync(SettingsPage settings, ShortcutField row)
    {
        await SmokeDesktop.PointAtAsync(window, await ShowAsync(settings, row, 0.4));
        await SmokeDesktop.ClickAsync();
        await SmokeTest.UntilAsync(() => row.IsListening, "a shortcut key's row listens");
    }

    /// <summary>Scrolls a row's button this far down the page. The rows are made as they come into view, so it goes down the page until there it is.</summary>
    private static async Task<FrameworkElement> ShowAsync(SettingsPage settings, ShortcutField row, double down)
    {
        Button? Find() => SmokeTest.All<Button>(settings).FirstOrDefault(b => b.Command == row.ListenCommand);
        var button = Find();
        for (var offset = 0.0; button is null && settings.ScrollToForSmokeTest(offset); offset += 300)
        {
            await SmokeTest.FramesAsync(3);
            button = Find();
        }

        Require(button is not null, $"no button on the page is for {row.Title}");
        button!.StartBringIntoView(new BringIntoViewOptions { VerticalAlignmentRatio = down, AnimationDesired = false });
        await SmokeTest.FramesAsync(4);
        return button;
    }

    private static PluginViewModel? Customize(SettingsPage settings) => settings.ViewModel.Extensions.Select(e => e.Plugin).FirstOrDefault(p => p.TriesSettings);

    private static void Require(bool holds, string otherwise)
    {
        if (!holds)
        {
            throw new InvalidOperationException(otherwise);
        }
    }
}
