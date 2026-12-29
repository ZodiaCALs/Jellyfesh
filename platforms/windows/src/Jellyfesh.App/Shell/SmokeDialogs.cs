using Jellyfesh.App.Views;
using Jellyfesh.Core;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at the app's dialogs: the welcome guide opens and closes, as the person's Continue
/// would close it, the plugin guide turns its pages (ADR-0048), and with pictures Enter Code and Sign In
/// This Device show in each of their states. A test's app has no code and CI's build no plugins, so the offer
/// and the plugins in these pictures are stand-ins: nothing is sent for them.
/// </summary>
internal sealed class SmokeDialogs(MainWindow window, SmokeScreenshots? shots, SmokeShapes shapes)
{
    /// <summary>A day far enough away for a picture that is made again next year.</summary>
    private static readonly long Until = new DateTimeOffset(2027, 1, 15, 12, 0, 0, TimeSpan.Zero).ToUnixTimeMilliseconds();

    /// <summary>Names the folder of the repository's plugins, whose icons the stand-ins have.</summary>
    private const string PluginsVariable = "JF_SMOKE_PLUGINS";

    public async Task RunAsync()
    {
        Startup.EnterStage("smoke test: opening and closing the welcome guide");
        window.ShowWelcomeGuide();
        await LookAsync(() => WelcomeDialog.Current, "welcome-guide");
        Require(FocusManager.GetFocusedElement(window.ContentRoot.XamlRoot) is Button { Name: "CloseButton" }, "Enter does not go on from the welcome guide: the focus is not on Continue");
        await CloseAsync(() => WelcomeDialog.Current);
        await PluginGuideAsync();
        if (shots is not null)
        {
            await ProAsync(shots);
        }
    }

    /// <summary>
    /// Every page of the plugin guide, the last one in the dark and on a phone's width too; its question
    /// about unofficial plugins takes its place and gives it back.
    /// </summary>
    private async Task PluginGuideAsync()
    {
        Startup.EnterStage("smoke test: the plugin guide");
        var guide = AppHost.App.PluginGuide;
        guide.Show();
        foreach (var page in guide.Pages)
        {
            if (shots is not null && page is PluginGuidePage.AddSource or PluginGuidePage.Manage or PluginGuidePage.Install)
            {
                StandIn(guide.Plugins!, installed: page == PluginGuidePage.Install ? 1 : int.MaxValue);
            }

            await LookAsync(() => PluginGuideDialog.Current, $"plugin-guide-{(int)page + 1}");
            if (page == PluginGuidePage.Unofficial && guide.Plugins is { AllowCommunity: false } plugins)
            {
                plugins.AllowCommunity = true;
                await SmokeTest.UntilAsync(() => AppHost.Platform.Open is { } question and not PluginGuideDialog, "the question about unofficial plugins shows");
                await LookAsync(() => AppHost.Platform.Open, "plugin-guide-question");
                AppHost.Platform.Open?.Hide();
                await SmokeTest.UntilAsync(() => AppHost.Platform.Open is PluginGuideDialog, "the guide comes back");
                Require(guide.Page == page && !plugins.AllowCommunity, "the guide did not come back as it was");
            }

            guide.Turn(1);
        }

        if (shots is not null)
        {
            await shots.SetAppearanceAsync(AppearancePreference.Dark);
            guide.Turn(-1);
            StandIn(guide.Plugins!);
            await LookAsync(() => PluginGuideDialog.Current, "plugin-guide-dark");
            await shots.SetAppearanceAsync(AppearancePreference.Light);
            window.ResizeForSmokeTest(ShellLayout.LeastWidth, ShellLayout.LeastHeight);
            guide.Turn(-1);
            await LookAsync(() => PluginGuideDialog.Current, "plugin-guide-smallest");
            window.ResizeForSmokeTest(1280, 860);
        }

        await CloseAsync(() => PluginGuideDialog.Current);
        await SmokeTest.UntilAsync(() => AppHost.App.Settings.PluginGuideSeen, "the plugin guide has been seen");
    }

