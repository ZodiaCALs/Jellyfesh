using Jellyfesh.Core;
using Jellyfesh.Formatting;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// v0.1.2: the plugin guide (ADR-0048; docs/ui.md, "Plugin Guide"): its pages and what turns them, that it
/// opens by itself once after the welcome guide, that closing it records it, and what it shows of the
/// installed plugins.
/// </summary>
public sealed class PluginGuideTests
{
    private static PluginInfo Plugin(string id, PluginBadge badge = PluginBadge.Official, PluginKind kind = PluginKind.Source, bool enabled = true) =>
        new(id, id, "1.0.0", "Jellyfesh", badge, false, [], [], enabled, null, "{}", "{}", null, Kind: kind);

    private static SourcesState Sources(ulong version, bool installs, params PluginInfo[] plugins) => new(version, plugins, [], false, CanInstallPlugins: installs);

    [Fact]
    public void Its_pages_turn_and_the_last_one_is_done()
    {
        using var h = new AppHarness(English.Instance).Started();
        var guide = h.App.PluginGuide;
        var (opened, finished) = (0, 0);
        guide.Requested += () => opened++;
        guide.Finished += () => finished++;
        guide.Show();
        Assert.Equal(1, opened);
        Assert.True(guide is { Page: PluginGuidePage.WhatPluginsAre, CanGoBack: false, CanSkip: true, IsLast: false, NextLabel: "Continue", PlaceText: "Page 1 of 5" });

        List<string> titles = [guide.PageTitle];
        while (!guide.IsLast)
        {
            guide.NextCommand.Execute(null);
            titles.Add(guide.PageTitle);
        }

        Assert.Equal(["What Plugins Are", "Add a Source", "Unofficial Plugins", "Turn On, Update and Uninstall", "Install from a File"], titles);
        Assert.True(guide is { CanGoBack: true, CanSkip: false, NextLabel: "Done", PlaceText: "Page 5 of 5" });
        guide.Turn(1); // → on the last page closes nothing
        Assert.Equal((0, 4), (finished, guide.Index));
        guide.BackCommand.Execute(null);
        Assert.Equal(PluginGuidePage.Manage, guide.Page);
        guide.Turn(1);
        guide.NextCommand.Execute(null);
        Assert.Equal(1, finished);
    }

    [Fact]
    public void A_store_build_has_no_page_about_unofficial_plugins_and_nothing_to_install()
    {
        using var h = new AppHarness(English.Instance).Started();
        h.Emit(new CoreEvent.Sources(Sources(2, installs: false)));
        var guide = h.App.PluginGuide;
        guide.Show();
        Assert.Equal([PluginGuidePage.WhatPluginsAre, PluginGuidePage.AddSource, PluginGuidePage.Manage, PluginGuidePage.Install], guide.Pages);
        guide.Turn(3);
        Assert.Equal(("Managing Plugins", "You find all of this in Settings › Sources and Settings › Extensions."), (guide.PageTitle, guide.PageText));
        Assert.False(guide.CanInstall);
    }

    [Fact]
    public void It_opens_by_itself_once_after_the_welcome_guide_and_closing_it_records_it()
    {
        using var h = new AppHarness(English.Instance).Started();
        List<string> shown = [];
        h.App.Welcome.Requested += () => shown.Add("welcome");
        h.App.PluginGuide.Requested += () => shown.Add("plugins");
        Assert.True(h.App.ByItself.Open());
        h.App.Welcome.Closed();
        Assert.True(h.App.ByItself.Open());
        Assert.False(h.App.ByItself.Open()); // its closing is on its way to the core
        Assert.Equal(["welcome", "plugins"], shown);

        h.App.PluginGuide.Closed();
        Assert.True(h.Core.LastSent<CoreCommand.SetSettings>().Settings.PluginGuideSeen);
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { WelcomeSeen = true, PluginGuideSeen = true }));
        var sent = h.Core.Sent.Count;
        h.App.PluginGuide.Show(); // Plugin Guide… in Settings: again, from its first page, and it changes nothing
        Assert.Equal(0, h.App.PluginGuide.Index);
        h.App.PluginGuide.Closed();
        Assert.Equal((3, sent), (shown.Count, h.Core.Sent.Count));

        // Someone who has seen the welcome guide meets this one alone after the update.
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { WelcomeSeen = true }));
        Assert.Equal(OwnDialog.PluginGuide, new ByItself(h.S, automated: false).Next);
    }

    [Fact]
    public void It_lists_what_is_installed_and_what_came_while_it_is_open()
    {
        using var h = new AppHarness(English.Instance).Started();
        h.Emit(new CoreEvent.Sources(Sources(2, true, Plugin("ai", kind: PluginKind.Extension), Plugin("jellyfin"), Plugin("other", PluginBadge.Community, enabled: false))));
        var guide = h.App.PluginGuide;
        guide.Show();
        Assert.Equal(["jellyfin", "other", "ai"], guide.Installed.Select(p => p.Id)); // sources first
        Assert.Empty(guide.Added);
        Assert.Equal([true, false, true], guide.Installed.Select(p => p.CanSwitch)); // an unofficial one follows Allow Unofficial Plugins

        // The switch is Settings' own.
        guide.Installed[0].IsEnabled = false;
        Assert.Equal(new CoreCommand.SetPluginEnabled("jellyfin", false), h.Core.Sent[^1]);

        var changed = new List<string?>();
        guide.PropertyChanged += (_, e) => changed.Add(e.PropertyName);
        h.Emit(new CoreEvent.Sources(Sources(3, true, Plugin("jellyfin"), Plugin("new", PluginBadge.Community))));
        Assert.Equal(["new"], guide.Added.Select(p => p.Id));
        Assert.Contains(nameof(guide.Added), changed);
        guide.Closed();
        Assert.Empty(guide.Installed);
    }

    [Fact]
    public void The_first_word_of_a_line_is_bold_wherever_it_stands()
    {
        Assert.Equal([("Sources", true), (" play music.", false)], Emphasis.Parts("**Sources** play music."));
        Assert.Equal([("Die ", false), ("Quellen", true), (" spielen.", false)], Emphasis.Parts("Die **Quellen** spielen."));
        Assert.Equal([("Plain", false)], Emphasis.Parts("Plain"));
    }
}
