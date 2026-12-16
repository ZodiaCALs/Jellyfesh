using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>Now Playing's names, Show Translations and the vinyl record (ADR-0038).</summary>
public class NowPlayingNamesTests
{
    [Fact]
    public void Each_artist_and_the_album_open_the_page_the_core_names()
    {
        var artists = NowPlayingNames.Artists(
            [new ArtistLink("Sample Artist", new ItemRef.Artist(7)), new ArtistLink(" feat. ", null), new ArtistLink("Guest", new ItemRef.Artist(8))],
            "Sample Artist feat. Guest");
        Assert.Equal("Sample Artist feat. Guest", string.Concat(artists.Select(a => a.Text)));
        Assert.Equal(new Artist(7, "Sample Artist", 0), artists[0].Page);
        Assert.Null(artists[1].Page); // the joiner stays plain text
        Assert.Equal(new Artist(8, "Guest", 0), artists[2].Page);

        var album = NowPlayingNames.Album("Night Swim", new ItemRef.Album(3));
        Assert.Equal(new NowPlayingName("Night Swim", new Album(3, "Night Swim", null, null, 0, null)), album);
        Assert.Null(NowPlayingNames.Album(null, new ItemRef.Album(3)));
        Assert.Null(NowPlayingNames.Album("Night Swim", null)!.Page);
    }

    [Fact]
    public void A_sources_names_open_its_pages_and_names_without_one_are_plain()
    {
        var artist = NowPlayingNames.PageOf(new ItemRef.Source("org.x", ItemKind.Artist, "ar1"), "Sample Artist");
        Assert.Equal(new SourceTarget("org.x", "ar1", "Sample Artist", ItemKind.Artist), artist);
        var album = NowPlayingNames.PageOf(new ItemRef.Source("org.x", ItemKind.Album, "al3"), "Night Swim");
        Assert.Equal(new SourceTarget("org.x", "al3", "Night Swim", ItemKind.Album), album);
        Assert.Null(NowPlayingNames.PageOf(new ItemRef.Source("org.x", ItemKind.Track, "t9"), "Lantern"));
        Assert.Null(NowPlayingNames.PageOf(new ItemRef.Track(42), "Lantern"));

        // A core without links (a file, an older slice): the artist line, unlinked.
        Assert.Equal([new NowPlayingName("Sample Artist", null)], NowPlayingNames.Artists(null, "Sample Artist"));
        Assert.Empty(NowPlayingNames.Artists([], " "));
    }

    [Fact]
    public void Show_translations_shows_only_with_a_translation_that_has_lines()
    {
        static LyricDocument Doc(params AuxTrack[] tracks) => new("en", LyricTiming.Line, 0, [], tracks, "lrc", null);
        var line = new Dictionary<uint, AuxLine> { [0] = new AuxLine("Erste Testzeile", []) };
        Assert.True(NowPlayingNames.HasTranslation(Doc(new AuxTrack(AuxKind.Translation, "de", line))));
        Assert.False(NowPlayingNames.HasTranslation(Doc(new AuxTrack(AuxKind.Romanization, null, line))));
        Assert.False(NowPlayingNames.HasTranslation(Doc(new AuxTrack(AuxKind.Translation, "de", new Dictionary<uint, AuxLine>()))));
        Assert.False(NowPlayingNames.HasTranslation(Doc()));
        Assert.False(NowPlayingNames.HasTranslation(null));
    }

    private static readonly NowPlayingInfo Song = new NowPlayingInfo(5, new TrackRef.Library(42), "/m/a.flac", "Lantern", "Sample Artist feat. Guest", "Night Swim", 184_000, null, null) with
    {
        Artists = [new ArtistLink("Sample Artist", new ItemRef.Artist(7)), new ArtistLink(" feat. ", null), new ArtistLink("Guest", new ItemRef.Artist(8))],
        AlbumPage = new ItemRef.Album(3),
    };

    private static LyricsState Translated(ulong uid = 5) => new(uid, new LyricDocument("en", LyricTiming.Line, 0,
        [new LyricLine(0, 1_000, 2_000, null, "First line", [], [], TextDirection.Ltr)],
        [new AuxTrack(AuxKind.Translation, "de", new Dictionary<uint, AuxLine> { [0] = new AuxLine("Erste Zeile", []) })], "Lrc", null), null, null);