    /// <summary>Enter Code, and Sign In This Device (ADR-0054): the first offer, a try that failed, Pro paused for it, and what Settings shows.</summary>
    private async Task ProAsync(SmokeScreenshots pictures)
    {
        Startup.EnterStage("smoke test: Enter Code and Sign In This Device");
        var pro = AppHost.App.Pro;
        pro.EnterCodeCommand.Execute(null);
        await LookAsync(() => ProDialogs.Current, "enter-code");
        await CloseAsync(() => ProDialogs.Current);

        var first = new ProSignIn(Until, Needed: false, Prompt: true, SigningIn: false, Error: null, DevicesInUse: null, CodeNeeded: false);
        var offer = new SignInDeviceViewModel(AppHost.Services, first, byItself: true);
        _ = ProDialogs.ShowSignInAsync(AppHost.Platform, pro, offer, AppHost.L);
        await LookAsync(() => ProDialogs.Current, "sign-in-this-device");
        offer.Offer = first with { Error = CodeError.Limit, DevicesInUse = 3 };
        await pictures.CaptureAsync(window, "sign-in-this-device-error");
        await pictures.SetAppearanceAsync(AppearancePreference.Dark);
        offer.Offer = first with { Needed = true, SigningIn = true };
        await pictures.CaptureAsync(window, "sign-in-this-device-needed-dark");
        await pictures.SetAppearanceAsync(AppearancePreference.Light);
        await CloseAsync(() => ProDialogs.Current);

        window.ShowSection("settings");
        var settings = (SettingsPage)window.ShownPage!;
        settings.ShowSection(SettingsSection.Sources);
        await SmokeTest.FramesAsync(3);
        StandIn(settings.ViewModel);
        await shapes.CheckAsync(window, "Settings with plugins");
        await pictures.CaptureAsync(window, "settings-sources-plugins");
        settings.ViewModel.SourcePresets.Clear();
        settings.ViewModel.Plugins.Clear();

        var real = pro.State;
        settings.ShowSection(SettingsSection.Extensions);
        var code = new ProCodeStatus("7K2Q", CodeState.On, DateTimeOffset.Now.ToUnixTimeMilliseconds(), null, null, false);
        pro.Update(real with { Active = true, Source = new ProSource.Code("7K2Q"), Code = code, SignIn = first with { Prompt = false } });
        await SmokeTest.FramesAsync(3);
        await shapes.CheckAsync(window, "Jellyfesh Pro in Settings");
        await pictures.CaptureAsync(window, "sign-in-this-device-settings");
        pro.Update(real with { Code = code with { State = CodeState.Paused }, SignIn = first with { Needed = true, Prompt = false } });
        await pictures.CaptureAsync(window, "sign-in-this-device-settings-needed");
        pro.OpenSheetCommand.Execute(null);
        await LookAsync(() => ProDialogs.Current, "sign-in-this-device-pro-sheet");
        await CloseAsync(() => ProDialogs.Current);
        pro.Update(real);
    }

    /// <summary>Waits for a dialog, looks at its shapes and pictures it.</summary>
    private async Task LookAsync(Func<ContentDialog?> dialog, string name)
    {
        await SmokeTest.UntilAsync(() => dialog() is not null, $"a dialog opens ({name})");
        SmokeShapes.Collect();
        await SmokeTest.FramesAsync(3);
        await shapes.CheckAsync(window, name);
        if (shots is not null)
        {
            await shots.CaptureAsync(window, name);
        }

        CheckAccent(dialog()!, name);
        CheckPlace(dialog()!, name);
    }

