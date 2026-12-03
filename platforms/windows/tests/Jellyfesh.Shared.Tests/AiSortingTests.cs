using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>AI Sorting (ADR-0030; docs/ui.md "AI Sorting"): the Sort sheet's steps and the groups' words.</summary>
public class AiSortingTests
{
    private static readonly Collection Playlist = new Collection.Playlist(5);

    private static AiSortingState State(AiSortingNeed moodNeed, TextModelStatus model, Grouping? grouping = null, ulong version = 2) => new(
        version, true, "org.jellyfesh.ai-sorting", "Granite Multilingual on this device",
        [new(GroupBy.Language, new AiSortingNeed.Nothing()), new(GroupBy.Singer, new AiSortingNeed.Nothing()), new(GroupBy.Style, new AiSortingNeed.Nothing()), new(GroupBy.Mood, moodNeed)],
        [new("granite", "Granite Multilingual", 70_000_000, model)],
        grouping);

    private static SongGroup Group(string key, int songs, GroupBasis basis = GroupBasis.Tag) =>
        new(key, null, Enumerable.Range(0, songs).Select(i => new GroupedSong((uint)i, new TrackRef.Library(i), i, basis, 0.9f)).ToArray());

    [Fact]
    public void Groups_are_worded_in_the_apps_words()
    {
        var l = English.Instance;
        Assert.Equal("Cantonese", GroupWords.Name(GroupBy.Language, Group("yue", 1), l));
        Assert.Equal("Instrumental", GroupWords.Name(GroupBy.Language, Group("zxx", 1), l));
        Assert.Equal("Unknown Language", GroupWords.Name(GroupBy.Language, Group("und", 1), l));
        Assert.Equal("Unknown Singer", GroupWords.Name(GroupBy.Singer, Group("", 1), l));
        Assert.Equal("Band", GroupWords.Name(GroupBy.Singer, new SongGroup("band", "Band", []), l));
        Assert.Equal("R&B & Soul", GroupWords.Name(GroupBy.Style, Group("rnb", 1), l));
        Assert.Equal("Easy Listening", GroupWords.Name(GroupBy.Style, Group("easy-listening", 1), l));
        Assert.Equal("City Pop", GroupWords.Name(GroupBy.Style, new SongGroup("tag:city-pop", "City Pop", []), l));
        Assert.Equal("Unknown Style", GroupWords.Name(GroupBy.Style, Group("und", 1), l));
        Assert.Equal(["Calm", "Upbeat", "Sad", "Romantic", "Unclear", "Instrumental", "No Lyrics"],
            new[] { "calm", "upbeat", "sad", "romantic", "unclear", "zxx", "no-lyrics" }.Select(k => GroupWords.Name(GroupBy.Mood, Group(k, 1), l)));
    }

    [Fact]
    public void The_sort_sheet_downloads_the_model_first_then_groups_and_offers_what_to_do()
    {
        using var h = new AppHarness(English.Instance).Started();
        var model = new AiSortingNeed.Model("granite", "Granite Multilingual", 70_000_000);
        h.Emit(new CoreEvent.AiSorting(State(model, new TextModelStatus.NotDownloaded(), version: 1)));
        using var sheet = new SortSheetViewModel(h.App.Services, Playlist, "Road Trip");
        Assert.Equal("Sort “Road Trip”", sheet.Title);

        // Mood needs the text model: its download comes first.
        sheet.Choose(GroupBy.Mood);
        Assert.True(sheet.ShowsDownload);
        Assert.StartsWith("Download the Granite Multilingual text model (", sheet.StepText);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.GroupSongs);
        sheet.Download();
        Assert.Equal(new CoreCommand.DownloadTextModel("granite"), h.Core.Sent[^1]);
        h.Emit(new CoreEvent.AiSorting(State(model, new TextModelStatus.Downloading(0.35f))));
        Assert.Equal(("Downloading Granite Multilingual… 35%", true), (sheet.StepText, sheet.IsDownloading));

        // Ready: the grouping starts by itself.
        h.Emit(new CoreEvent.AiSorting(State(new AiSortingNeed.Nothing(), new TextModelStatus.Ready(), version: 3)));
        Assert.Equal(new CoreCommand.GroupSongs(Playlist, GroupBy.Mood), h.Core.Sent[^1]);

        var running = new Grouping(1, Playlist, GroupBy.Mood, new GroupingState.Running(0.42f), true, true, [Group("calm", 2, GroupBasis.Model)]);
        h.Emit(new CoreEvent.AiSorting(State(new AiSortingNeed.Nothing(), new TextModelStatus.Ready(), running, 4)));
        Assert.Equal(("Sorting… 42%", true), (sheet.StepText, sheet.IsRunning));
        Assert.Equal(["Calm · 2 songs · Guessed"], sheet.GroupLines);
        sheet.Cancel();
        Assert.IsType<CoreCommand.CancelGrouping>(h.Core.Sent[^1]);

        // Closing the sheet while it runs cancels the grouping too (a finished one is left alone).
        using (var other = new SortSheetViewModel(h.App.Services, Playlist, "Road Trip"))
        {
            other.Choose(GroupBy.Mood);
            h.Emit(new CoreEvent.AiSorting(State(new AiSortingNeed.Nothing(), new TextModelStatus.Ready(), running, 4)));
            var sent = h.Core.Sent.Count;
            other.Close();
            Assert.IsType<CoreCommand.CancelGrouping>(Assert.Single(h.Core.Sent.Skip(sent)));
        }

        var done = running with { State = new GroupingState.Done(), Groups = [Group("calm", 2), Group("upbeat", 1)] };
        h.Emit(new CoreEvent.AiSorting(State(new AiSortingNeed.Nothing(), new TextModelStatus.Ready(), done, 5)));
        Assert.True(sheet.IsDone && sheet.CanSortPlaylist && sheet.CanMakePlaylists);
        sheet.SortPlaylist();
        Assert.Equal(new CoreCommand.SortPlaylistByGroups(5), h.Core.Sent[^1]);
        sheet.MakePlaylists();
        var made = Assert.IsType<CoreCommand.MakeGroupPlaylists>(h.Core.Sent[^1]);
        Assert.Equal([new GroupName("calm", "Road Trip – Calm"), new GroupName("upbeat", "Road Trip – Upbeat")], made.Names);
    }

    [Fact]
    public void A_facet_that_needs_pro_asks_for_it_and_a_failure_says_why()
    {
        using var h = new AppHarness(English.Instance).Started();
        h.Emit(new CoreEvent.AiSorting(State(new AiSortingNeed.Pro(), new TextModelStatus.Ready(), version: 1)));
        using var sheet = new SortSheetViewModel(h.App.Services, new Collection.Source("org.qq", "p1", ItemKind.Playlist), "Mix");
        var asked = 0;
        sheet.ProNeeded += () => asked++;
        sheet.Choose(GroupBy.Mood);
        Assert.Equal(1, asked);

        sheet.Choose(GroupBy.Language);
        var failed = new Grouping(2, new Collection.Source("org.qq", "p1", ItemKind.Playlist), GroupBy.Language, new GroupingState.Failed("the plugin stopped"), false, true, []);
        h.Emit(new CoreEvent.AiSorting(State(new AiSortingNeed.Pro(), new TextModelStatus.Ready(), failed, 2)));
        Assert.Equal(("Couldn’t sort: the plugin stopped", true), (sheet.StepText, sheet.HasFailed));
        Assert.False(sheet.CanSortPlaylist); // a source playlist is never sorted in place
    }
}
