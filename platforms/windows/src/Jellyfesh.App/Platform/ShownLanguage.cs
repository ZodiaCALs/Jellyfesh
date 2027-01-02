using System.Globalization;
using Jellyfesh.App.Shell;
using Jellyfesh.Formatting;
using Jellyfesh.Services;
using Microsoft.Windows.Globalization;

namespace Jellyfesh.App.Platform;

/// <summary>
/// Puts Jellyfesh into the language chosen in Settings › Appearance › Language (ADR-0055). It runs before XAML starts:
/// the words come from the resource index the moment a page is made, and a page keeps the ones it was made with.
/// </summary>
internal static class ShownLanguage
{
    public static void Use(DevicePreferences device)
    {
        var tag = SmokeScreenshots.Language ?? AppLanguages.Chosen(device);
        if (tag is null)
        {
            if (ApplicationLanguages.PrimaryLanguageOverride is { Length: > 0 })
            {
                // Windows keeps it for a packaged app, from the time a language was chosen.
                ApplicationLanguages.PrimaryLanguageOverride = string.Empty;
            }

            return;
        }

        ApplicationLanguages.PrimaryLanguageOverride = tag;
        CultureInfo.DefaultThreadCurrentCulture = CultureInfo.CurrentCulture = AppLanguages.CultureFor(tag, CultureInfo.CurrentCulture);
        CultureInfo.DefaultThreadCurrentUICulture = CultureInfo.CurrentUICulture = CultureInfo.GetCultureInfo(tag);
        AppLog.Write($"start-up: shown in {tag}, with the dates and numbers of {CultureInfo.CurrentCulture.Name}");
    }
}
