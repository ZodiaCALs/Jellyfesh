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
/// would close it, the plugin guide turns its pages (ADR-0048), and with pictures Enter Code, Sign In This
/// Device and the sheets of an account (ADR-0057) show in each of their states. A test's app has no code and no
/// account, and CI's build no plugins, so the offer, the account and the plugins in these pictures are stand-ins:
/// nothing is sent for them.
/// </summary>
internal sealed class SmokeDialogs(MainWindow window, SmokeScreenshots? shots, SmokeShapes shapes)
{
    /// <summary>A day far enough away for a picture that is made again next year.</summary>
    private static readonly long Until = new DateTimeOffset(2030, 1, 15, 12, 0, 0, TimeSpan.Zero).ToUnixTimeMilliseconds();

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
            await AccountsAsync(shots);
            await ModelsAsync(shots);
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

    /// <summary>
    /// An account's sheets (ADR-0057): signing in, what went wrong, making one, one device too many, Your Account with its
    /// devices and another password, the question before its end, and what Settings and the Pro sheet offer.
    /// </summary>
    private async Task AccountsAsync(SmokeScreenshots pictures)
    {
        Startup.EnterStage("smoke test: the sheets of an account");
        var pro = AppHost.App.Pro;
        var real = pro.State;
        var now = DateTimeOffset.Now.ToUnixTimeMilliseconds();
        const long day = 86_400_000;
        AccountDevice[] devices =
        [
            new("a", "windows", "Windows 11", "ThinkPad X1 Carbon", "0.2.0", now - (40 * day), now - 60_000, ThisDevice: true),
            new("b", "android", "Android 16", "Pixel 9", "0.2.0", now - (30 * day), now - (3 * 3_600_000), ThisDevice: false),
            new("c", "web", "macOS", "Chrome 131", "0.2.0", now - (90 * day), now - (12 * day), ThisDevice: false),
        ];
        var account = new ProAccount("mika.sato", AccountState.On, now, null, null, Until, Devices: 3, Limit: 3, FromCode: false, TemporaryPassword: false);
        var nobody = real with { Accounts = true, Codes = true, Active = false, Code = null, Account = null, SignIn = null, SignUp = SignUp.Open };
        var signedIn = nobody with { Active = true, Source = new ProSource.Account(account.Name), Account = account, AccountDevices = devices };

        // Signing in: the keyboard begins at the name, the eye shows what was typed, and what went wrong keeps it.
        var sheet = new AccountSignInViewModel(AppHost.Services);
        sheet.Follow(nobody);
        _ = ProDialogs.ShowAccountSignInAsync(AppHost.Platform, pro, sheet);
        await LookAsync(() => AccountSignInDialog.Current, "account-sign-in");
        var dialog = AccountSignInDialog.Current!;
        Require(FocusManager.GetFocusedElement(window.ContentRoot.XamlRoot) is TextBox, "the keyboard does not begin at the account's name");
        Visuals.All<TextBox>(dialog).First().Text = "mika.sato";
        var password = Visuals.All<PasswordBox>(dialog).First();
        password.Password = "correct horse battery";
        await SmokeTest.UntilAsync(() => sheet.CanGo, "a name and a password can be sent");
        var eye = Visuals.All<Button>(Visuals.All<Controls.PasswordField>(dialog).First()).First(button => button.Content is Controls.StrokeIcon);
        new Microsoft.UI.Xaml.Automation.Peers.ButtonAutomationPeer(eye).Invoke();
        await SmokeTest.UntilAsync(() => password.PasswordRevealMode == PasswordRevealMode.Visible, "the eye shows the password");
        sheet.Follow(nobody with { Version = 2, AccountError = AccountError.Wrong });
        await pictures.CaptureAsync(window, "account-sign-in-error");
        new Microsoft.UI.Xaml.Automation.Peers.ButtonAutomationPeer(eye).Invoke();
        await pictures.SetAppearanceAsync(AppearancePreference.Dark);
        sheet.Follow(nobody with { Version = 3, AccountTask = AccountTask.SigningIn });
        await pictures.CaptureAsync(window, "account-sign-in-works-dark");
        await pictures.SetAppearanceAsync(AppearancePreference.Light);

        // One device too many, and making an account.
        sheet.Follow(nobody with { Version = 4, AccountError = AccountError.Limit, AccountDevices = [devices[1], devices[2], devices[0] with { ThisDevice = false, Model = "Surface Laptop 5", LastMs = now - (70 * day) }] });
        await shapes.CheckAsync(window, "account-devices");
        await pictures.CaptureAsync(window, "account-devices");
        sheet.Follow(nobody with { Version = 5 });
        sheet.MakeInsteadCommand.Execute(null);
        await pictures.CaptureAsync(window, "account-make");
        sheet.Follow(nobody with { Version = 6, SignUp = SignUp.WithCode });
        window.ResizeForSmokeTest(ShellLayout.LeastWidth, ShellLayout.LeastHeight);
        await pictures.CaptureAsync(window, "account-make-smallest");
        CheckPlace(dialog, "account-make-smallest");
        window.ResizeForSmokeTest(1280, 860);
        await CloseAsync(() => AccountSignInDialog.Current);

        // Your Account: its devices, another password, and the question, which takes its place and gives it back.
        var yours = new AccountViewModel(AppHost.Services);
        yours.Follow(signedIn);
        _ = AccountDialog.ShowAsync(AppHost.Platform, yours, pro);
        await LookAsync(() => AccountDialog.Current, "account-yours");
        yours.OpenChangeCommand.Execute(null);
        await pictures.CaptureAsync(window, "account-yours-password");
        yours.CancelChangeCommand.Execute(null);
        yours.DeleteCommand.Execute(null);
        await LookAsync(() => ProDialogs.Current, "account-delete");
        await CloseQuestionAsync();
        await pictures.SetAppearanceAsync(AppearancePreference.Dark);
        yours.Follow(signedIn with { Version = 7, Active = false, Source = new ProSource.None(), Account = account with { State = AccountState.NoPro, ExpiresMs = null, TemporaryPassword = true } });
        await pictures.CaptureAsync(window, "account-yours-dark");
        await pictures.SetAppearanceAsync(AppearancePreference.Light);
        await CloseAsync(() => AccountDialog.Current);

        window.ShowSection("settings");
        ((SettingsPage)window.ShownPage!).ShowSection(SettingsSection.Extensions);
        pro.Update(nobody);
        await SmokeTest.FramesAsync(3);
        await shapes.CheckAsync(window, "signing in, in Settings");
        await pictures.CaptureAsync(window, "account-settings-out");
        pro.Update(signedIn with { Account = account with { TemporaryPassword = true } });
        await SmokeTest.FramesAsync(3);
        await shapes.CheckAsync(window, "an account in Settings");
        await pictures.CaptureAsync(window, "account-settings");
        pro.Update(nobody);
        pro.OpenSheetCommand.Execute(null);
        await LookAsync(() => ProDialogs.Current, "account-pro-sheet");
        await CloseAsync(() => ProDialogs.Current);
        pro.Update(real);
    }

