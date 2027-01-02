using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// Settings › Appearance › Layout (ADR-0050; docs/ui.md, "Navigation layouts" and "Home"): where the
/// places are, how the top bar's parts share its width, the icon rail's circles, and Compact Home's
/// columns. And Now Playing's stage, whose artwork gives way in a low window.
/// </summary>
public class ShellLayoutsTests
{
    private static ShellLayout Layout(double width, Navigation navigation, bool playing = false) =>
        ShellLayout.For(width, playing, MiniPlayerStyle.Bar, navigation);

    [Fact]
    public void A_wide_window_has_the_places_where_settings_say_and_a_narrow_one_its_tabs()
    {
        foreach (var navigation in Enum.GetValues<Navigation>())
        {
            Assert.Equal(ShellPlaces.Tabs, Layout(760, navigation).Places);
            Assert.True(Layout(760, navigation).Phone);
        }

        Assert.Equal(ShellPlaces.Sidebar, Layout(761, Navigation.Sidebar).Places);
        Assert.Equal(ShellPlaces.TopBar, Layout(761, Navigation.TopBar).Places);
        Assert.Equal(ShellPlaces.Rail, Layout(761, Navigation.Rail).Places);
        Assert.False(Layout(761, Navigation.Rail).Phone);
    }

    [Fact]
    public void The_panel_takes_its_column_and_the_top_bar_the_title_bars_place()
    {
        Assert.Equal((248.0, 56.0), (Layout(1280, Navigation.Sidebar).Column, Layout(1280, Navigation.Sidebar).Strip));
        Assert.Equal((80.0, 56.0), (Layout(1280, Navigation.Rail).Column, Layout(1280, Navigation.Rail).Strip));
        Assert.Equal((0.0, 68.0), (Layout(1280, Navigation.TopBar).Column, Layout(1280, Navigation.TopBar).Strip));
        Assert.Equal((0.0, 56.0), (Layout(600, Navigation.TopBar).Column, Layout(600, Navigation.TopBar).Strip));

        // The pages themselves do not change: their gutters, their room for the player and their titles.
        var sidebar = Layout(1280, Navigation.Sidebar, playing: true);
        foreach (var navigation in Enum.GetValues<Navigation>())
        {
            Assert.Equal(sidebar with { Places = Layout(1280, navigation).Places }, Layout(1280, navigation, playing: true));
        }
    }

    /// <summary>The nine places' names in English, about as wide as Windows draws them.</summary>
    private static readonly double[] Names = [36, 47, 46, 42, 39, 51, 63, 67, 49];

    [Fact]
    public void The_top_bars_field_gives_up_width_first_then_the_names_fold_away_at_once()
    {
        var places = Names.Sum() + (9 * TopBarFit.AroundName) + (8 * TopBarFit.Gap);
        double Room(double field) => TopBarFit.Mark + places + 8 + field;

        Assert.Equal(new TopBarFit(TopBarForm.Names, 320), TopBarFit.For(Room(500), Names, field: true));
        Assert.Equal(new TopBarFit(TopBarForm.Names, 320), TopBarFit.For(Room(320), Names, field: true));
        Assert.Equal(new TopBarFit(TopBarForm.Names, 250), TopBarFit.For(Room(250), Names, field: true));
        Assert.Equal(new TopBarFit(TopBarForm.Names, 200), TopBarFit.For(Room(200), Names, field: true));

        // One pixel less: every name goes, and the field has all the room it wants again.
        Assert.Equal(new TopBarFit(TopBarForm.Icons, 320), TopBarFit.For(Room(199), Names, field: true));
        Assert.Equal(new TopBarFit(TopBarForm.Names, 320), TopBarFit.For(double.PositiveInfinity, Names, field: true));
    }

    [Fact]
    public void In_the_narrowest_windows_the_places_get_smaller_and_the_mark_goes()
    {
        var circles = (9 * TopBarFit.Circle) + (8 * TopBarFit.Gap);
        var small = (9 * TopBarFit.SmallCircle) + (8 * TopBarFit.Gap);
        Assert.Equal(new TopBarFit(TopBarForm.Icons, 200), TopBarFit.For(TopBarFit.Mark + circles + 8 + 200, Names, field: true));
        Assert.Equal(new TopBarFit(TopBarForm.Small, 200), TopBarFit.For(TopBarFit.Mark + small + 8 + 200, Names, field: true));
        Assert.Equal(new TopBarFit(TopBarForm.SmallAlone, 200), TopBarFit.For(small + 8 + 200, Names, field: true));

        // A 761 epx window: the bar ends before Windows' caption buttons (146), and Back, Refresh, Open Files…
        // and Settings are in it; the places all show and the field still takes a word or two.
        var bar = 761 - 12 - 146;
        var room = bar - 20 - (TopBarFit.Circle + 6) - ((3 * TopBarFit.Circle) + (2 * TopBarFit.Gap) + 8);
        var fit = TopBarFit.For(room, Names, field: true);
        Assert.Equal(TopBarForm.SmallAlone, fit.Form);
        Assert.True(fit.Field >= TopBarFit.FieldLeast);
        Assert.True(small + 8 + fit.Field <= room, $"{small + 8 + fit.Field} in {room}");
    }

