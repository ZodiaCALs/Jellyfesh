using Jellyfesh.Core;
using Jellyfesh.Settings;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// Trying looks (ADR-0046): Settings › Appearance and Customize's settings try a look on the whole app,
/// the bar keeps or undoes it (Keep opens the Pro sheet for a Pro look while Pro is off), and leaving the
/// page undoes what was not kept. The core holds the trial; the page sends tries and shows its slice.
/// </summary>
public class TrialTests
{
    private const string CustomizeId = "org.jellyfesh.customize";

    private const string Schema = """
        { "type": "object", "properties": {
          "corners": { "type": "number", "title": "Corners", "minimum": 0, "maximum": 2, "multipleOf": 0.05, "default": 1 },
          "density": { "type": "string", "title": "Density", "default": "standard",
            "oneOf": [ { "const": "compact", "title": "Compact" }, { "const": "standard", "title": "Standard" } ] } } }
        """;

    private const string Stored = """{"corners":1,"density":"standard"}""";

    private static PluginInfo Customize() =>
        new(CustomizeId, "Customize", "0.1.1", "Jellyfesh", PluginBadge.Official, false, ["appearance"], [], true, null,
            Schema, Stored, null, Kind: PluginKind.Extension, RequiresPro: true);

    private static PluginInfo Source() =>
        new("org.sub", "Navidrome", "1.0.0", "Someone", PluginBadge.Official, false, ["search"], [AuthMethod.PasswordExchange], true, null,
            Schema, Stored, null);

    private static TrialState Tried(ulong version, string? plugin = null, string? json = null, bool needsPro = false) =>
        new(version, true, [plugin is null ? TrialChange.Theme : TrialChange.Plugin], plugin, json, needsPro, false);

    [Fact]
    public void The_bars_rules_follow_the_slice()
    {
        Assert.Null(TrialRules.Note(TrialState.None));
        Assert.Equal(TrialNote.KeepOrUndo, TrialRules.Note(Tried(1)));
        Assert.Equal(TrialNote.NeedsPro, TrialRules.Note(Tried(1, needsPro: true)));
        Assert.Equal(TrialKeep.Save, TrialRules.Keep(Tried(1)));
        Assert.Equal(TrialKeep.ProSheet, TrialRules.Keep(Tried(1, needsPro: true)));
        Assert.True(TrialRules.TriesSettings(Customize()));
        Assert.False(TrialRules.TriesSettings(Source()));
        Assert.Equal(Stored, TrialRules.ShownSettings(Tried(1), CustomizeId, Stored));
        Assert.Equal("{}", TrialRules.ShownSettings(Tried(1, CustomizeId, "{}"), CustomizeId, Stored));
        Assert.Equal(Stored, TrialRules.ShownSettings(Tried(1, CustomizeId, "{}") with { Active = false }, CustomizeId, Stored));
    }

    [Fact]
    public void Appearance_tries_its_looks_and_the_bar_keeps_or_undoes_them()
    {
        using var h = new AppHarness(English.Instance).Started();
        var page = h.App.CreateSettings(_ => null);
        page.Activate();
        var sheets = 0;
        h.App.Pro.SheetRequested += () => sheets++;
        Assert.False(page.Trial.IsActive);
        page.Trial.Leave();
        Assert.Empty(h.Core.Sent); // nothing tried, nothing to undo

        page.AppearanceIndex = 2;
        Assert.Equal(AppearancePreference.Dark, h.Core.LastSent<CoreCommand.TrySettings>().Settings.Appearance);
        page.ShowRomanization = !page.ShowRomanization;
        Assert.IsType<CoreCommand.TrySettings>(h.Core.Sent[^1]);
        Assert.True(page.LyricsGradual); // Gradual Change (ADR-0051), on by default
        page.LyricsGradual = false;
        Assert.False(h.Core.LastSent<CoreCommand.TrySettings>().Settings.LyricsGradual);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings);

        h.Emit(new CoreEvent.Trial(Tried(1)));
        Assert.True(page.Trial.IsActive);
        Assert.Equal("Trying a new look.", page.Trial.Title);
        Assert.Equal("Keep it, or Undo to go back.", page.Trial.Note);
        page.Trial.KeepCommand.Execute(null);
        Assert.IsType<CoreCommand.KeepTrial>(h.Core.Sent[^1]);
        Assert.Equal(0, sheets); // a free look is kept without the Pro sheet

