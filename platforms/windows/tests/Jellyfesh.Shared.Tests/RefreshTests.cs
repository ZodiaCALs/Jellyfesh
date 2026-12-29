using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// v0.1.1 (ADR-0044): each page's Refresh (the title bar's button, Ctrl+R and F5), a Shuffle gathering a
/// source's whole list with its notice and Cancel, and Play and Shuffle for a source's liked songs.
/// </summary>
public class RefreshTests
{
    private static PluginInfo Plugin(string id = "org.sub", bool remote = false) =>
        new(id, "Sub", "1.0.0", "Someone", PluginBadge.Official, false, ["search", "browse", "library"],
            [AuthMethod.PasswordExchange], true, "ana", "{}", "{}", null, remote, null, Searchable: true);

    private static AppHarness Harness(params PluginInfo[] plugins)
    {
        var h = new AppHarness(English.Instance);
        h.Core.State = CoreSnapshot.Initial with { Sources = new SourcesState(1, plugins, [], false) };
        return h.Started();
    }

    private static SourceItem Song(string id, string source = "org.sub") =>
        new(source, ItemKind.Track, id, "Song " + id, "Band", null, 200_000, null, true, null,
            new TrackRef.Source(new SourceTrack(source, id, "Song " + id, "Band", null, 200_000, null, null)), []);

    /// <summary>Runs the page's Refresh: the command it sent, and its id.</summary>
    private static (RefreshPage Page, ulong Id) Refreshed(AppHarness h, PageViewModel page)
    {
        var before = h.Core.Sent.Count;
        page.Refresh();
        var sent = Assert.IsType<CoreCommand.Refresh>(h.Core.Sent[before]);
        return (sent.Page, (ulong)before + 1);
    }

    [Fact]
    public void A_library_page_refreshes_until_the_core_says_it_ended()
    {
        using var h = Harness();
        var page = h.App.CreateSongs();
        page.Activate();
        Assert.True(page.CanRefresh);

        var (target, id) = Refreshed(h, page);
        Assert.Equal(new RefreshPage.Songs(), target);
        Assert.True(page.IsRefreshing);

        // A second press while it runs sends nothing.
        var count = h.Core.Sent.Count(c => c is CoreCommand.Refresh);
        page.Refresh();
        Assert.Equal(count, h.Core.Sent.Count(c => c is CoreCommand.Refresh));

        h.Emit(new CoreEvent.Refreshed(id, null));
        Assert.False(page.IsRefreshing);
        Assert.Empty(h.App.Notifications.Items);
        page.Deactivate();
    }

    [Fact]
    public void A_part_that_could_not_be_reloaded_says_why()
    {
        using var h = Harness();
        var page = h.App.CreateFavorites();
        page.Activate();
        var (target, id) = Refreshed(h, page);
        Assert.Equal(new RefreshPage.Favourites(), target);

        h.Emit(new CoreEvent.Refreshed(id, "Sub did not answer."));
        Assert.False(page.IsRefreshing);
        Assert.Equal("Sub did not answer.", h.App.Notifications.Items.Single().Message);
        page.Deactivate();
    }

    [Fact]
    public void Each_page_asks_for_its_own_refresh()
    {
        using var h = Harness(Plugin());
        Assert.Equal(new RefreshPage.Home(false), Refreshed(h, h.App.CreateHome()).Page);
        Assert.Equal(new RefreshPage.ForYou(), Refreshed(h, h.App.CreateForYou()).Page);
        Assert.Equal(new RefreshPage.Albums(), Refreshed(h, h.App.CreateAlbums()).Page);
        Assert.Equal(new RefreshPage.Artists(), Refreshed(h, h.App.CreateArtists()).Page);
        Assert.Equal(new RefreshPage.Playlists(), Refreshed(h, h.App.CreatePlaylists()).Page);
        Assert.Equal(new RefreshPage.Discover("org.sub"), Refreshed(h, h.App.CreateDiscover("org.sub", "Sub")).Page);
        Assert.Equal(new RefreshPage.Source("org.sub", null, null), Refreshed(h, h.App.CreateSourceBrowse(new SourceTarget("org.sub", null, "Sub", null))).Page);

        // Downloads, and Search with no words, have nothing to reload.
        Assert.False(h.App.CreateDownloads().CanRefresh);
        Assert.False(h.App.Search.CanRefresh);
    }

