using Jellyfesh.Appearance;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Services;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// Misty 1.2 rows and glass (docs/ui.md, "Rows, glass and Misty 1.2", v0.0.10): every song row's
/// heart, its names as links, its columns at a width, the player bar's heart and links, and the
/// Panel Material kept on this device.
/// </summary>
public class MistyRowsTests
{
    private static readonly SourceTrack Song = new("org.jellyfin", "s1", "Lantern", "Band", "Night Swim", 180_000, null, null, "ar1", "al1");

    [Fact]
    public void Every_song_row_has_a_heart_that_names_it_outline_until_it_is_a_favourite()
    {
        var row = Row(favourite: false);
        Assert.True(row.ShowsHeart); // a playlist's or Favourites' rows say
        Assert.False(row.IsFavorite);
        Assert.Equal("Add Lantern to Favourites", row.HeartLabel);
        Assert.Equal("Add to Favourites", row.HeartHint);

        var on = Row(favourite: true);
        Assert.Equal("Remove Lantern from Favourites", on.HeartLabel);
        Assert.Equal("Remove from Favourites", on.HeartHint);

        // A plain file has no heart, and a row not yet loaded shows none.
        var file = new TrackItem(0) { Localizer = English.Instance };
        file.Load(new TrackRow(new TrackRef.File("/a.flac"), "File", null, null, null, null, null, Favorite: false, Missing: false));
        Assert.False(file.CanHeart || file.ShowsHeart);
        Assert.False(new TrackItem(1).ShowsHeart);
    }

    [Fact]
    public void A_row_whose_list_does_not_say_asks_the_core_once_and_never_guesses()
    {
        using var h = new AppHarness(English.Instance).Started();
        var (core, hearts) = (h.Core, h.App.Services.Hearts);
        core.FavoriteRows.Add(new TrackRow(new TrackRef.Library(7), "Lantern", "Band", "Night Swim", 180_000, null, null, Favorite: true, Missing: false));
        var song = new TrackItem(0) { Localizer = English.Instance };
        song.Load(new Track(7, "/a.flac", "Lantern", "Band", "Night Swim", "Band", 3, 1, 1, 2024, null, 180_000, "flac", null));
        Assert.False(song.ShowsHeart); // unknown until the core answers

        hearts.Ask(song);
        hearts.Ask(song);
        h.Ui.RunAll();
        Assert.True(song.ShowsHeart && song.IsFavorite);
        Assert.Equal("Remove Lantern from Favourites", song.HeartLabel);

        var asked = core.QueryCount;
        hearts.Ask(song);
        h.Ui.RunAll();
        Assert.Equal(asked, core.QueryCount); // once
        Assert.Equal([1], core.FavoriteQuestions);

        // A source's song is asked about too; the heart marks it in Jellyfesh's favourites.
        var source = SourceRow(Song);
        hearts.Ask(source);
        h.Ui.RunAll();
        Assert.True(source.ShowsHeart);
        Assert.False(source.IsFavorite);
    }

    [Fact]
    public void The_hearts_of_a_page_are_one_question()
    {
        using var h = new AppHarness(English.Instance).Started();
        h.Core.FavoriteRows.Add(new TrackRow(new TrackRef.Library(12), "Song 12", null, null, null, null, null, Favorite: true, Missing: false));
        TrackItem[] songs = [.. Enumerable.Range(10, 40).Select(i =>
        {
            var song = new TrackItem(i) { Localizer = English.Instance };
            song.Load(new Track(i, $"/{i}.flac", $"Song {i}", null, null, null, null, null, null, null, null, 1_000, "flac", null));
            return song;
        })];
        h.App.Services.Hearts.Ask(songs);
        h.App.Services.Hearts.Ask(songs[3]); // it has been asked about
        h.Ui.RunAll();
        Assert.Equal([40], h.Core.FavoriteQuestions);
        Assert.All(songs, s => Assert.True(s.ShowsHeart));
        Assert.Equal([12], songs.Where(s => s.IsFavorite).Select(s => s.Index));

        // When the core cannot say, no heart shows, and the next time the row comes into view it is asked about again.
        var other = new TrackItem(0) { Localizer = English.Instance };
        other.Load(new Track(90, "/90.flac", "Song 90", null, null, null, null, null, null, null, null, 1_000, "flac", null));
        h.Core.FailQueriesWith = new CoreQueryException("busy");
        h.App.Services.Hearts.Ask(other);
        h.Ui.RunAll();
        Assert.False(other.ShowsHeart);
        h.Core.FailQueriesWith = null;
        h.App.Services.Hearts.Ask(other);
        h.Ui.RunAll();
        Assert.True(other.ShowsHeart);
    }

