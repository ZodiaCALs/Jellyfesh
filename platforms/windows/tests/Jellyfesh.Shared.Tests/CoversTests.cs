using Jellyfesh.Core;
using Jellyfesh.Services;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>Source pictures come through the core, never fetched by the app (docs/core-api.md, "Covers").</summary>
public class CoversTests
{
    private const string Url = "https://music.example/art/7.jpg";

    private static async Task Poll(Func<bool> done)
    {
        for (var i = 0; i < 200 && !done(); i++)
        {
            await Task.Delay(10, TestContext.Current.CancellationToken);
        }

        Assert.True(done());
    }

    [Theory]
    [InlineData(@"C:\Users\李雷\AppData\Local\Jellyfesh\cache\a.jpg", "file:///C:/Users/李雷/AppData/Local/Jellyfesh/cache/a.jpg")]
    [InlineData(@"D:\Données 1\100%\#1.png", "file:///D:/Données%201/100%25/%231.png")]
    [InlineData(@"\\server\音楽\a.jpg", "file://server/音楽/a.jpg")]
    [InlineData("file:///C:/a.jpg", "file:///C:/a.jpg")]
    public void A_picture_is_found_in_a_folder_of_any_name(string path, string uri)
    {
        // Only what has a meaning in a URI is escaped: WinUI does not read letters back from escaped UTF-8.
        Assert.Equal(uri, FileUris.From(path));
        Assert.True(Uri.TryCreate(uri, UriKind.Absolute, out var read) && read.IsFile && read.OriginalString == uri);
    }

    [Fact]
    public async Task A_cached_picture_is_loaded_at_once_and_asked_for_once()
    {
        var core = new FakeCore { SourceArtworkPath = (url, size) => $"/cache/source-artwork/{size}.jpg" };
        var covers = new ThumbnailService(core);
        Assert.Equal("/cache/source-artwork/256.jpg", await covers.GetSourceAsync(Url, 256, TestContext.Current.CancellationToken));
        Assert.Equal("/cache/source-artwork/256.jpg", await covers.GetSourceAsync(Url, 256, TestContext.Current.CancellationToken));
        Assert.Equal([(Url, 256u)], core.ArtworkRequests);
    }

    [Fact]
    public async Task A_picture_being_fetched_arrives_with_the_artwork_event()
    {
        var core = new FakeCore();
        var covers = new ThumbnailService(core);
        var waiting = covers.GetSourceAsync(Url, 512, TestContext.Current.CancellationToken);
        var second = covers.GetSourceAsync(Url, 512, TestContext.Current.CancellationToken);
        await Poll(() => core.ArtworkRequests.Count == 1);
        Assert.False(waiting.IsCompleted);

        covers.OnArtwork(new ArtworkReady("https://music.example/other.jpg", 512, "/cache/other.jpg"));
        Assert.False(waiting.IsCompleted);
        covers.OnArtwork(new ArtworkReady(Url, 512, "/cache/source-artwork/7-512.jpg"));
        Assert.Equal("/cache/source-artwork/7-512.jpg", await waiting);
        Assert.Equal("/cache/source-artwork/7-512.jpg", await second);
        Assert.Single(core.ArtworkRequests); // both waited for one request
    }

    [Fact]
    public async Task A_picture_that_cannot_be_had_is_not_asked_for_again_for_a_while()
    {
        long now = 0;
        var core = new FakeCore();
        var covers = new ThumbnailService(core, nowMs: () => now);
        var waiting = covers.GetSourceAsync(Url, 128, TestContext.Current.CancellationToken);
        await Poll(() => core.ArtworkRequests.Count == 1);
        covers.OnArtwork(new ArtworkReady(Url, 128, null));
        Assert.Null(await waiting);
        Assert.Null(await covers.GetSourceAsync(Url, 128, TestContext.Current.CancellationToken));
        Assert.Single(core.ArtworkRequests);

        now += (long)ThumbnailService.SourceRetryAfter.TotalMilliseconds;
        _ = covers.GetSourceAsync(Url, 128, TestContext.Current.CancellationToken);
        await Poll(() => core.ArtworkRequests.Count == 2);
    }