    [Fact]
    public void A_source_pages_refresh_replaces_its_rows_and_a_failed_one_keeps_them()
    {
        using var h = Harness(Plugin());
        var page = h.App.CreateSourceBrowse(new SourceTarget("org.sub", "pl1", "Mix", ItemKind.Playlist));
        page.Activate();
        var first = h.Core.LastSentId<CoreCommand.Browse>();
        h.Emit(new CoreEvent.BrowsePage(new BrowseUpdate(first, "org.sub", "pl1", [Song("1"), Song("2")], 1, null)));
        Assert.Equal(2, page.Tracks.Count());

        var (target, refresh) = Refreshed(h, page);
        Assert.Equal(new RefreshPage.Source("org.sub", "pl1", ItemKind.Playlist), target);
        Assert.Equal(2, page.Tracks.Count()); // the rows stay until the page comes
        h.Emit(new CoreEvent.BrowsePage(new BrowseUpdate(refresh, "org.sub", "pl1", [Song("9")], null, null)), new CoreEvent.Refreshed(refresh, null));
        Assert.Equal(["Song 9"], page.Tracks.Select(t => t.Title));
        Assert.True(page.IsComplete);
        Assert.False(page.IsRefreshing);

        var (_, failed) = Refreshed(h, page);
        h.Emit(new CoreEvent.BrowsePage(new BrowseUpdate(failed, "org.sub", "pl1", [], null, "offline")), new CoreEvent.Refreshed(failed, "offline"));
        Assert.Equal(["Song 9"], page.Tracks.Select(t => t.Title));
        Assert.Null(page.Error);
        page.Deactivate();
    }

    [Fact]
    public async Task Search_keeps_its_results_until_each_source_answers_the_refresh()
    {
        using var h = Harness(Plugin("org.a"), Plugin("org.b"));
        var page = h.App.Search;
        page.Activate();
        page.Query = "tide";
        await page.SubmitCommand.ExecuteAsync(null);
        var search = h.Core.LastSentId<CoreCommand.Search>();
        h.Emit(
            new CoreEvent.SearchResults(new SearchUpdate(search, "tide", "org.a", [Song("1", "org.a")], null, false)),
            new CoreEvent.SearchResults(new SearchUpdate(search, "tide", "org.b", [Song("2", "org.b")], null, true)));
        Assert.True(page.CanRefresh);

        var (target, refresh) = Refreshed(h, page);
        Assert.Equal(new RefreshPage.Search("tide", new SearchScope.All()), target);
        Assert.Equal(["org.a", "org.b"], page.OnlineGroups.Select(g => g.Source));
        h.Emit(
            new CoreEvent.SearchResults(new SearchUpdate(refresh, "tide", "org.a", [Song("3", "org.a")], null, true)),
            new CoreEvent.Refreshed(refresh, null));

        // org.b did not answer again: its section goes at the end.
        Assert.Equal(["org.a"], page.OnlineGroups.Select(g => g.Source));
        Assert.Equal(["Song 3"], page.OnlineGroups.Single().Tracks.Select(t => t.Title));
        Assert.False(page.IsRefreshing);
        page.Deactivate();
    }