    [Fact]
    public void The_heart_does_what_the_song_menu_does()
    {
        using var h = new AppHarness(English.Instance).Started();
        var song = SourceRow(Song);
        TrackActions.ToggleFavorite(h.App.Services, song);
        Assert.Contains(new CoreCommand.SetFavorite(new TrackRef.Source(Song), true), h.Core.Sent);
        Assert.True(song.IsFavorite && song.ShowsHeart);
        Assert.Equal("Remove Lantern from Favourites", song.HeartLabel);
        Assert.True(SongMenuState.For(song, SongMenuTests.Sources(), SongMenuOptions.Default, lyricsOffered: false).IsFavourite);
    }

    [Fact]
    public void The_artist_and_the_album_open_their_pages_when_they_have_one()
    {
        // A source's song: the pages its source names.
        var source = SourceRow(Song);
        Assert.True(source.HasArtistPage && source.HasAlbumPage && source.AlbumShown);
        Assert.Equal(("Band", "Night Swim"), (source.Subtitle, source.AlbumName));
        Assert.Equal(new SourceTarget("org.jellyfin", "al1", "Night Swim", ItemKind.Album), TrackPlaces.SourceAlbum(source));
        Assert.Equal(new SourceTarget("org.jellyfin", "ar1", "Band", ItemKind.Artist), TrackPlaces.SourceArtist(source));

        // A name without a page is plain text.
        var bare = SourceRow(Song with { ArtistId = null, AlbumId = null });
        Assert.False(bare.HasArtistPage || bare.HasAlbumPage);
        Assert.True(bare.AlbumShown); // still shown, as text

        // A library song: its album and artist when it names them.
        var library = new TrackItem(0) { Localizer = English.Instance };
        library.Load(new Track(7, "/a.flac", "Lantern", "Band", "Night Swim", "Band", 3, 1, 1, 2024, null, 180_000, "flac", null));
        Assert.True(library.HasArtistPage && library.HasAlbumPage);
        var unnamed = new TrackItem(1) { Localizer = English.Instance };
        unnamed.Load(new Track(8, "/b.flac", "Untitled", null, null, null, null, null, null, null, null, 1_000, "flac", null));
        Assert.False(unnamed.HasArtistPage || unnamed.HasAlbumPage || unnamed.AlbumShown);
        Assert.Equal("Unknown Artist", unnamed.Subtitle);

        // An album's own page leaves the album out of its rows.
        var onAlbum = new TrackItem(2) { Localizer = English.Instance, OnAlbumPage = true };
        onAlbum.Load(new Track(7, "/a.flac", "Lantern", "Band", "Night Swim", "Band", 3, 1, 1, 2024, null, 180_000, "flac", null));
        Assert.False(onAlbum.AlbumShown);
        Assert.DoesNotContain("Night Swim", onAlbum.AccessibleName);
        Assert.Contains("Night Swim", library.AccessibleName);
    }

    [Theory]
    [InlineData(719.9, true, false, false, true, true, true)]
    [InlineData(720, true, false, true, false, true, true)]
    [InlineData(1200, false, false, false, false, true, true)]
    [InlineData(728, true, true, false, true, false, false)]
    [InlineData(double.NaN, true, false, false, true, true, true)]
    public void A_song_rows_columns_follow_its_width(double width, bool album, bool phone, bool column, bool inline, bool length, bool links)
    {
        Assert.Equal(new SongRowColumns(column, inline, length, links), SongRowColumns.For(width, album, phone));
    }