        // Leaving the page or its section undoes what was not kept.
        page.Trial.Leave();
        Assert.IsType<CoreCommand.UndoTrial>(h.Core.Sent[^1]);
        h.Emit(new CoreEvent.Trial(TrialState.None with { Version = 2 }));
        Assert.False(page.Trial.IsActive);
        h.Emit(new CoreEvent.Trial(Tried(1))); // an older slice than the one shown
        Assert.False(page.Trial.IsActive);

        // What is not a look is saved at once.
        page.ReduceEffects = true;
        Assert.True(h.Core.LastSent<CoreCommand.SetSettings>().Settings.ReduceEffects);
        page.DesktopLyrics = true;
        Assert.True(h.Core.LastSent<CoreCommand.SetSettings>().Settings.DesktopLyrics);
    }

    [Fact]
    public void Customizes_settings_are_tried_as_they_change_and_its_form_follows_the_trial()
    {
        using var h = new AppHarness();
        h.Core.State = CoreSnapshot.Initial with { Sources = new SourcesState(1, [Source(), Customize()], [], false) };
        h.Started();
        var page = h.App.CreateSettings(_ => null);
        page.Activate();
        var customize = page.Extensions.Single().Plugin;
        Assert.True(customize.TriesSettings);
        Assert.False(customize.SavesSettings); // no Save: every change is tried

        // A slider tries each value as it moves; the same settings are not tried twice.
        var corners = customize.Form!.Fields.Single(f => f.Name == "corners");
        corners.Value = 1.5;
        Assert.Equal(new CoreCommand.TryPluginSettings(CustomizeId, """{"corners":1.5,"density":"standard"}"""), h.Core.Sent[^1]);
        var sent = h.Core.Sent.Count;
        corners.Value = 1.5;
        Assert.Equal(sent, h.Core.Sent.Count);

        // The core echoing the form's own change does not build it again.
        var form = customize.Form;
        h.Emit(new CoreEvent.Trial(Tried(1, CustomizeId, """{"corners":1.5,"density":"standard"}""", needsPro: true)));
        Assert.Same(form, customize.Form);
        Assert.Equal("Trial_NeedsPro", page.Trial.Note);

        // Undo: the stored settings show again.
        page.Trial.UndoCommand.Execute(null);
        Assert.IsType<CoreCommand.UndoTrial>(h.Core.Sent[^1]);
        h.Emit(new CoreEvent.Trial(TrialState.None with { Version = 2 }));
        Assert.Equal(1, customize.Form!.Fields.Single(f => f.Name == "corners").Value);

        // Reset to Defaults is tried too, and the form shows what the trial holds.
        page.Extensions.Single().ResetToDefaultsCommand.Execute(null);
        Assert.Equal(new CoreCommand.TryPluginSettings(CustomizeId, "{}"), h.Core.Sent[^1]);
        h.Emit(new CoreEvent.Trial(Tried(3, CustomizeId, """{"corners":0.5,"density":"compact"}""")));
        Assert.Equal("compact", customize.Form!.Fields.Single(f => f.Name == "density").Choice);
        Assert.Equal(0.5, customize.Form!.Fields.Single(f => f.Name == "corners").Value);

        // A source's settings are still saved with Save, and only then.
        var source = page.Plugins.Single();
        Assert.True(source.SavesSettings);
        sent = h.Core.Sent.Count;
        source.Form!.Fields.Single(f => f.Name == "corners").Value = 0.5;
        Assert.Equal(sent, h.Core.Sent.Count);
        source.SaveSettingsCommand.Execute(null);
        Assert.Equal(new CoreCommand.SetPluginSettings("org.sub", """{"corners":0.5,"density":"standard"}"""), h.Core.Sent[^1]);
    }

    [Fact]
    public void The_hub_keeps_the_newest_trial()
    {
        using var h = new AppHarness().Started();
        h.Emit(new CoreEvent.Trial(Tried(2, CustomizeId, "{}")), new CoreEvent.Trial(Tried(1)));
        Assert.Equal(2ul, h.S.Hub.State.Trial.Version);
        Assert.Equal(CustomizeId, h.S.Hub.State.Trial.Plugin);
        h.Emit(new CoreEvent.Trial(TrialState.None with { Version = 3 }));
        Assert.False(h.S.Hub.State.Trial.Active);
    }
}