    [Fact]
    public void The_player_shows_the_cores_names_and_show_translations_follows_the_lyrics()
    {
        using var h = new AppHarness();
        h.Core.State = CoreSnapshot.Initial with { NowPlaying = Song, Lyrics = Translated() };
        h.Started();
        var player = h.App.Player;
        Assert.Equal(["Sample Artist", " feat. ", "Guest"], player.ArtistParts.Select(p => p.Text));
        Assert.Equal(new Artist(8, "Guest", 0), player.ArtistParts[2].Page);
        Assert.Equal(new Album(3, "Night Swim", null, null, 0, null), player.AlbumPart!.Page);
        Assert.True(h.App.HasTranslation);

        // Show Translations switches the setting; the core answers with the new settings.
        h.App.ToggleTranslationsCommand.Execute(null);
        Assert.False(h.Core.LastSent<CoreCommand.SetSettings>().Settings.ShowTranslation);

        // Lyrics without a translation (or none yet for a new song) hide it, and its key does nothing.
        h.Emit(new CoreEvent.Lyrics(Translated() with { Doc = Translated().Doc! with { Tracks = [] } }));
        Assert.False(h.App.HasTranslation);
        var sent = h.Core.Sent.Count;
        h.App.ToggleTranslationsCommand.Execute(null);
        Assert.Equal(sent, h.Core.Sent.Count);
    }

    [Fact]
    public void Vinyl_needs_pro_and_switches_the_setting_with_it()
    {
        using var h = new AppHarness();
        h.Core.State = CoreSnapshot.Initial with { NowPlaying = Song };
        h.Started();
        var sheets = 0;
        h.App.Pro.SheetRequested += () => sheets++;
        h.App.ToggleVinylCommand.Execute(null);
        Assert.Equal(1, sheets); // without Pro: the Pro sheet, and nothing sent
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings);

        h.Emit(new CoreEvent.Pro(ProState.Initial with { Version = 1, Active = true, Source = new ProSource.Preview(), Preview = true }));
        h.App.ToggleVinylCommand.Execute(null);
        Assert.True(h.Core.LastSent<CoreCommand.SetSettings>().Settings.Vinyl);
        Assert.Equal(1, sheets);
    }

    [Fact]
    public void The_record_turns_only_while_music_plays_in_sight_with_motion()
    {
        Assert.True(VinylMotion.Turns(vinyl: true, playing: true, shown: true, reduceMotion: false));
        Assert.False(VinylMotion.Turns(vinyl: true, playing: false, shown: true, reduceMotion: false)); // paused
        Assert.False(VinylMotion.Turns(vinyl: true, playing: true, shown: false, reduceMotion: false)); // Now Playing closed
        Assert.False(VinylMotion.Turns(vinyl: true, playing: true, shown: true, reduceMotion: true));
        Assert.False(VinylMotion.Turns(vinyl: false, playing: true, shown: true, reduceMotion: false));
    }

    [Fact]
    public void The_record_stops_where_it_is_and_goes_on_from_there()
    {
        var spin = new VinylSpin();
        Assert.Equal(0, spin.Start(1_000));
        Assert.Null(spin.Start(2_000)); // already turning
        Assert.Equal(90, spin.Angle(3_500), 6); // a quarter turn in 2.5 s
        Assert.Equal(90, spin.Stop(3_500)!.Value, 6);
        Assert.Null(spin.Stop(4_000)); // already still
        Assert.Equal(90, spin.Angle(60_000), 6); // paused: it keeps its angle
        Assert.Equal(90, spin.Start(60_000)!.Value, 6);
        Assert.Equal(90, spin.Angle(70_000), 6); // a whole turn later, the same angle
        Assert.Equal(126, spin.Angle(71_000), 6);
        spin.Reset();
        Assert.False(spin.IsTurning);
        Assert.Equal(0, spin.Angle(80_000));
    }

    [Fact]
    public void Grooves_run_from_the_label_to_the_rim_at_least_two_pixels_apart()
    {
        var radii = VinylMotion.GrooveRadii(500);
        Assert.Equal(500 * (VinylMotion.Label / 2 + 0.02), radii[0], 6); // just outside the label
        Assert.True(radii[^1] <= 240); // inside the rim
        Assert.All(radii.Zip(radii.Skip(1)), p => Assert.Equal(6, p.Second - p.First, 6)); // 1.2 % of 500 px
        Assert.All(VinylMotion.GrooveRadii(72).Zip(VinylMotion.GrooveRadii(72).Skip(1)), p => Assert.Equal(2, p.Second - p.First, 6));
        Assert.Empty(VinylMotion.GrooveRadii(0));
    }
}