    [Fact]
    public void The_trailing_columns_keep_fixed_widths()
    {
        Assert.Equal((32.0, 48.0, 4.0), (SongRowColumns.HeartWidth, SongRowColumns.LengthWidth, SongRowColumns.TrailingGap));
        Assert.Equal((1.4, 1.0), (SongRowColumns.TitleShare, SongRowColumns.AlbumShare));
    }

    [Fact]
    public async Task The_player_bar_has_the_rows_heart_and_links()
    {
        using var h = new AppHarness(English.Instance).Started();
        var p = h.App.Player;
        h.Emit(new CoreEvent.NowPlaying(new NowPlayingInfo(7, new TrackRef.Source(Song), null, "Lantern", "Band", "Night Swim", 180_000, null, null)));
        Assert.Equal(("Add Lantern to Favourites", "Add to Favourites"), (p.HeartLabel, p.HeartHint));
        Assert.True(p.HasAlbumPage && p.HasArtistPage && p.HasPages && p.HasMore);
        Assert.Equal(new SourceTarget("org.jellyfin", "al1", "Night Swim", ItemKind.Album), await p.AlbumPageAsync());
        Assert.Equal(new SourceTarget("org.jellyfin", "ar1", "Band", ItemKind.Artist), await p.ArtistPageAsync());

        // A source's song whose source names neither has plain names, and no Go to in More.
        h.Emit(new CoreEvent.NowPlaying(new NowPlayingInfo(8, new TrackRef.Source(Song with { Id = "s2", ArtistId = null, AlbumId = null }), null, "Two", "Band", null, 1_000, null, null)));
        Assert.False(p.HasAlbumPage || p.HasArtistPage || p.HasMore);
        Assert.Null(await p.AlbumPageAsync());

        // A library song: its album and artist, found in the library as Go to Album finds them.
        h.Emit(new CoreEvent.NowPlaying(new NowPlayingInfo(9, new TrackRef.Library(3), "/3.flac", "Three", "Band", "Night Swim", 1_000, null, null)));
        Assert.True(p.HasAlbumPage && p.HasArtistPage);
        h.Emit(new CoreEvent.NowPlaying(new NowPlayingInfo(10, new TrackRef.Library(4), "/4.flac", "Four", null, null, 1_000, null, null)));
        Assert.False(p.HasAlbumPage || p.HasArtistPage);
    }

    [Fact]
    public void The_panel_material_is_solid_unless_frosted_is_chosen_and_glass_may_be_translucent()
    {
        Assert.Equal(PanelMaterial.Solid, PanelMaterials.Parse(null));
        Assert.Equal(PanelMaterial.Solid, PanelMaterials.Parse("Frosted")); // only what it writes
        Assert.Equal(PanelMaterial.Frosted, PanelMaterials.Parse(PanelMaterials.Format(PanelMaterial.Frosted)));
        Assert.Equal(PanelMaterial.Frosted, PanelMaterials.InUse(PanelMaterial.Frosted, solidOnly: false));
        Assert.Equal(PanelMaterial.Solid, PanelMaterials.InUse(PanelMaterial.Frosted, solidOnly: true));
        Assert.Equal(PanelMaterial.Solid, PanelMaterials.InUse(PanelMaterial.Solid, solidOnly: false));
    }

    [Fact]
    public void Settings_keeps_the_panel_material_in_the_cores_settings()
    {
        using var h = new AppHarness(English.Instance).Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();
        Assert.Equal(PanelMaterial.Solid, settings.PanelMaterial);

        settings.PanelMaterial = PanelMaterial.Frosted;
        var set = Assert.IsType<CoreCommand.TrySettings>(h.Core.Sent[^1]); // a look: tried, kept with Keep (ADR-0046)
        Assert.Equal(PanelMaterial.Frosted, set.Settings.PanelMaterial);

        h.Emit(new CoreEvent.Settings(AppSettings.Default with { PanelMaterial = PanelMaterial.Frosted }));
        Assert.Equal(PanelMaterial.Frosted, settings.PanelMaterial);

        // Reduce Motion and Transparency, or the system, keeps menus solid.
        Assert.False(settings.PanelMaterialSolidOnly);
        settings.SystemSolidGlass = true;
        Assert.True(settings.PanelMaterialSolidOnly);
    }

