using Jellyfesh.App.Views;
using Jellyfesh.Services;
using Microsoft.UI.Xaml;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at Settings › Appearance › Language (ADR-0055), which ends the run for the words of another
/// language: it chooses Traditional Chinese and presses Restart Now, so Jellyfesh closes as ever and the same executable
/// starts again with this test's switch (<see cref="Program"/>). The Jellyfesh that came back looks whether it is where
/// the other one was, in the language chosen, and says so in the log, for which scripts/smoke-test.ps1 waits.
/// </summary>
internal static class SmokeRestart
{
    private const string Chosen = "zh-Hant";

    /// <summary>Chooses the language as the menu does and presses Restart Now. This process ends with it.</summary>
    public static async Task LeaveAsync(MainWindow window)
    {
        Startup.EnterStage("smoke test: another language, and Restart Now");
        if (window.ShowSection("settings") is not SettingsPage page)
        {
            throw new InvalidOperationException("Settings did not open");
        }

        // As large as fits CI's own screen: the larger one of the test ends with this process.
        window.ResizeForSmokeTest(820, 620);
        page.ShowLanguage();
        await SmokeTest.FramesAsync(3);
        var language = page.ViewModel.Language;
        language.Index = Formatting.AppLanguages.All.ToList().FindIndex(l => l.Tag == Chosen);
        await SmokeTest.UntilAsync(() => page.RestartShownForSmokeTest, "the row with Restart Now shows");
        AppLog.Write("smoke test: every page opened and was drawn");
        Startup.ExitCode = ExitCodes.Ok;
        language.RestartCommand.Execute(null);
    }

    /// <summary>The Jellyfesh that Restart Now started.</summary>
    public static async Task ComeBackAsync(MainWindow window, WindowPlace was)
    {
        Startup.EnterStage("smoke test: Jellyfesh came back");
        var shots = SmokeScreenshots.FromEnvironment();
        await SmokeTest.FramesAsync(3);
        await SmokeTest.UntilAsync(() => (window.ShownPage as SettingsPage)?.LanguageShownForSmokeTest == true, "Settings shows its Language");
        var (at, size) = (window.AppWindow.Position, window.AppWindow.Size);
        if ((at.X, at.Y, size.Width, size.Height) != (was.X, was.Y, was.Width, was.Height))
        {
            throw new InvalidOperationException($"the window was at {was} and came back at {at.X},{at.Y},{size.Width},{size.Height}");
        }

        var page = (SettingsPage)window.ShownPage!;
        var shown = Formatting.LocalizerExtensions.LanguageTag(AppHost.L);
        if (shown != Chosen || page.ViewModel.Language.NeedsRestart)
        {
            throw new InvalidOperationException($"{Chosen} was chosen, and Jellyfesh is in {shown}");
        }

        if (shots is not null)
        {
            await shots.CaptureAsync(window, "settings-restarted");
        }

        page.ViewModel.Language.Index = 0; // as it was, for the next start
        AppLog.Write($"smoke test: started again, in {shown}, where it was");
        Startup.ExitCode = ExitCodes.Ok;
        window.Close();
    }
}
