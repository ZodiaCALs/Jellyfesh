using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>The song menu's rules (docs/ui.md, "Song menu", "Rows and cards"; SongMenuState), in every list.</summary>
public class SongMenuTests
{
    [Fact]
    public void A_song_row_offers_the_whole_menu()
    {
        var song = Row(new SourceItem("org.jellyfin", ItemKind.Track, "s1", "Lantern", "Band", "Night Swim", 180_000, null, true, null,
            new TrackRef.Source(new SourceTrack("org.jellyfin", "s1", "Lantern", "Band", "Night Swim", 180_000, null, null, "ar1", "al1")), [],
            Link: "https://music.example.com/song/s1", ArtistId: "ar1", AlbumId: "al1"));
        var menu = SongMenuState.For(song, Sources(), SongMenuOptions.Default, lyricsOffered: true);
        Assert.True(menu.QueueActions && menu.CanPlay && menu.AddToPlaylist && menu.CanAddToPlaylist);
        Assert.True(menu.Favourite && menu.CanFavourite && !menu.IsFavourite);
        Assert.True(menu.Download); // its source allows downloads (ADR-0025)
        Assert.True(menu.GoToAlbum && menu.GoToArtist && menu.OpenInService && menu.GetInfo);
        Assert.False(menu.ShowInExplorer); // no file here
        Assert.False(menu.CreateSyncedLyrics); // library songs only

        var library = new TrackItem(0);
        library.Load(new TrackRow(new TrackRef.Library(7), "Lantern", "Band", "Night Swim", 180_000, null, null, Favorite: true, Missing: false));
        menu = SongMenuState.For(library, Sources(), SongMenuOptions.Default, lyricsOffered: true);
        Assert.True(menu.IsFavourite && menu.GoToAlbum && menu.GoToArtist && menu.ShowInExplorer && menu.GetInfo && menu.CreateSyncedLyrics);
        Assert.False(menu.Download || menu.OpenInService);
        Assert.False(SongMenuState.For(library, Sources(), SongMenuOptions.Default, lyricsOffered: false).CreateSyncedLyrics);
    }

    [Fact]
    public void A_remote_sources_song_is_never_queued()
    {
        var song = Row(new SourceItem("org.spotify", ItemKind.Track, "s1", "Lantern", "Band", null, 180_000, null, true, null,
            new TrackRef.Source(new SourceTrack("org.spotify", "s1", "Lantern", "Band", null, 180_000, null, null)), [], Link: "https://open.example.com/track/s1"));
        var menu = SongMenuState.For(song, Sources(), SongMenuOptions.Default, lyricsOffered: true);
        Assert.False(menu.QueueActions || menu.AddToPlaylist || menu.Download);
        Assert.True(menu.OpenInService);
    }

    [Fact]
    public void A_row_not_loaded_yet_offers_nothing_to_act_on()
    {
        var menu = SongMenuState.For(new TrackItem(0), Sources(), SongMenuOptions.Default, lyricsOffered: true);
        Assert.False(menu.CanPlay || menu.CanAddToPlaylist || menu.CanFavourite || menu.GoToAlbum || menu.GoToArtist || menu.ShowInExplorer || menu.GetInfo || menu.CanRemove);
    }

    [Fact]
    public void A_queued_source_song_goes_to_the_album_and_artist_it_was_queued_with()
    {
        var track = new SourceTrack("org.jellyfin", "s1", "Lantern", "Band", "Night Swim", 180_000, "https://music.example.com/art/s1", null, ArtistId: "ar1", AlbumId: "al1");
        var entry = new QueueEntryItem(new QueueItem(11, new TrackRef.Source(track)), English.Instance);
        Assert.Equal(new TrackRef.Source(track), entry.Song.Ref);
        Assert.Equal(new SourceTarget("org.jellyfin", "al1", "Night Swim", ItemKind.Album), TrackPlaces.SourceAlbum(entry.Song));
        Assert.Equal(new SourceTarget("org.jellyfin", "ar1", "Band", ItemKind.Artist), TrackPlaces.SourceArtist(entry.Song));

        // Queued already: the queue's own Play Next moves it, so the song's Play Next and Play Last are
        // left out, and the entry knows neither its heart nor its download.
        var menu = SongMenuState.For(entry.Song, Sources(), SongMenuOptions.Queue, lyricsOffered: true);
        Assert.True(menu.GoToAlbum && menu.GoToArtist && menu.GetInfo && menu.AddToPlaylist && menu.CanRemove);
        Assert.False(menu.QueueActions || menu.Favourite || menu.Download || menu.ShowInExplorer || menu.CreateSyncedLyrics);
        Assert.False(menu.OpenInService); // its plugin has no song link template

        // With the link the core sends with the entry: Open in {Service}.
        var linked = new QueueEntryItem(new QueueItem(13, new TrackRef.Source(track), "https://music.example.com/song/s1"), English.Instance);
        Assert.Equal("https://music.example.com/song/s1", linked.Song.Link);
        Assert.True(SongMenuState.For(linked.Song, Sources(), SongMenuOptions.Queue, lyricsOffered: true).OpenInService);
        Assert.Null(new QueueEntryItem(new QueueItem(14, new TrackRef.Source(track), "javascript:alert(1)")).Song.Link); // web addresses only

        // A song queued before v0.0.9 has no ids: nowhere to go.
        var older = new QueueEntryItem(new QueueItem(12, new TrackRef.Source(track with { ArtistId = null, AlbumId = null })), English.Instance);
        menu = SongMenuState.For(older.Song, Sources(), SongMenuOptions.Queue, lyricsOffered: true);
        Assert.False(menu.GoToAlbum || menu.GoToArtist);
    }

