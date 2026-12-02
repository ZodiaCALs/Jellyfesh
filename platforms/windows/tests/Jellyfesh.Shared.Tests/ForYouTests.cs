using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>Core B (ADR-0031; docs/ui.md v0.0.10, "For You" and "CSV playlists").</summary>
public class ForYouTests
{
    private const long Now = 1_800_000_000_000;

    private static SourceItem Album(string source, string id) =>
        new(source, ItemKind.Album, id, "Album " + id, "Band", null, null, null, true, null, null, []);

    private static SourceItem Song(string source, string id) =>
        new(source, ItemKind.Track, id, "Song " + id, "Band", null, 180_000, null, true, null,
            new TrackRef.Source(new SourceTrack(source, id, "Song " + id, "Band", null, 180_000, null, null)), []);

    [Fact]
    public void For_you_shows_each_sources_shelf_then_because_you_played()
    {
        using var h = new AppHarness(English.Instance).Started();
        var page = h.App.CreateForYou();
        page.Activate();
        h.Ui.RunAll();
        Assert.Contains(new CoreCommand.RefreshForYou(null), h.Core.Sent); // when it appears

        h.Emit(new CoreEvent.ForYou(new ForYouSnapshot(1, [
            new ForYouSource("org.qq", "QQ Music", "QQ Music", [Album("org.qq", "a1"), Song("org.qq", "s1")], Now - 5 * 60_000, false, null),
            new ForYouSource("org.netease", "NetEase Cloud Music", null, [], null, true, null),
            new ForYouSource("org.spotify", "Spotify", null, [], null, false, "Spotify did not answer."),
            new ForYouSource("org.quiet", "Quiet", null, [], null, false, null),
        ], [new BecauseYouPlayed("Band", [Song("org.qq", "s2")])], false, Now)));
        var shelves = page.ForYou.Shelves;
        Assert.Equal(["QQ Music", "NetEase Cloud Music", "Spotify", "Because You Played Band"], shelves.Select(s => s.Title));
        Assert.Equal("Content from QQ Music", shelves[0].Attribution);
        Assert.True(shelves[0].HasItems && shelves[0].HasUpdated);
        Assert.Equal(2, shelves[0].Shelf.Items.Count);
        Assert.True(shelves[1].IsPlaceholder); // loading with nothing yet
        Assert.True(shelves[2].HasError);
        page.ForYou.TryAgain(shelves[2]);
        Assert.Equal(new CoreCommand.RefreshForYou("org.spotify"), h.Core.Sent[^1]);
        Assert.False(page.ForYou.IsEmpty);

        // A song plays with the shelf's songs after it.
        page.ForYou.Open(shelves[0], shelves[0].Shelf.Items[1]);
        Assert.IsType<CoreCommand.PlayTracks>(h.Core.Sent[^1]);

        // An older answer is ignored; Because You Played being made with none yet: two placeholders.
        h.Emit(new CoreEvent.ForYou(new ForYouSnapshot(0, [], [], false, null)));
        Assert.Equal(4, shelves.Count);
        h.Emit(new CoreEvent.ForYou(new ForYouSnapshot(2, [], [], true, null)));
        Assert.Equal(2, shelves.Count);
        Assert.All(shelves, s => Assert.True(s.IsPlaceholder));

        // Nothing anywhere and nothing loading: "Nothing for You Yet".
        h.Emit(new CoreEvent.ForYou(new ForYouSnapshot(3, [], [], false, null)));
        Assert.True(page.ForYou.IsEmpty);
    }

    [Fact]
    public async Task A_csv_import_reports_its_progress_and_what_it_did_not_find()
    {
        using var h = new AppHarness(English.Instance).Started();
        var playlists = h.App.CreatePlaylists();
        playlists.Activate();
        h.Ui.RunAll();
        PlaylistImportViewModel? sheet = null;
        playlists.ImportStarted += i => sheet = i;
        h.Platform.File = "/music/road-trip.csv";
        await playlists.ImportCommand.ExecuteAsync(null);
        var request = h.Core.LastSentId<CoreCommand.ImportPlaylist>();

        h.Emit(new CoreEvent.PlaylistImport(new PlaylistImportUpdate(request, "Road Trip", 10, 3, 2, true, false, null, [])));
        Assert.NotNull(sheet);
        Assert.Equal(("Road Trip", "Finding Songs… 3 of 10", false), (sheet!.Name, sheet.ProgressText, sheet.IsFinished));
        Assert.Equal(30, sheet.Percent);

        sheet.Cancel();
        Assert.Equal(new CoreCommand.CancelPlaylistImport(request), h.Core.Sent[^1]);

        h.Emit(new CoreEvent.PlaylistImport(new PlaylistImportUpdate(request, "Road Trip", 10, 4, 3, false, true, 42, [new MissingSong("Lantern", "Band"), new MissingSong("Untitled", null)])));
        Assert.True(sheet.IsFinished);
        Assert.Equal("3 of 10 songs found", sheet.ResultText);
        Assert.Equal(["Lantern — Band", "Untitled"], sheet.Missing);
        Assert.Equal(42, sheet.Playlist);

        // Another command's updates are not this sheet's.
        sheet.Apply(new PlaylistImportUpdate(request + 1, "Other", 1, 1, 1, false, true, 7, []));
        Assert.Equal(42, sheet.Playlist);
    }

    [Fact]
    public async Task Export_offers_m3u8_and_csv()
    {
        using var h = new AppHarness(English.Instance).Started();
        var playlist = h.App.CreatePlaylist(new PlaylistSummary(5, "Road Trip", 3, 600_000, 0, null));
        h.Platform.SavePath = null;
        await playlist.ExportCommand.ExecuteAsync(null);
        Assert.Equal([".m3u8", ".csv"], Assert.Single(h.Platform.SaveTypes));
    }
}
