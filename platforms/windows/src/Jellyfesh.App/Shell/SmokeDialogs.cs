using Jellyfesh.App.Views;
using Jellyfesh.Core;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at the app's dialogs: the welcome guide opens and closes, as the person's Continue
/// would close it, and with pictures Enter Code and Sign In This Device show in each of their states. A
/// test's app has no code, so the offer in these pictures is a stand-in: nothing is sent for it.
/// </summary>
internal sealed class SmokeDialogs(MainWindow window, SmokeScreenshots? shots, SmokeShapes shapes)
{
    /// <summary>A day far enough away for a picture that is made again next year.</summary>
    private static readonly long Until = new DateTimeOffset(2027, 1, 15, 12, 0, 0, TimeSpan.Zero).ToUnixTimeMilliseconds();

    public async Task RunAsync()
    {
        Startup.EnterStage("smoke test: opening and closing the welcome guide");
        window.ShowWelcomeGuide();
        await LookAsync(() => WelcomeDialog.Current, "welcome-guide");
        await CloseAsync(() => WelcomeDialog.Current);
        if (shots is not null)
        {
            await ProAsync(shots);
        }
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

        var real = pro.State;
        window.ShowSection("settings");
        var settings = (SettingsPage)window.ShownPage!;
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
    }

    private static async Task CloseAsync(Func<ContentDialog?> dialog)
    {
        dialog()?.Hide();
        await SmokeTest.UntilAsync(() => dialog() is null && !AppHost.Platform.IsBusy, "the dialog closes");
        await SmokeTest.FramesAsync(3);
    }
}