    [Fact]
    public void Settings_keeps_radios_explore_in_the_cores_settings()
    {
        using var h = new AppHarness(English.Instance).Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();
        Assert.Equal(RadioExplore.Balanced, settings.RadioExplore);

        settings.RadioExplore = RadioExplore.Adventurous;
        var set = Assert.IsType<CoreCommand.SetSettings>(h.Core.Sent[^1]);
        Assert.Equal(RadioExplore.Adventurous, set.Settings.RadioExplore);

        h.Emit(new CoreEvent.Settings(AppSettings.Default with { RadioExplore = RadioExplore.Familiar }));
        Assert.Equal(RadioExplore.Familiar, settings.RadioExplore);
    }

    [Fact]
    public void A_frosted_choice_this_device_kept_moves_to_the_core_once()
    {
        var folder = Path.Combine(Path.GetTempPath(), "jf-device-" + Guid.NewGuid().ToString("N"));
        var file = Path.Combine(folder, "device-preferences.json");
        try
        {
            new DevicePreferences(file).Set(PanelMaterials.PreferenceKey, "frosted");
            Assert.True(File.Exists(file));
            using var h = new AppHarness(English.Instance);
            var app = new AppViewModel(h.Core, h.Ui, English.Instance, h.Platform, Interop.PortDrawingTime.Instance, h.Clock, h.Timer, device: new DevicePreferences(file));
            app.Start();
            h.Ui.RunAll();
            var set = Assert.Single(h.Core.Sent.OfType<CoreCommand.SetSettings>());
            Assert.Equal(PanelMaterial.Frosted, set.Settings.PanelMaterial);
            Assert.False(File.Exists(file)); // the device's copy is gone

            h.Emit(new CoreEvent.Settings(AppSettings.Default with { ShowLyricsBar = false }));
            Assert.Single(h.Core.Sent.OfType<CoreCommand.SetSettings>()); // once
            app.Dispose();
        }
        finally
        {
            if (Directory.Exists(folder))
            {
                Directory.Delete(folder, recursive: true);
            }
        }
    }

    [Fact]
    public void Now_playing_shows_the_chosen_background()
    {
        var theme = new ThemeState(1, 250, true, FallbackTheme.Value.Light, FallbackTheme.Value.Dark, "/b-light.png", "/b-dark.png", "/c-light.png", "/c-dark.png");
        var settings = AppSettings.Default;
        Assert.Equal("/b-dark.png", NowPlayingBackdrops.PathFor(settings, theme, Core.Appearance.Dark));
        var blurred = NowPlayingBackdrops.Choose(settings, NowPlayingBackground.BlurredCover);
        Assert.Equal((NowPlayingBackground.BlurredCover, BackdropStyle.Artwork), (blurred.NowPlayingBackground, blurred.Style));
        Assert.Equal("/c-light.png", NowPlayingBackdrops.PathFor(blurred, theme, Core.Appearance.Light));
        Assert.Null(NowPlayingBackdrops.PathFor(blurred, theme with { BlurredCoverLight = null }, Core.Appearance.Light)); // the Misty field
        var misty = NowPlayingBackdrops.Choose(settings, NowPlayingBackground.Misty);
        Assert.Equal(BackdropStyle.Misty, misty.Style);
        Assert.Null(NowPlayingBackdrops.PathFor(misty, theme, Core.Appearance.Light));
        // A Misty style kept before v0.0.10 reads as Misty.
        Assert.Equal(NowPlayingBackground.Misty, NowPlayingBackdrops.Of(settings with { Style = BackdropStyle.Misty }));

        // Settings › Appearance › Now Playing Backdrop: Artwork, Blurred Cover, Misty.
        using var h = new AppHarness(English.Instance).Started();
        var page = h.App.CreateSettings(_ => null);
        page.Activate();
        page.StyleIndex = 1;
        var set = Assert.IsType<CoreCommand.TrySettings>(h.Core.Sent[^1]);
        Assert.Equal((NowPlayingBackground.BlurredCover, BackdropStyle.Artwork), (set.Settings.NowPlayingBackground, set.Settings.Style));
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { NowPlayingBackground = NowPlayingBackground.Misty, Style = BackdropStyle.Misty }));
        Assert.Equal(2, page.StyleIndex);
    }

    [Fact]
    public void Device_preferences_never_fail()
    {
        var folder = Path.Combine(Path.GetTempPath(), "jf-device-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(folder);
        var file = Path.Combine(folder, "preferences.json");
        try
        {
            File.WriteAllText(file, "{ not json");
            var broken = new DevicePreferences(file);
            Assert.Null(broken.Get("panel-material"));
            broken.Set("panel-material", "frosted");
            Assert.Equal("frosted", new DevicePreferences(file).Get("panel-material"));
            broken.Set("panel-material", null);
            Assert.Null(new DevicePreferences(file).Get("panel-material"));

            var memory = new DevicePreferences(null);
            memory.Set("a", "b");
            Assert.Equal("b", memory.Get("a"));
        }
        finally
        {
            Directory.Delete(folder, recursive: true);
        }
    }

    private static TrackItem Row(bool favourite)
    {
        var row = new TrackItem(0) { Localizer = English.Instance };
        row.Load(new TrackRow(new TrackRef.Library(7), "Lantern", "Band", "Night Swim", 180_000, null, null, Favorite: favourite, Missing: false));
        return row;
    }

    private static TrackItem SourceRow(SourceTrack song)
    {
        var row = new TrackItem(0) { Localizer = English.Instance };
        row.Load(new SourceItem(song.Plugin, ItemKind.Track, song.Id, song.Title, song.Artist, song.Album, song.DurationMs, null, true, null,
            new TrackRef.Source(song), [], ArtistId: song.ArtistId, AlbumId: song.AlbumId));
        return row;
    }
}

