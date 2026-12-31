using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>How the Windows app applies the Look slice (ADR-0020 §2).</summary>
public class LookTests
{
    [Fact]
    public void The_navigation_pane_follows_the_slices_places_in_order()
    {
        // Downloads, which the look does not place, follows the last of the library's places; For
        // You (v0.0.10) follows Home, or leads without it.
        Assert.Equal(["home", "foryou", "albums", "artists", "songs", "playlists", "favorites", "downloads", "search", "sources"], LookRules.SidebarTags(LookState.Default));
        var custom = LookState.Default with { Sidebar = [Place.Songs, Place.Home, Place.Search, Place.Songs] };
        Assert.Equal(["songs", "home", "foryou", "downloads", "search"], LookRules.SidebarTags(custom));
        Assert.Equal(["foryou", "search", "downloads"], LookRules.SidebarTags(LookState.Default with { Sidebar = [Place.Search] }));
        Assert.Equal("home", LookRules.PhoneTab("foryou")); // a section of Home on phones
        Assert.True(LookRules.IsLibraryTag("favorites"));
        Assert.False(LookRules.IsLibraryTag("sources"));
    }

    [Fact]
    public void Faces_are_the_systems_own_and_the_aurora_scales_down()
    {
        Assert.Equal("Georgia", LookRules.FontFamily(Typeface.Serif));
        Assert.StartsWith("Cascadia Mono", LookRules.FontFamily(Typeface.Mono), StringComparison.Ordinal);
        Assert.Equal(LookRules.FontFamily(Typeface.System), LookRules.FontFamily(Typeface.Rounded)); // no rounded face on Windows
        Assert.Equal(1, LookRules.AuroraOpacity(LookState.Default));
        Assert.Equal(0.5, LookRules.AuroraOpacity(LookState.Default with { Aurora = 0.375f }), 6);
        Assert.Equal(1, LookRules.AuroraOpacity(LookState.Default with { Aurora = 1f }));
    }

    [Fact]
    public void Glass_scales_the_transparency_setting_and_solid_stays_solid()
    {
        Assert.Equal(0.5f, LookRules.GlassTransparency(LookState.Default, 0.5f), 6);
        Assert.Equal(0.25f, LookRules.GlassTransparency(LookState.Default with { Glass = 0.5f }, 0.5f), 6);
        Assert.Equal(0f, LookRules.GlassTransparency(LookState.Default with { Glass = 0f }, 1f)); // a look without glass is solid
        Assert.Equal(0f, LookRules.GlassTransparency(LookState.Default with { Glass = 1f }, 0f)); // the setting still wins
        Assert.Equal(0.5f, LookRules.GlassTransparency(LookState.Default with { Glass = float.NaN }, 0.5f), 6);
        Assert.Equal(1f, LookRules.GlassTransparency(LookState.Default with { Glass = 3f }, 1.5f));
    }

    [Fact]
    public void Corners_text_and_spacing_change_only_with_a_customized_look()
    {
        var rounder = LookState.Default with { CornerScale = 1.5f, TextScale = 1.15f, Density = Density.Compact };
        Assert.Equal((1.0, 1.0, 1.0), (rounder.Corners, rounder.TextSize, rounder.Spacing));
        rounder = rounder with { Customized = true };
        Assert.Equal((1.5, 1.15, 0.8), (rounder.Corners, rounder.TextSize, rounder.Spacing));

        // What the core never sends stays within what the interface can show.
        var wild = LookState.Default with { Customized = true, CornerScale = 9f, TextScale = 0.1f };
        Assert.Equal((2.0, 0.85), (wild.Corners, wild.TextSize));
        wild = wild with { CornerScale = float.NaN, TextScale = float.NaN };
        Assert.Equal((1.0, 1.0), (wild.Corners, wild.TextSize));
    }

    [Fact]
    public void Lyrics_take_the_looks_weight_highlight_and_glow()
    {
        Assert.Equal(700, LookRules.LyricsFontWeight(LookState.Default)); // Bold, as in v0.0.6
        Assert.Equal(400, LookRules.LyricsFontWeight(LookState.Default with { LyricsWeight = LyricsWeight.Regular }));
        Assert.Equal(800, LookRules.LyricsFontWeight(LookState.Default with { LyricsWeight = LyricsWeight.Heavy }));
        Assert.Equal((HighlightInk.Ink, 0u), LookRules.Highlight(LookState.Default));
        Assert.Equal((HighlightInk.Accent, 0u), LookRules.Highlight(LookState.Default with { LyricsHighlight = new LyricsHighlight.Accent() }));
        Assert.Equal((HighlightInk.Custom, 0x12ABEFu), LookRules.Highlight(LookState.Default with { LyricsHighlight = new LyricsHighlight.Custom(0xFF12ABEF) }));

        // v0.0.6 had no glow: the default look draws none although its glow is 0.6.
        // The vinyl record needs Pro but no appearance plugin (ADR-0038 §4): the core sets it.
        Assert.False(LookRules.Vinyl(LookState.Default));
        Assert.True(LookRules.Vinyl(LookState.Default with { Vinyl = true }));
    }

    [Fact]
    public void Now_playing_is_arranged_by_the_layout_and_the_pane()
    {
        Assert.Equal(NowPlayingArrangement.Stage, LookRules.Arrangement(NowPlayingLayout.Stage, lyricsPane: true));
        Assert.Equal(NowPlayingArrangement.Cover, LookRules.Arrangement(NowPlayingLayout.Artwork, lyricsPane: true));
        Assert.Equal(NowPlayingArrangement.Stage, LookRules.Arrangement(NowPlayingLayout.Artwork, lyricsPane: false)); // the queue keeps the stage
        Assert.Equal(NowPlayingArrangement.WidePane, LookRules.Arrangement(NowPlayingLayout.Lyrics, lyricsPane: true));
        Assert.Equal(NowPlayingArrangement.WidePane, LookRules.Arrangement(NowPlayingLayout.Lyrics, lyricsPane: false));
    }

    [Fact]
    public void The_mini_player_style_picks_the_bar_or_the_capsule()
    {
        Assert.True(LookRules.ShowsPlayerBar(MiniPlayerStyle.Bar, wide: true));
        Assert.False(LookRules.ShowsPlayerBar(MiniPlayerStyle.Bar, wide: false)); // narrow windows: the capsule, as in v0.0.6
        Assert.False(LookRules.ShowsPlayerBar(MiniPlayerStyle.Compact, wide: true));
        Assert.False(LookRules.ShowsPlayerBar(MiniPlayerStyle.Floating, wide: true));
        Assert.True(LookRules.StretchesCapsule(MiniPlayerStyle.Compact));
        Assert.False(LookRules.StretchesCapsule(MiniPlayerStyle.Floating));
    }

    [Fact]
    public void Home_shows_the_sections_the_look_lists_in_its_order()
    {
        using var h = new AppHarness().Started();
        var home = h.App.CreateHome();
        Assert.True(home.ShowsRecentlyAdded && home.ShowsRecentlyPlayed && home.ShowsMostPlayed && home.ShowsSummary);
        var moved = 0;
        home.SectionsChanged += () => moved++;
        home.Activate();
        h.Emit(new CoreEvent.Look(LookState.Default with { Version = 1, Customized = true, Home = [HomeSection.MostPlayed, HomeSection.Summary] }));
        Assert.Equal([HomeSection.MostPlayed, HomeSection.Summary], home.Sections);
        Assert.False(home.ShowsRecentlyAdded);
        Assert.True(home.ShowsMostPlayed);
        Assert.Equal(1, moved);
        Assert.True(h.App.Look.Customized);
    }
}