    [Fact]
    public async Task A_picture_every_row_has_scrolled_past_is_taken_back_and_asked_for_again_when_a_row_returns()
    {
        var core = new FakeCore();
        var covers = new ThumbnailService(core);
        using var first = new CancellationTokenSource();
        using var second = new CancellationTokenSource();
        var (one, two) = (covers.GetSourceAsync(Url, 64, first.Token), covers.GetSourceAsync(Url, 64, second.Token));
        await Poll(() => core.ArtworkRequests.Count == 1);

        await first.CancelAsync();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => one);
        await Task.Delay(30, TestContext.Current.CancellationToken);
        Assert.Empty(core.ForgottenArtwork); // the other row still shows

        await second.CancelAsync();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => two);
        await Poll(() => core.ForgottenArtwork.Count == 1);
        Assert.Equal((Url, 64u), core.ForgottenArtwork[0]);

        // The core has forgotten it, so a row that shows again asks again, and its event is that row's.
        await Poll(() =>
        {
            _ = covers.GetSourceAsync(Url, 64, TestContext.Current.CancellationToken);
            return core.ArtworkRequests.Count == 2;
        });
        var back = covers.GetSourceAsync(Url, 64, TestContext.Current.CancellationToken);
        covers.OnArtwork(new ArtworkReady(Url, 64, "/cache/source-artwork/7-64.jpg"));
        Assert.Equal("/cache/source-artwork/7-64.jpg", await back);
        Assert.Equal(2, core.ArtworkRequests.Count);
    }

    [Fact]
    public async Task A_picture_that_is_being_fetched_when_its_row_goes_is_there_when_the_row_returns()
    {
        var core = new FakeCore { ArtworkWaits = _ => false };
        var covers = new ThumbnailService(core);
        using var gone = new CancellationTokenSource();
        var waiting = covers.GetSourceAsync(Url, 64, gone.Token);
        await Poll(() => core.ArtworkRequests.Count == 1);
        await gone.CancelAsync();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => waiting);
        await Poll(() => core.ForgottenArtwork.Count == 1);

        covers.OnArtwork(new ArtworkReady(Url, 64, "/cache/source-artwork/7-64.jpg"));
        Assert.Equal("/cache/source-artwork/7-64.jpg", await covers.GetSourceAsync(Url, 64, TestContext.Current.CancellationToken));
        Assert.Single(core.ArtworkRequests);
    }

    [Fact]
    public async Task A_build_without_source_pictures_stops_asking()
    {
        var core = new FakeCore { FailQueriesWith = new CoreQueryException(CoreQueryError.NotAvailable, "not yet") };
        var covers = new ThumbnailService(core);
        Assert.Null(await covers.GetSourceAsync(Url, 64, TestContext.Current.CancellationToken));
        Assert.Null(await covers.GetSourceAsync("https://music.example/art/8.jpg", 64, TestContext.Current.CancellationToken));
        Assert.Equal(1, core.QueryCount);
    }

    [Fact]
    public async Task A_source_row_shows_its_placeholder_until_the_core_has_the_picture()
    {
        using var h = new AppHarness().Started();
        var item = new SourceItem("org.x", ItemKind.Album, "al:1", "Night Swim", "Sample Artist", null, null,
            new ArtworkRef.Url(Url), false, null, null, []);
        var row = new SourceEntryItem(item, h.S.L);
        Assert.Null(row.ArtworkUri); // never the URL itself
        Assert.Equal(Url, row.SourceArtworkUrl);

        row.RequestArtwork(h.S.Thumbnails, 40 * 1.5);
        await Poll(() => h.Core.ArtworkRequests.Count == 1);
        Assert.Equal((Url, 64u), h.Core.ArtworkRequests[0]);
        h.Emit(new CoreEvent.Artwork(new ArtworkReady(Url, 64, "/cache/source-artwork/7-64.jpg")));
        await Poll(() => row.ArtworkUri is not null);
        Assert.Equal(FileUris.From("/cache/source-artwork/7-64.jpg"), row.ArtworkUri);
    }

    [Fact]
    public async Task A_library_item_draws_its_cover_by_hash_before_its_own_picture()
    {
        using var h = new AppHarness().Started();

        // A library song in merged search results that also has a source's copy of a picture.
        var song = new TrackItem(0) { Localizer = h.S.L };
        song.Load(new SourceItem("library", ItemKind.Track, "42", "Lantern", "Sample Artist", "Night Swim", 184_000,
            new ArtworkRef.Url(Url), true, null, new TrackRef.Library(42), [], ArtworkHash: "c0ffee"));
        Assert.Equal("c0ffee", song.ArtworkHash);
        Assert.Null(song.SourceArtworkUrl);
        song.RequestArtwork(h.S.Thumbnails, 40 * 1.5);
        await Poll(() => song.ArtworkUri is not null);
        Assert.Equal(FileUris.From("/cache/c0ffee/64.jpg"), song.ArtworkUri); // as library albums load theirs
        Assert.Empty(h.Core.ArtworkRequests); // the source's copy is not fetched

        // A library album (Discover, For You's Because You Played): the hash before a file picture too.
        var album = new SourceEntryItem(new SourceItem("library", ItemKind.Album, "7", "Night Swim", "Sample Artist", null, null,
            new ArtworkRef.File("/music/Night Swim/cover.jpg"), true, null, null, [], ArtworkHash: "beef"), h.S.L);
        Assert.Null(album.ArtworkUri);
        album.RequestArtwork(h.S.Thumbnails, 160);
        await Poll(() => album.ArtworkUri is not null);
        Assert.Equal(FileUris.From("/cache/beef/256.jpg"), album.ArtworkUri);

        // Without a hash, nothing changes: a source's picture by URL, a file as it is.
        var sourceSong = new TrackItem(1) { Localizer = h.S.L };
        sourceSong.Load(new SourceItem("org.x", ItemKind.Track, "t1", "Lantern", "Sample Artist", null, 184_000,
            new ArtworkRef.Url(Url), true, null, null, []));
        Assert.Null(sourceSong.ArtworkHash);
        Assert.Equal(Url, sourceSong.SourceArtworkUrl);
        var file = new SourceEntryItem(new SourceItem("org.x", ItemKind.Album, "al:2", "Night Swim", null, null, null,
            new ArtworkRef.File("/music/cover.jpg"), false, null, null, []), h.S.L);
        Assert.Equal(FileUris.From("/music/cover.jpg"), file.ArtworkUri);
    }

    [Fact]
    public async Task Now_playing_shows_a_source_picture_from_the_cache_and_hands_its_file_to_the_media_controls()
    {
        using var h = new AppHarness().Started();
        var track = new TrackRef.Source(new SourceTrack("org.x", "t1", "Lantern", "Sample Artist", null, 184_000, Url, null));
        h.Emit(new CoreEvent.NowPlaying(new NowPlayingInfo(3, track, null, "Lantern", "Sample Artist", null, 184_000, new ArtworkRef.Url(Url), null)));
        var player = h.App.Player;
        Assert.Null(player.ArtworkUri);
        Assert.Null(player.ArtworkPath);
        await Poll(() => h.Core.ArtworkRequests.Count == 1);
        Assert.Equal((Url, 1024u), h.Core.ArtworkRequests[0]);

        // The same song again (its decoded format arrives) asks nothing more.
        h.Emit(new CoreEvent.NowPlaying(new NowPlayingInfo(3, track, null, "Lantern", "Sample Artist", null, 184_000, new ArtworkRef.Url(Url), null)));
        h.Emit(new CoreEvent.Artwork(new ArtworkReady(Url, 1024, "/cache/source-artwork/7-1024.jpg")));

        // Tests have no UI thread for the load to resume on: it sets the path, then the URI, on
        // another thread, so wait for both (waiting for the path alone read the URI in between).
        await Poll(() => player.ArtworkPath is not null && player.ArtworkUri is not null);
        Assert.Equal("/cache/source-artwork/7-1024.jpg", player.ArtworkPath);
        Assert.Equal(FileUris.From("/cache/source-artwork/7-1024.jpg"), player.ArtworkUri);
        Assert.Single(h.Core.ArtworkRequests);
    }

    [Fact]
    public async Task The_cover_of_the_song_that_comes_next_is_fetched_while_the_one_before_it_plays()
    {
        using var h = new AppHarness().Started();
        var player = h.App.Player;
        player.NextAfter = TimeSpan.Zero;
        h.Core.TrackRows.Add(new Track(8, "/8.flac", "Tide", "Band", null, null, null, null, null, null, null, 184_000, "flac", "beef"));
        TrackRef first = new TrackRef.Library(7), second = new TrackRef.Library(8);
        NowPlayingInfo Plays(ulong uid, TrackRef track, string cover) => new(uid, track, null, $"Song {uid}", "Band", null, 184_000, new ArtworkRef.File(cover), null);
        h.Emit(new CoreEvent.NowPlaying(Plays(1, first, "/music/a.jpg")));
        h.Emit(new CoreEvent.Queue(new QueueState(1, 2, 0, new QueueItem(1, first), false, RepeatMode.Off, [new QueueItem(2, second)])));
        await Poll(() => player.NextArtworkUri is not null);
        Assert.Equal(FileUris.From("/cache/beef/1024.jpg"), player.NextArtworkUri);
        Assert.Equal(FileUris.From("/music/a.jpg"), player.ArtworkUri);

        // It comes with that picture, which the views have decoded; the media controls get its file.
        h.Emit(new CoreEvent.NowPlaying(Plays(2, second, "/music/b.jpg")));
        Assert.Equal(FileUris.From("/cache/beef/1024.jpg"), player.ArtworkUri);
        Assert.Equal("/music/b.jpg", player.ArtworkPath);

        // And back: the one before has the picture it had.
        h.Emit(new CoreEvent.NowPlaying(Plays(1, first, "/music/a.jpg")));
        Assert.Equal(FileUris.From("/music/a.jpg"), player.ArtworkUri);

        // A song that is over has nothing to fetch for; one that plays again and again neither.
        var asked = h.Core.QueryCount;
        h.Emit(new CoreEvent.Queue(new QueueState(2, 2, 1, new QueueItem(2, second), false, RepeatMode.Off, [])));
        h.Emit(new CoreEvent.Queue(new QueueState(3, 2, 0, new QueueItem(1, first), false, RepeatMode.One, [new QueueItem(2, second)])));
        Assert.Equal(asked, h.Core.QueryCount);
    }

    [Fact]
    public async Task A_picture_a_plugin_serves_goes_through_the_core_like_any_other()
    {
        // Items listed without a picture (Subsonic) carry a jellyfesh-artwork:// reference.
        const string reference = "jellyfesh-artwork://item?plugin=org.jellyfesh.subsonic&kind=album&id=al-1";
        using var h = new AppHarness().Started();
        var item = new SourceItem("org.jellyfesh.subsonic", ItemKind.Album, "al-1", "Night Swim", null, null, null,
            new ArtworkRef.Url(reference), false, null, null, []);
        var row = new SourceEntryItem(item, h.S.L);
        Assert.Null(row.ArtworkUri);
        row.RequestArtwork(h.S.Thumbnails, 128);
        await Poll(() => h.Core.ArtworkRequests.Count == 1);
        Assert.Equal((reference, 128u), h.Core.ArtworkRequests[0]);
        h.Emit(new CoreEvent.Artwork(new ArtworkReady(reference, 128, "/cache/source-artwork/al-1-128.jpg")));
        await Poll(() => row.ArtworkUri is not null);
        Assert.Equal(FileUris.From("/cache/source-artwork/al-1-128.jpg"), row.ArtworkUri);
    }
}