/// <summary>Back to a gallery (Misty 1.2 PRI-06; docs/ui.md v0.0.10): the card that opened a page gets the focus back.</summary>
public class ReturnFocusTests
{
    [Fact]
    public void A_page_is_known_by_the_card_that_opens_it()
    {
        var album = new Album(5, "Night Swim", "Band", 2024, 10, null);
        Assert.Equal(ReturnKeys.Of(album), ReturnKeys.Of(new AlbumItem(album, English.Instance)));
        Assert.Equal("artist:3", ReturnKeys.Of(new Artist(3, "Band", 10)));
        var entry = new SourceItem("org.jellyfin", ItemKind.Album, "al1", "Night Swim", "Band", null, null, null, true, null, null, []);
        Assert.Equal(ReturnKeys.Of(new SourceTarget("org.jellyfin", "al1", "Night Swim", ItemKind.Album)), ReturnKeys.Of(new SourceEntryItem(entry, English.Instance)));
        // Sources stay apart; a page no card opens has no key.
        Assert.NotEqual(ReturnKeys.Of(new SourceTarget("org.other", "al1", "Night Swim", ItemKind.Album)), ReturnKeys.Of(new SourceEntryItem(entry, English.Instance)));
        Assert.Null(ReturnKeys.Of(new SourceTarget("org.jellyfin", null, "Jellyfin", null)));
        Assert.Null(ReturnKeys.Of("Settings"));
    }

    [Fact]
    public void Going_back_focuses_the_opener_else_the_next_card()
    {
        string?[] cards = ["album:1", "album:2", "album:1", "album:3"];

        // The second card with key album:1 opened the page.
        var target = ReturnTarget.Remember(cards, 2, "album:1")!;
        Assert.Equal(new ReturnTarget("album:1", 1, "album:3"), target);
        Assert.Equal(2, target.Find(cards));

        // It is gone: the first card with its key, else the one that followed it.
        Assert.Equal(0, target.Find(["album:1", "album:3"]));
        Assert.Equal(0, target.Find(["album:3", "album:4"]));
        Assert.Equal(-1, target.Find(["album:9"])); // then the page's title

        // Opened from a menu (no card in use): the card the page belongs to.
        var fromMenu = ReturnTarget.Remember(cards, -1, "album:2")!;
        Assert.Equal(new ReturnTarget("album:2", 0, "album:1"), fromMenu);
        Assert.Equal(1, fromMenu.Find(cards));
        Assert.Null(ReturnTarget.Remember(cards, -1, null));
        Assert.Null(ReturnTarget.Remember([], -1, null));
    }
}
