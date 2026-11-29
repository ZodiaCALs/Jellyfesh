using Jellyfesh.Core;
using Jellyfesh.Formatting;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// Album and playlist cards and their menus (docs/ui.md, "Rows and cards", v0.0.9): what the play
/// button and Play, Shuffle, Play Next, Play Last and Add to Playlist… act on, and Go to Artist.
/// </summary>
public class CardsTests
{
    private const string Spotify = "org.spotify";

    [Fact]
    public void A_card_plays_its_album_or_playlist_and_is_queued_unless_its_source_plays_on_other_devices()
    {
        var sources = new SourcesState(1, [Plugin(Spotify, remote: true), Plugin("org.jelly", remote: false)], [], false);
        var album = new AlbumItem(new Album(7, "Tides", "Band", 2024, 9, null), KeyLocalizer.Instance);
        var jelly = Entry("org.jelly", ItemKind.Album, "a1");
        var spotify = Entry(Spotify, ItemKind.Playlist, "p1");

        Assert.Equal(new Collection.Album(7), CardActions.CollectionOf(album));
        Assert.Equal(new Collection.Source("org.jelly", "a1", ItemKind.Album), CardActions.CollectionOf(jelly));
        Assert.Equal(new Collection.Source(Spotify, "p1", ItemKind.Playlist), CardActions.CollectionOf(spotify)); // Play and Shuffle start a remote session
        Assert.Null(CardActions.CollectionOf(new AlbumItem(0))); // a placeholder
        Assert.Null(CardActions.CollectionOf(Entry("org.jelly", ItemKind.Artist, "r1")));
        Assert.Null(CardActions.CollectionOf(Entry("org.jelly", ItemKind.Album, "a2", playable: false)));

        Assert.True(CardActions.CanQueue(sources, album) && CardActions.CanAddToPlaylist(sources, album));
        Assert.True(CardActions.CanQueue(sources, jelly) && CardActions.CanAddToPlaylist(sources, jelly));
        Assert.False(CardActions.OffersQueue(sources, spotify)); // never queued (ADR-0018)
        Assert.False(CardActions.CanQueue(sources, spotify) || CardActions.CanAddToPlaylist(sources, spotify));
        Assert.False(CardActions.CanQueue(sources, Entry("org.jelly", ItemKind.Artist, "r1")));

        var unlisted = new SourceEntryItem(jelly.Item with { Kind = ItemKind.Playlist }, KeyLocalizer.Instance) { SongsListed = false };
        Assert.True(CardActions.CanQueue(sources, unlisted));
        Assert.False(CardActions.CanAddToPlaylist(sources, unlisted)); // its songs are listed only in the service
    }

    [Fact]
    public async Task Go_to_Artist_leads_to_the_albums_artist_in_the_library_or_on_its_source()
    {
        using var h = new AppHarness();
        h.Core.ArtistRows.Add(new Artist(4, "band", 9));
        h.Core.ArtistRows.Add(new Artist(3, "Band", 9));
        h.Started();
        var album = new AlbumItem(new Album(7, "Tides", "Band", 2024, 9, null), KeyLocalizer.Instance);
        Assert.True(CardActions.HasArtist(album));
        Assert.Equal(3, (await CardActions.ArtistAsync(h.S, album))?.Id);
        var loose = new AlbumItem(new Album(8, "Loose Ends", null, null, 1, null), KeyLocalizer.Instance);
        Assert.False(CardActions.HasArtist(loose));
        Assert.Null(await CardActions.ArtistAsync(h.S, loose));

        Assert.Equal(new SourceTarget("org.jelly", "r9", "Band", ItemKind.Artist), CardActions.SourceArtist(Entry("org.jelly", ItemKind.Album, "a1", artistId: "r9")));
        Assert.Null(CardActions.SourceArtist(Entry("org.jelly", ItemKind.Album, "a2"))); // the source does not name it
        Assert.Null(CardActions.SourceArtist(Entry("org.jelly", ItemKind.Artist, "r9", artistId: "r9")));
    }

    [Fact]
    public async Task Add_to_Playlist_on_a_source_album_is_one_command_and_its_failure_is_shown()
    {
        using var h = new AppHarness().Started();
        var album = new Collection.Source("org.jelly", "a1", ItemKind.Album);
        PlaylistActions.AddCollectionTo(h.S, 5, album);
        Assert.Equal(new CoreCommand.AddCollectionToPlaylist(5, album), h.Core.Sent[^1]); // the core reads every page

        // A failure is shown as other commands' are.
        h.Emit(new CoreEvent.CommandFailed((ulong)h.Core.Sent.Count, "The service did not answer."));
        var notice = Assert.Single(h.App.Notifications.Items);
        Assert.Equal((NotificationSeverity.Error, "Error_Command", "The service did not answer."), (notice.Severity, notice.Title, notice.Message));

        // The app no longer reads a source's pages itself.
        Assert.Empty(await PlaylistActions.TracksOfAsync(h.S, album));
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.Browse);
    }

    [Fact]
    public async Task New_Playlist_on_a_source_playlist_makes_the_playlist_then_adds_it()
    {
        using var h = new AppHarness().Started();
        var playlist = new Collection.Source("org.jelly", "p1", ItemKind.Playlist);
        var making = PlaylistActions.CreateWithCollectionAsync(h.S, playlist);
        await Poll(() => h.Core.Sent.Count > 0);
        var create = Assert.IsType<CoreCommand.CreatePlaylist>(h.Core.Sent[^1]);
        Assert.Equal(("Road trip", 0), (create.Name, create.Tracks.Count));

        h.Emit(new CoreEvent.PlaylistCreated((ulong)h.Core.Sent.Count, 9));
        await making;
        Assert.Equal(new CoreCommand.AddCollectionToPlaylist(9, playlist), h.Core.Sent[^1]);

        // Cancelled: nothing is made.
        h.Platform.Prompt = null;
        await PlaylistActions.CreateWithCollectionAsync(h.S, playlist);
        Assert.Equal(2, h.Core.Sent.Count);
    }

    [Fact]
    public async Task New_Playlist_that_the_core_cannot_make_adds_nothing()
    {
        using var h = new AppHarness().Started();
        var making = PlaylistActions.CreateWithCollectionAsync(h.S, new Collection.Source("org.jelly", "a1", ItemKind.Album));
        await Poll(() => h.Core.Sent.Count > 0);
        h.Emit(new CoreEvent.CommandFailed((ulong)h.Core.Sent.Count, "The disk is full."));
        await making;
        Assert.IsType<CoreCommand.CreatePlaylist>(Assert.Single(h.Core.Sent));
        Assert.Equal("The disk is full.", Assert.Single(h.App.Notifications.Items).Message); // shown as other commands' failures are
    }

    private static async Task Poll(Func<bool> done)
    {
        for (var i = 0; i < 500 && !done(); i++)
        {
            await Task.Delay(10, TestContext.Current.CancellationToken);
        }

        Assert.True(done());
    }

    private static PluginInfo Plugin(string id, bool remote) =>
        new(id, id, "1.0.0", "Someone", PluginBadge.Official, false, ["search", "browse"], [AuthMethod.Oauth], true, "ana", false, "{}", "{}", null, remote);

    private static SourceEntryItem Entry(string source, ItemKind kind, string id, bool playable = true, string? artistId = null) =>
        new(new SourceItem(source, kind, id, "Title " + id, "Band", null, null, null, playable, null, null, [], ArtistId: artistId), KeyLocalizer.Instance);
}