    [Fact]
    public void Without_search_among_the_places_the_bar_has_no_field()
    {
        var places = Names.Sum() + (9 * TopBarFit.AroundName) + (8 * TopBarFit.Gap);
        Assert.Equal(new TopBarFit(TopBarForm.Names, 0), TopBarFit.For(TopBarFit.Mark + places, Names, field: false));
        Assert.Equal(new TopBarFit(TopBarForm.Icons, 0), TopBarFit.For(TopBarFit.Mark + places - 1, Names, field: false));
        Assert.Equal(new TopBarFit(TopBarForm.SmallAlone, 0), TopBarFit.For(10, Names, field: false));
    }

    [Fact]
    public void The_rails_circles_are_44_and_smaller_in_a_low_window()
    {
        var roomy = SidebarRows.For(900, library: 8, others: 2, foot: 2, tallest: SidebarRows.RailHeight);
        Assert.Equal(44, roomy.Height);
        Assert.False(roomy.Scrolls);

        var low = SidebarRows.For(500, library: 8, others: 2, foot: 2, tallest: SidebarRows.RailHeight);
        Assert.InRange(low.Height, SidebarRows.LeastHeight, 43);
        Assert.False(low.Scrolls);
        Assert.True(low.ListHeight + (2 * (low.Height + low.Gap)) <= 500);
    }

    [Fact]
    public void Compact_home_has_as_many_columns_as_fit_and_at_most_four_rows()
    {
        // Phones and narrow pages: one column.
        Assert.Equal((1, 4, 4), Shape(CompactGrid.For(328, 12)));
        Assert.Equal((1, 4, 4), Shape(CompactGrid.For(531, 12)));

        // Two columns need twice the least width and the gap between them.
        Assert.Equal((2, 4, 8), Shape(CompactGrid.For(532, 12)));
        Assert.Equal((3, 4, 12), Shape(CompactGrid.For(804, 40)));
        Assert.Equal((6, 4, 24), Shape(CompactGrid.For(1620, 40)));

        // A few entries stand side by side, not under each other.
        Assert.Equal((3, 1, 3), Shape(CompactGrid.For(804, 3)));
        Assert.Equal((3, 2, 5), Shape(CompactGrid.For(804, 5)));
        Assert.Equal(0, CompactGrid.For(804, 0).Shown);

        // The columns fill the width, the last one's gap reaching past it.
        Assert.Equal((804 + 12) / 3.0, CompactGrid.For(804, 40).ColumnWidth);

        static (int, int, int) Shape(CompactGrid grid) => (grid.Columns, grid.Rows, grid.Shown);
    }

    [Fact]
    public void In_a_low_window_the_artwork_gives_way_to_the_titles()
    {
        // With room: the design's sizes.
        Assert.Equal(new NowPlayingStage(380, 380), NowPlayingStage.For(1280, 700, cover: false));
        Assert.Equal(new NowPlayingStage(320, 320), NowPlayingStage.For(1000, 700, cover: false));
        Assert.Equal(new NowPlayingStage(520, 520), NowPlayingStage.For(1280, 900, cover: true));
        Assert.Equal(new NowPlayingStage(352, 352), NowPlayingStage.For(400, 900, cover: false));

        // CI's window, 928 by 655: two lines of the title, the names and the heart fit under it.
        var low = NowPlayingStage.For(928, 413, cover: false);
        Assert.Equal(277, low.Artwork);
        Assert.True(low.Artwork + NowPlayingStage.Gap + NowPlayingStage.Titles <= 413);

        // Windows' text at 130 % makes the titles higher, and the artwork gives that much more way; at 100 % none.
        Assert.Equal(0, NowPlayingStage.Larger(size => TextSizes.Shown(size, 1), 30, 15));
        var larger = NowPlayingStage.Larger(size => TextSizes.Shown(size, 1.3), 30, 15);
        Assert.InRange(larger, 10, 13);
        Assert.Equal(low.Artwork, NowPlayingStage.For(928, 413 + larger, cover: false, larger).Artwork, 1.0);

        // The lowest window: a small artwork, but words keep a column they can be read in.
        var lowest = NowPlayingStage.For(761, 298, cover: false);
        Assert.Equal((240.0, 162.0), (lowest.Column, lowest.Artwork));
        Assert.Equal(NowPlayingStage.Least, NowPlayingStage.For(761, 100, cover: false).Artwork);
    }

    [Fact]
    public void The_narrow_dock_has_room_for_all_its_buttons()
    {
        Assert.Equal(8, NowPlayingStage.TransportGap(600));
        for (var width = 380.0; width < NowPlayingStage.CompactWidth; width++)
        {
            // Shuffle, Previous, Play, Next, Repeat, then the device button and More; 386 is the least window's inside.
            var gap = NowPlayingStage.TransportGap(width);
            var buttons = 40 + 44 + 54 + 44 + 40 + (4 * gap) + (2 * (NowPlayingStage.DockSpacing + 40));
            Assert.InRange(gap, 0, 8);
            Assert.True(buttons <= width - (2 * (NowPlayingStage.DockMargin + NowPlayingStage.DockPadding)), $"at {width} the buttons need {buttons}");
        }
    }
}
