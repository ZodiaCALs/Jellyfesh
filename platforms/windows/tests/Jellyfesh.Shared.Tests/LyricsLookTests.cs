using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>The lyrics' own look (ADR-0059): what the menu in Now Playing saves, what Settings tries, and where the menu stands.</summary>
public class LyricsLookTests
{
    private static AppSettings Saved(AppHarness h) => Assert.IsType<CoreCommand.SetSettings>(h.Core.Sent.Last()).Settings;

    private static AppSettings Tried(AppHarness h) => Assert.IsType<CoreCommand.TrySettings>(h.Core.Sent.Last()).Settings;

    [Fact]
    public void The_menu_saves_each_change_at_once_and_Settings_tries_it()
    {
        using var h = new AppHarness(English.Instance).Started();
        var (menu, settings) = (h.App.LyricsLook, h.App.CreateSettings(_ => null).LyricsLook);
        menu.Percent = 125;
        Assert.Equal(1.25f, Saved(h).LyricsScale);
        menu.ChooseFont("Georgia");
        Assert.Equal("Georgia", Saved(h).LyricsFont);
        menu.WordByWord = false;
        Assert.False(Saved(h).WordByWord);
        menu.EstimateWords = true;
        Assert.True(Saved(h).WordEstimate);

        settings.WordsRise = false;
        Assert.False(Tried(h).WordRise);
        settings.ChooseFont("serif");
        Assert.Equal("serif", Tried(h).LyricsFont);
    }

    [Fact]
    public void A_weight_and_a_colour_are_Pros_in_the_menu_and_tried_in_Settings()
    {
        using var h = new AppHarness(English.Instance).Started();
        var (menu, settings) = (h.App.LyricsLook, h.App.CreateSettings(_ => null).LyricsLook);
        var sheets = 0;
        h.App.Pro.SheetRequested += () => sheets++;
        var sent = h.Core.Sent.Count;
        var back = new List<string?>();
        menu.PropertyChanged += (_, e) => back.Add(e.PropertyName);
        menu.ChooseWeight(LyricsWeight.Heavy);
        menu.ChooseColour(4);
        Assert.Equal((2, sent), (sheets, h.Core.Sent.Count)); // the sheet opens, and nothing changes
        Assert.Equal([nameof(LyricsLookViewModel.Weight), nameof(LyricsLookViewModel.ColourIndex)], back); // the choices go back to what there is

        settings.ChooseWeight(LyricsWeight.Heavy);
        Assert.Equal(LyricsWeight.Heavy, Tried(h).LyricsWeight);
        settings.ChooseColour(4);
        Assert.Equal(new LyricsHighlight.Custom(0xFF9F0A), Tried(h).LyricsColour);
        Assert.Equal(2, sheets);

        h.Emit(new CoreEvent.Pro(h.Core.State.Pro with { Active = true }));
        Assert.False(menu.NeedsPro);
        menu.ChooseWeight(LyricsWeight.Medium);
        Assert.Equal(LyricsWeight.Medium, Saved(h).LyricsWeight);
        menu.ChooseOwnColour(0x123456);
        Assert.Equal(new LyricsHighlight.Custom(0x123456), Saved(h).LyricsColour);
    }

    [Fact]
    public void It_shows_what_is_drawn_and_resets_all_of_it()
    {
        using var h = new AppHarness(English.Instance).Started();
        var menu = h.App.LyricsLook;
        Assert.False(menu.IsOwn);
        Assert.Equal(("Same as the App", "100%", 0), (menu.FontTitle, menu.PercentText, menu.ColourIndex));

        // A look gives a weight and a colour; the settings a font and a size.
        h.Emit(new CoreEvent.Look(LookState.Default with { LyricsWeight = LyricsWeight.Regular, LyricsHighlight = new LyricsHighlight.Custom(0xABCDEF) }));
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { LyricsFont = "mono", LyricsScale = 0.8f, WordRise = false }));
        Assert.Equal((LyricsWeight.Regular, "Regular", "Monospaced", 80), (menu.Weight, menu.WeightName, menu.FontTitle, menu.Percent));
        Assert.Equal((menu.Colours.Count - 1, 0xABCDEFu, "Custom Colour…"), (menu.ColourIndex, menu.OwnColour, menu.ColourName));
        Assert.True(menu.IsOwn);
        menu.ResetCommand.Execute(null);
        Assert.Equal(AppSettings.Default, Saved(h));
    }

    [Fact]
    public void Line_times_alone_are_told_while_Estimate_the_Words_could_help()
    {
        using var h = new AppHarness(English.Instance).Started();
        var menu = h.App.LyricsLook;
        LyricsState Lyrics(LyricTiming timing, bool estimated = false) => new(4, new LyricDocument(null, timing, 0, [], [], "lrc", null), null, null, estimated);
        h.Emit(new CoreEvent.Lyrics(Lyrics(LyricTiming.Line)));
        Assert.True(menu.ShowsTimesNote);
        h.Emit(new CoreEvent.Lyrics(Lyrics(LyricTiming.Word)));
        Assert.False(menu.ShowsTimesNote);
        h.Emit(new CoreEvent.Lyrics(Lyrics(LyricTiming.Line, estimated: true)));
        Assert.False(menu.ShowsTimesNote);
        h.Emit(new CoreEvent.Lyrics(Lyrics(LyricTiming.Line)));
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { WordByWord = false }));
        Assert.False(menu.ShowsTimesNote); // the words do not light one by one at all
    }

    [Fact]
    public void The_list_has_the_presets_and_then_the_fonts_of_this_PC()
    {
        using var h = new AppHarness(English.Instance).Started();
        var menu = h.App.LyricsLook;
        var all = menu.Fonts(["Georgia", "Yu Gothic"], string.Empty);
        Assert.Equal(["Same as the App", "System", "Rounded", "Serif", "Monospaced", "Fonts on This Device", "Georgia", "Yu Gothic"], all.Select(f => f.Title));
        Assert.Equal([5], all.Select((f, i) => (f, i)).Where(x => x.f.IsHeading).Select(x => x.i));
        Assert.Equal(string.Empty, all[0].Value);
        Assert.Equal(["Fonts on This Device", "Georgia"], menu.Fonts(["Georgia", "Yu Gothic"], "geor").Select(f => f.Title));
        Assert.Equal(["Serif"], menu.Fonts(["Georgia"], "serif").Select(f => f.Title));
        Assert.Empty(menu.Fonts(["Georgia"], "zzz"));
    }

    [Fact]
    public void The_menu_leaves_the_lyrics_in_sight()
    {
        // The stage: over the artwork, before the lyrics.
        Assert.Equal(new LyricsLookPlace(160, 70, 320, 680, false), LyricsLookPlace.For(1280, 70, 750, 1252, 500));

        // Lyrics across the window: under the button, over the ends of their lines.
        Assert.Equal(new LyricsLookPlace(932, 70, 320, 680, false), LyricsLookPlace.For(1280, 70, 750, 1252, 64));

        // The Artwork layout: the line being sung stays clear at the foot.
        Assert.Equal(new LyricsLookPlace(932, 70, 320, 560, false), LyricsLookPlace.For(1280, 70, 750, 1252, null));

        // A narrow window: a sheet on the dock, under half of the room.
        var low = LyricsLookPlace.For(400, 90, 560, 380, 24);
        Assert.Equal(new LyricsLookPlace(16, 560, 368, 216, true), low);
        Assert.Equal(420, LyricsLookPlace.For(600, 90, 560, 580, 24).Width);
    }
}