    [Fact]
    public async Task A_queued_library_song_offers_its_pages_its_file_and_Get_Info()
    {
        using var h = new AppHarness(English.Instance);
        h.Core.TrackRows.Add(Samples.Track(4, "Second"));
        h.Started();
        var queue = h.App.Queue;
        h.Emit(new CoreEvent.Queue(QueueState.Initial with
        {
            Version = 1,
            Length = 4,
            Position = 0,
            Current = new QueueItem(10, new TrackRef.File("/music/First Song.mp3")),
            UpNext = [new QueueItem(11, new TrackRef.Library(4)), new QueueItem(12, new TrackRef.File("/music/Third Song.mp3")), new QueueItem(13, new TrackRef.Source(new SourceTrack("org.jellyfin", "s1", "Lantern", "Band", null, 180_000, null, null)), "https://music.example.com/song/s1")],
        }));
        await Poll(() => queue.UpNext.All(i => i.Title.Length > 0));
        Assert.True(SongMenuState.For(queue.UpNext[2].Song, h.Core.State.Sources, SongMenuOptions.Queue, lyricsOffered: true).OpenInService); // the slice's link

        var library = queue.UpNext[0].Song;
        Assert.Equal((new TrackRef.Library(4), "Second"), (library.Ref, library.Title)); // what Get Info opens with
        var menu = SongMenuState.For(library, h.Core.State.Sources, SongMenuOptions.Queue, lyricsOffered: true);
        Assert.True(menu.GoToAlbum && menu.GoToArtist && menu.ShowInExplorer && menu.GetInfo && menu.CreateSyncedLyrics && menu.CanRemove);
        Assert.False(menu.QueueActions || menu.Favourite || menu.Download);

        var file = queue.UpNext[1].Song;
        Assert.Equal((new TrackRef.File("/music/Third Song.mp3"), "Third Song"), (file.Ref, file.Title));
        menu = SongMenuState.For(file, h.Core.State.Sources, SongMenuOptions.Queue, lyricsOffered: true);
        Assert.True(menu.ShowInExplorer && menu.GetInfo);
        Assert.False(menu.GoToAlbum || menu.GoToArtist || menu.CreateSyncedLyrics);
    }

    [Fact]
    public void A_downloaded_song_offers_the_song_menu()
    {
        using var h = new AppHarness(English.Instance).Started();
        var page = h.App.CreateDownloads();
        page.Activate();
        h.Ui.RunAll();
        var track = new SourceTrack("org.jellyfin", "t1", "One", "Sample Artist", "Night Swim", 200_000, null, null, ArtistId: "ar1", AlbumId: "al1");
        h.Emit(new CoreEvent.Downloads(new DownloadsState(1, @"C:\Users\ana\Music\Jellyfesh",
            [new DownloadItem(1, track, new DownloadState.Done(), 40_000, 40_000, @"C:\Users\ana\Music\Jellyfesh\One.flac", 11, true)], 40_000, null)));

        // Its source's song, downloaded, going to the album and artist it was downloaded with.
        var song = Assert.Single(Assert.Single(page.Albums).Songs).Song;
        Assert.Equal((new TrackRef.Source(track), true, "One"), (song.Ref, song.IsDownloaded, song.Title));
        Assert.Equal(new SourceTarget("org.jellyfin", "al1", "Night Swim", ItemKind.Album), TrackPlaces.SourceAlbum(song));
        var menu = SongMenuState.For(song, Sources(), SongMenuOptions.Downloaded, lyricsOffered: true);
        Assert.True(menu.QueueActions && menu.CanPlay && menu.AddToPlaylist && menu.GoToAlbum && menu.GoToArtist && menu.GetInfo && menu.CanRemove);
        Assert.False(menu.Download || menu.Favourite); // on this device already; the page does not know its heart

        // Play Next queues the song, which plays its file (ADR-0025).
        TrackActions.PlayNext(h.S, [song]);
        var next = Assert.IsType<CoreCommand.Enqueue>(h.Core.Sent[^1]);
        Assert.Equal((new TrackRef.Source(track), true), (Assert.Single(next.Tracks), next.PlayNext));
        page.Deactivate();
    }

    internal static SourcesState Sources()
    {
        static PluginInfo Plugin(string id, string name, bool download, bool remote = false) =>
            new(id, name, "1.0.0", "Someone", PluginBadge.Official, false, ["search", "browse"], [AuthMethod.PasswordExchange], true, "ana",
                false, "{}", "{}", null, RemotePlayback: remote, Download: download);

        return new SourcesState(1, [Plugin("org.jellyfin", "Jellyfin", true), Plugin("org.spotify", "Spotify", false, remote: true)], [], false);
    }

    private static TrackItem Row(SourceItem item)
    {
        var row = new TrackItem(0) { Localizer = English.Instance };
        row.Load(item);
        return row;
    }

    private static async Task Poll(Func<bool> condition)
    {
        for (var i = 0; i < 500 && !condition(); i++)
        {
            await Task.Delay(5);
        }

        Assert.True(condition());
    }
}