    /// <summary>A switch that is on has the theme's accent in a dialog too, not Windows' (ShellPlatform.ShowAsync).</summary>
    private static void CheckAccent(ContentDialog dialog, string name)
    {
        var accent = ((SolidColorBrush)Application.Current.Resources["JfAccent"]).Color;
        foreach (var track in Visuals.All<ToggleSwitch>(dialog).Where(s => s is { IsOn: true, IsEnabled: true, ActualWidth: > 0 }).SelectMany(Visuals.All<Rectangle>).Where(r => r.Name == "SwitchKnobBounds"))
        {
            Require(track.Fill is SolidColorBrush fill && fill.Color == accent, $"a switch in {name} has another colour than the theme's accent");
        }
    }

    /// <summary>All of a dialog's sheet is in the window.</summary>
    private static void CheckPlace(ContentDialog dialog, string name)
    {
        var sheet = Visuals.All<Grid>(dialog).SelectMany(Visuals.All<Border>).FirstOrDefault(b => b.Name == "BackgroundElement");
        Require(sheet is { ActualWidth: > 0, ActualHeight: > 0 }, $"{name} has no sheet");
        var at = sheet!.TransformToVisual(null).TransformBounds(new Rect(0, 0, sheet.ActualWidth, sheet.ActualHeight));
        var room = dialog.XamlRoot.Size;
        Require(at.Left >= -1 && at.Top >= -1 && at.Right <= room.Width + 1 && at.Bottom <= room.Height + 1, $"{name} is not in the window: {at} in {room}");
    }

    /// <summary>
    /// The services of Add a Source and the first <paramref name="installed"/> of the plugins a release comes with,
    /// one of them unofficial, in place of what this build has. The core's next change puts that back.
    /// </summary>
    private static void StandIn(SettingsViewModel settings, int installed = int.MaxValue)
    {
        var folder = Environment.GetEnvironmentVariable(PluginsVariable) ?? string.Empty;
        PluginInfo Plugin(string id, string name, PluginBadge badge = PluginBadge.Official, PluginKind kind = PluginKind.Source)
        {
            var icon = System.IO.Path.Combine(folder, id, "icon.png");
            return new("org.jellyfesh." + id, name, "0.1.2", "Jellyfesh", badge, false, [], [AuthMethod.PasswordExchange], badge == PluginBadge.Official, null, "{}", "{}", File.Exists(icon) ? icon : null, Kind: kind);
        }

        PluginInfo[] plugins =
        [
            Plugin("jellyfin", "Jellyfin"),
            Plugin("subsonic", "Subsonic"),
            Plugin("qqmusic", "QQ Music"),
            Plugin("spotify", "Spotify"),
            Plugin("netease", "NetEase Cloud Music", PluginBadge.Community),
            Plugin("ai-lyrics", "AI Lyrics", kind: PluginKind.Extension),
            Plugin("customize", "Customize", kind: PluginKind.Extension),
        ];
        settings.SourcePresets.Clear();
        foreach (var (id, name, plugin, account) in new[]
        {
            ("jellyfin", "Jellyfin", 0, "sample"), ("navidrome", "Navidrome", 1, null), ("subsonic", "Subsonic", 1, null),
            ("qqmusic", "QQ Music", 2, null), ("spotify", "Spotify", 3, null), ("netease", "NetEase Cloud Music", 4, null),
        })
        {
            settings.SourcePresets.Add(new SourcePresetViewModel(new SourcePreset(id, name, plugins[plugin].Id, [AuthMethod.PasswordExchange], false, null, null, account), plugins[plugin], AppHost.L));
        }

        settings.Plugins.Clear();
        foreach (var info in plugins.Take(installed))
        {
            var row = new PluginViewModel(AppHost.Services, settings);
            row.Update(info);
            settings.Plugins.Add(row);
        }
    }

    private static void Require(bool holds, string otherwise)
    {
        if (!holds)
        {
            throw new InvalidOperationException(otherwise);
        }
    }

    private static async Task CloseAsync(Func<ContentDialog?> dialog)
    {
        dialog()?.Hide();
        await SmokeTest.UntilAsync(() => dialog() is null && !AppHost.Platform.IsBusy, "the dialog closes");
        await SmokeTest.FramesAsync(3);
    }
}