    /// <summary>
    /// On-Device Models in Settings › Extensions (docs/models.md), in each of their states and on the narrowest window: the real
    /// models' names and sizes under a stand-in for AI Lyrics, which CI's build does not have. The arrows go from mark to mark.
    /// </summary>
    private async Task ModelsAsync(SmokeScreenshots pictures)
    {
        Startup.EnterStage("smoke test: the on-device models");
        window.ShowSection("settings");
        var settings = (SettingsPage)window.ShownPage!;
        settings.ShowSection(SettingsSection.Extensions);
        static SpeechModel Model(string id, string name, ulong bytes, SpeechModelStatus state, ModelNote note, ulong memory, uint languages, ModelFacts? more = null) =>
            new(id, name, bytes, state) { Facts = (more ?? new ModelFacts()) with { Note = note, MemoryBytes = memory * 1_000_000, Languages = languages } };
        var away = new SpeechModelStatus.NotDownloaded();
        SpeechModel[] models =
        [
            Model("tiny", "Tiny", 77_691_713, away, ModelNote.Quickest, 280, 99),
            Model("base", "Base", 147_951_465, new SpeechModelStatus.Ready(), ModelNote.Quick, 410, 99, new ModelFacts(InUse: true)),
            Model("base.en", "Base English", 147_964_211, away, ModelNote.QuickEnglish, 410, 1, new ModelFacts(Language: "en")),
            Model("small-q5_1", "Small Compact", 190_085_487, new SpeechModelStatus.Downloading(0.35f), ModelNote.Light, 650, 99, new ModelFacts(Next: true)),
            Model("small", "Small", 487_601_967, away, ModelNote.Balanced, 950, 99, new ModelFacts(Recommended: true)),
            Model("medium-q5_0", "Medium Compact", 539_212_467, away, ModelNote.Exact, 1400, 99, new ModelFacts(KeptBytes: 215_000_000)),
            Model("large-v3-turbo-q5_0", "Large Turbo Compact", 574_041_195, new SpeechModelStatus.Failed(AppHost.L.Get("Account_ErrorOffline")), ModelNote.ExactQuick, 1100, 100),
        ];
        var info = new PluginInfo("org.jellyfesh.ai-lyrics", "AI Lyrics", "0.2.0", "Jellyfesh", PluginBadge.Official, false, ["make_lyrics"], [], true, null, "{}", "{}", null, Kind: PluginKind.Extension);
        var state = AppHost.Services.Hub.State;
        var extension = new ExtensionViewModel(AppHost.Services, new PluginViewModel(AppHost.Services, settings.ViewModel));
        extension.Update(info, state with { AiLyrics = state.AiLyrics with { Models = models } });
        settings.ViewModel.Extensions.Clear();
        settings.ViewModel.Extensions.Add(extension);
        await SmokeTest.FramesAsync(3);
        DependencyObject? around = Visuals.All<Controls.ModelRadio>(settings).First(); // its list stands in the list of extensions
        while (around is not null and not ItemsRepeater)
        {
            around = VisualTreeHelper.GetParent(around);
        }

        var list = (ItemsRepeater)around!;
        var inUse = new List<int>();
        for (var i = 0; i < models.Length; i++)
        {
            if ((await MarkAsync(i, 0.5)).IsChecked == true)
            {
                inUse.Add(i);
            }
        }

        Require(inUse is [1], $"the models in use are {string.Join(", ", inUse)}, not 1");
        await MarkAsync(3, 0.5);
        await shapes.CheckAsync(window, "the on-device models");
        await pictures.CaptureAsync(window, "models");
        await pictures.SetAppearanceAsync(AppearancePreference.Dark);
        window.ResizeForSmokeTest(ShellLayout.LeastWidth, ShellLayout.LeastHeight);
        await SmokeTest.UntilAsync(() => window.UsesPhoneLayout, "the smallest window has the phone's layout");
        await Task.Delay(600);
        await MarkAsync(4, 0.3);
        await pictures.CaptureAsync(window, "models-smallest-dark");
        window.ResizeForSmokeTest(1280, 860);
        await pictures.SetAppearanceAsync(AppearancePreference.Light);

        // Choosing one that is not here asks, and the mark waits for the core.
        new Microsoft.UI.Xaml.Automation.Peers.RadioButtonAutomationPeer(await MarkAsync(0, 0.3)).Select();
        await LookAsync(() => AppHost.Platform.Open, "models-question");
        Require((await MarkAsync(0, 0.3)).IsChecked != true && (await MarkAsync(1, 0.3)).IsChecked == true, "the mark moved before the core said so");
        await CloseAsync(() => AppHost.Platform.Open);
        settings.ViewModel.Activate(); // what the core has, in the stand-in's place

        // The round mark of a model, which the list makes when its row comes into view.
        async Task<Controls.ModelRadio> MarkAsync(int i, double at)
        {
            var row = list.GetOrCreateElement(i);
            row.UpdateLayout();
            row.StartBringIntoView(new BringIntoViewOptions { VerticalAlignmentRatio = at, AnimationDesired = false });
            await SmokeTest.FramesAsync(3);
            return Visuals.All<Controls.ModelRadio>(list.TryGetElement(i) ?? row).First();
        }
    }

    /// <summary>Cancels the question, and waits until Your Account has its place again.</summary>
    private static async Task CloseQuestionAsync()
    {
        ProDialogs.Current?.Hide();
        await SmokeTest.UntilAsync(() => ProDialogs.Current is null && AppHost.Platform.Open is AccountDialog, "Your Account comes back after the question");
        await SmokeTest.FramesAsync(3);
    }

    /// <summary>Waits for a dialog, looks at its shapes and pictures it.</summary>
    private async Task LookAsync(Func<ContentDialog?> dialog, string name)
    {
        await SmokeTest.UntilAsync(() => dialog() is { IsLoaded: true }, $"a dialog opens ({name})"); // not only asked for: one may have to go first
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
