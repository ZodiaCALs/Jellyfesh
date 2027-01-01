using System.Globalization;
using Jellyfesh.Formatting;
using Jellyfesh.Services;
using Jellyfesh.Tests.Support;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>Settings › Appearance › Language (ADR-0055): this device's choice, for the next start.</summary>
public class LanguageTests
{
    [Fact]
    public void The_choices_are_the_system_and_the_four_languages_by_their_own_names()
    {
        using var h = new AppHarness(English.Instance);
        h.Started();
        var language = h.App.CreateSettings(_ => null).Language;
        Assert.Equal(["System", "English", "简体中文", "繁體中文", "日本語"], language.Names);
        Assert.Equal(0, language.Index);
        Assert.False(language.NeedsRestart);
    }

    [Fact]
    public void A_choice_is_kept_on_this_device_and_counts_from_the_next_start()
    {
        using var h = new AppHarness(English.Instance);
        h.Started();
        var language = h.App.CreateSettings(_ => null).Language;

        language.Index = 4;
        Assert.Equal("ja", AppLanguages.Chosen(h.S.Device));
        Assert.True(language.NeedsRestart);
        Assert.Empty(h.Core.Sent); // the app's choice, not a setting of the core

        language.Index = 1; // what it is shown in already
        Assert.Equal("en", AppLanguages.Chosen(h.S.Device));
        Assert.False(language.NeedsRestart);

        language.Index = 0;
        Assert.Null(AppLanguages.Chosen(h.S.Device));
        Assert.False(language.NeedsRestart);

        language.Index = 2;
        language.RestartCommand.Execute(null);
        Assert.Equal(1, h.Platform.Restarts);
    }

    /// <summary>The page is made again while the language waits for the next start: it still says so.</summary>
    [Fact]
    public void Back_to_the_system_needs_a_start_as_well()
    {
        var device = new DevicePreferences(null);
        AppLanguages.Choose(device, "en");
        using var h = new AppHarness(English.Instance, device);
        h.Started();
        var language = h.App.CreateSettings(_ => null).Language;
        Assert.Equal(1, language.Index);
        language.Index = 0;
        Assert.True(language.NeedsRestart);
        Assert.True(h.App.CreateSettings(_ => null).Language.NeedsRestart);
        language.Index = -1; // a menu that is being taken down
        Assert.Null(AppLanguages.Chosen(device));
    }

    [Fact]
    public void The_core_hears_the_language_before_its_first_answer()
    {
        using var h = new AppHarness(English.Instance);
        Assert.Equal(["en"], h.Core.Languages);
        Assert.Equal(0, h.Core.SnapshotCount);
    }

    [Theory]
    [InlineData("de", null)]
    [InlineData("", null)]
    [InlineData("JA", "ja")]
    [InlineData("zh-hant", "zh-Hant")]
    public void A_kept_language_the_app_has_no_words_in_is_the_systems(string kept, string? chosen)
    {
        var device = new DevicePreferences(null);
        device.Set(AppLanguages.PreferenceKey, kept);
        Assert.Equal(chosen, AppLanguages.Chosen(device));
    }

    /// <summary>English on a British PC keeps British dates; Japanese there gets Japan's.</summary>
    [Theory]
    [InlineData("en", "en-GB", "en-GB")]
    [InlineData("en", "de-DE", "en-US")]
    [InlineData("ja", "en-GB", "ja-JP")]
    [InlineData("ja", "ja-JP", "ja-JP")]
    [InlineData("zh-Hant", "zh-HK", "zh-HK")]
    [InlineData("zh-Hant", "zh-CN", "zh-TW")]
    [InlineData("zh-Hans", "zh-SG", "zh-SG")]
    [InlineData("zh-Hans", "zh-TW", "zh-CN")]
    [InlineData("en", "", "en-US")]
    public void Dates_and_numbers_are_the_persons_own_where_that_language_is_spoken(string tag, string region, string expected) =>
        Assert.Equal(expected, AppLanguages.CultureFor(tag, CultureInfo.GetCultureInfo(region)).Name);

    /// <summary>"言語 · Language": who cannot read the language it is in finds the way back.</summary>
    [Theory]
    [InlineData("en-US", "Language")]
    [InlineData("ja", "言語 · Language")]
    [InlineData("zh-Hans", "语言 · Language")]
    [InlineData("zh-Hant", "語言 · Language")]
    public void The_heading_says_language_in_english_too(string language, string heading)
    {
        var path = Contract.PathOf("platforms", "windows", "src", "Jellyfesh.App", "Strings", language, "Resources.resw");
        var words = System.Xml.Linq.XDocument.Load(path).Root!.Elements("data").ToDictionary(d => (string)d.Attribute("name")!, d => (string?)d.Element("value"));
        Assert.Equal(heading, words["Appearance_Language.Text"]);
    }
}
