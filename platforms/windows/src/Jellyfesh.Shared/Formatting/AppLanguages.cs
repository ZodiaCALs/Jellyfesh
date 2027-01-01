using System.Globalization;
using Jellyfesh.Services;

namespace Jellyfesh.Formatting;

/// <summary>A choice of Settings › Appearance › Language (ADR-0055).</summary>
/// <param name="Tag">en, zh-Hans, zh-Hant or ja; null follows Windows.</param>
/// <param name="Name">Its name in its own language and script; null for System, whose word is the app's.</param>
public sealed record AppLanguage(string? Tag, string? Name);

/// <summary>
/// The language Jellyfesh is shown in (ADR-0055). The app keeps the choice and not the core, because it is needed before
/// XAML and the core start: it is one of this device's preferences, and without one the app follows Windows.
/// </summary>
public static class AppLanguages
{
    public const string PreferenceKey = "language";

    /// <summary>In the order Settings lists them, the same in every app.</summary>
    public static IReadOnlyList<AppLanguage> All { get; } =
    [
        new(null, null),
        new("en", "English"),
        new("zh-Hans", "简体中文"),
        new("zh-Hant", "繁體中文"),
        new("ja", "日本語"),
    ];

    /// <summary>The language chosen on this device; null for the system's, and for one the app has no words in.</summary>
    public static string? Chosen(DevicePreferences device)
    {
        ArgumentNullException.ThrowIfNull(device);
        var kept = device.Get(PreferenceKey);
        return All.FirstOrDefault(l => l.Tag is not null && string.Equals(l.Tag, kept, StringComparison.OrdinalIgnoreCase))?.Tag;
    }

    /// <summary>Keeps a choice of <see cref="All"/> for the next start; null, System, is kept as nothing at all.</summary>
    public static void Choose(DevicePreferences device, string? tag)
    {
        ArgumentNullException.ThrowIfNull(device);
        device.Set(PreferenceKey, tag);
    }

    /// <summary>
    /// How dates and numbers are written, and words sorted, in a chosen language: as in the person's own region while
    /// people there speak it (English with British dates), else as in the language's largest.
    /// </summary>
    public static CultureInfo CultureFor(string tag, CultureInfo region)
    {
        ArgumentNullException.ThrowIfNull(region);
        for (var culture = region; culture.Name.Length > 0; culture = culture.Parent)
        {
            if (string.Equals(culture.Name, tag, StringComparison.OrdinalIgnoreCase))
            {
                return region;
            }
        }

        return CultureInfo.GetCultureInfo(tag switch
        {
            "zh-Hans" => "zh-CN",
            "zh-Hant" => "zh-TW",
            "ja" => "ja-JP",
            _ => "en-US",
        });
    }
}