    [Fact]
    public void The_notice_says_how_far_a_shuffle_got_and_cancel_stops_it()
    {
        using var h = Harness();
        var gathering = h.App.Gathering;
        h.Emit(new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(7, 200, null, 5_000, false, false)));
        Assert.True(gathering.IsShown);
        Assert.Equal("Loading Songs… 200", gathering.Text);
        h.Emit(new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(7, 1_200, 9_000, 5_000, false, false)));
        Assert.Equal("Loading Songs… 1,200 of 5,000", gathering.Text);

        gathering.CancelCommand.Execute(null);
        Assert.Equal(new CoreCommand.CancelCollectionLoading(7), h.Core.Sent[^1]);
        Assert.False(gathering.IsShown);
    }

    [Fact]
    public void A_list_whose_service_is_busy_says_so_under_the_count_and_goes_on()
    {
        using var h = Harness();
        var list = h.App.Gathering;
        h.Emit(new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(36, 340, 1_200, 10_000, false, false, new ListNotice.Busy("NetEase"))));
        Assert.True(list is { IsShown: true, IsLoading: true });
        Assert.Equal(("Loading Songs… 340 of 1,200", "NetEase is busy. The rest will load by itself."), (list.Text, list.Detail));
        Assert.Equal(list.Detail, list.Spoken);

        // The next count is no news to a screen reader; that it goes on is.
        h.Emit(new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(36, 400, 1_200, 10_000, false, false, new ListNotice.Busy("NetEase"))));
        Assert.Equal("NetEase is busy. The rest will load by itself.", list.Spoken);
        h.Emit(new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(36, 600, 1_200, 10_000, false, false)));
        Assert.Equal((string.Empty, "Loading Songs…"), (list.Detail, list.Spoken));

        // Another list replaces it, with nothing yet: only what it waits for. The first one's end changes nothing.
        h.Emit(
            new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(37, 0, null, 10_000, false, false, new ListNotice.Unreachable("Home Server"))),
            new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(36, 1_200, 1_200, 10_000, true, false)));
        Assert.Equal(("Home Server can’t be reached. The rest will load by itself.", string.Empty), (list.Text, list.Detail));
        list.CancelCommand.Execute(null);
        Assert.Equal(new CoreCommand.CancelCollectionLoading(37), h.Core.Sent[^1]);
        Assert.False(list.IsShown);
        Assert.Empty(h.App.Notifications.Items);
    }

    [Fact]
    public void A_list_that_ended_early_offers_the_rest_although_it_was_never_shown_to_load()
    {
        using var h = Harness();
        var list = h.App.Gathering;
        h.Emit(new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(38, 100, 420, 10_000, true, false, new ListNotice.Failed("NetEase", "you need to log in"))));
        Assert.True(list is { IsShown: true, IsLoading: false });
        Assert.Equal(("100 of 420 songs are in the queue.", "NetEase: you need to log in"), (list.Text, list.Detail));
        Assert.Equal("100 of 420 songs are in the queue. NetEase: you need to log in", list.Spoken);

        // Load the Rest asks once; the core answers for the same request.
        list.LoadRestCommand.Execute(null);
        list.LoadRestCommand.Execute(null);
        Assert.Equal([new CoreCommand.Refresh(new RefreshPage.Songs())], h.Core.Sent);
        Assert.True(list is { IsShown: true, IsLoading: true, Detail: "" });
        h.Emit(new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(38, 100, 420, 10_000, false, false)));
        Assert.Equal("Loading Songs… 100 of 420", list.Text);
        h.Emit(new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(38, 420, 420, 10_000, true, false)));
        Assert.False(list.IsShown);

        // Busy to the end: the rest comes with the next song, and closing the notice changes nothing.
        h.Emit(new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(39, 1, null, 10_000, true, false, new ListNotice.Busy("NetEase"))));
        Assert.Equal(("1 song is in the queue.", "The rest will load when the next song starts."), (list.Text, list.Detail));
        list.CloseCommand.Execute(null);
        Assert.False(list.IsShown);
        Assert.Single(h.Core.Sent);
        Assert.Empty(h.App.Notifications.Items); // never a message titled Playback Problem
    }

    [Fact]
    public void A_list_longer_than_a_shuffle_takes_says_how_many_play()
    {
        using var h = Harness();
        h.Emit(
            new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(8, 4_800, null, 5_000, false, false)),
            new CoreEvent.CollectionLoading(new CollectionLoadingUpdate(8, 5_000, null, 5_000, true, true)));
        Assert.False(h.App.Gathering.IsShown);
        Assert.Equal("Shuffling the first 5,000 songs.", h.App.Notifications.Items.Single().Message);
    }

    [Fact]
    public void A_sources_liked_songs_play_and_shuffle_whole_unless_it_plays_elsewhere()
    {
        var songs = new SourceLibraryList(SourceLibraryPart.LikedSongs, [new SourceLibraryEntry(Song("1"), false, true)], null, null, 1_000, false, null);
        Assert.True(SourceLibrarySections.PlaysWhole(songs, remote: false));
        Assert.False(SourceLibrarySections.PlaysWhole(songs, remote: true));
        Assert.False(SourceLibrarySections.PlaysWhole(songs with { Entries = [] }, remote: false));
        Assert.False(SourceLibrarySections.PlaysWhole(songs with { Part = SourceLibraryPart.Playlists }, remote: false));

        using var h = Harness(Plugin());
        var page = h.App.CreateFavorites();
        page.Activate();
        h.Emit(new CoreEvent.SourceLibrary(new SourceLibraryState(3, [new SourceLibrary("org.sub", "Sub", null, [songs])])));
        var list = page.Sources.Sections.Single().Lists.Single();
        Assert.True(list.PlaysWhole);
        list.ShuffleAllCommand.Execute(null);
        Assert.Equal(new CoreCommand.PlayCollection(new Collection.LikedSongs("org.sub"), 0, true), h.Core.Sent[^1]);
        list.PlayAllCommand.Execute(null);
        Assert.Equal(new CoreCommand.PlayCollection(new Collection.LikedSongs("org.sub"), 0, false), h.Core.Sent[^1]);
        page.Deactivate();
    }
}
