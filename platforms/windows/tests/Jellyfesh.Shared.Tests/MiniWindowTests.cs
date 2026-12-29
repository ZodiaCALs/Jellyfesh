using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// The mini player's window (ADR-0049): where its parts stand in each layout, its place on displays of
/// different scales, its edge that is dragged, when it hides at the screen's edge, and its menu. The
/// lengths and the geometry are the core's own (core/jf-window has their tests).
/// </summary>
public class MiniWindowTests
{
    private static readonly MiniWindow Card = MiniWindow.Default;

    private static readonly MiniWindow Bar = Card with
    {
        Layout = MiniPlayerLayout.Bar, Width = 400, Height = 52, Padding = 8, EndPadding = 40, Cover = 36, Gap = 10,
        Lines = MiniWindowLines.Two, Play = 32, Skip = 28, Close = 22, CloseAt = MiniWindowClose.End,
    };

    private static readonly MiniWindow Cover = Card with
    {
        Layout = MiniPlayerLayout.Cover, Width = 224, Height = 224, Padding = 0, EndPadding = 0, Inset = 12, Cover = 224, Play = 40, Skip = 32, Close = 24,
    };

    private static readonly MiniWindow Circle = Cover with
    {
        Shape = MiniPlayerShape.Capsule, Corner = 112, Inset = 34, CloseAt = MiniWindowClose.Top, Progress = MiniWindowProgress.Ring, ProgressWidth = 4,
    };

    [Fact]
    public void The_cards_lines_and_buttons_stand_beside_its_cover()
    {
        var places = MiniPlaces.Of(Card);
        Assert.Equal(new WindowRect(14, 14, 84, 84), places.Cover);

        // 12 after the cover, from its top to the buttons, and ending before Close in the corner.
        Assert.Equal(new WindowRect(110, 14, 340 - 14 - 22 - 2 - 110, 84 - 31), places.Lines);
        Assert.Equal(new WindowRect(110, 14 + 84 - 31, 29 + 31 + 29 + 8, 31), places.Buttons);
        Assert.Equal(new WindowRect(340 - 8 - 22, 8, 22, 22), places.Close);
        Assert.Equal(new WindowRect(16, 122 - 3, 340 - 32, 2), places.Progress);
        Assert.False(Overlaps(places.Lines, places.Close) || Overlaps(places.Lines, places.Buttons));
    }

    [Fact]
    public void The_bars_parts_stand_in_one_row_and_close_at_its_end()
    {
        var places = MiniPlaces.Of(Bar);
        Assert.Equal(new WindowRect(8, 8, 36, 36), places.Cover);
        Assert.Equal(new WindowRect(400 - 40 - 96, 10, 96, 32), places.Buttons);
        Assert.Equal(new WindowRect(54, 0, 264 - 10 - 54, 52), places.Lines);

        // In the room the core left after the buttons, 4 from them.
        Assert.Equal(new WindowRect(400 - 40 + 4, 15, 22, 22), places.Close);
        Assert.False(Overlaps(places.Lines, places.Buttons) || Overlaps(places.Buttons, places.Close));
    }

    [Fact]
    public void Over_a_cover_the_buttons_are_centred_at_its_bottom_and_a_circle_has_close_at_its_top()
    {
        var places = MiniPlaces.Of(Cover);
        Assert.Equal(new WindowRect(0, 0, 224, 224), places.Cover);
        Assert.Equal(new WindowRect((224 - 112) / 2, 224 - 12 - 40, 112, 40), places.Buttons);
        Assert.Equal(new WindowRect(224 - 12 - 24, 12, 24, 24), places.Close);
        Assert.Equal(places.Buttons.Y - 8, places.Lines.Y + places.Lines.Height);

        places = MiniPlaces.Of(Circle);
        Assert.Equal(new WindowRect(100, 10, 24, 24), places.Close);
        Assert.Equal(default, places.Progress); // the ring is the circle's own edge
    }

    [Fact]
    public void A_line_that_has_no_room_at_Windows_own_text_size_goes_and_never_the_title()
    {
        MiniWindowLines At(MiniWindow window, double factor) => MiniPlaces.LinesIn(window, size => TextSizes.Shown(size, factor));

        // The core's rooms hold all of its lines, at the height every app gives them.
        Assert.Equal(MiniWindowLines.Three, At(Card, 1));
        Assert.Equal(MiniWindowLines.Two, At(Bar with { Lines = MiniWindowLines.Two }, 1));

        // Text at 130 %: the line being sung takes the artist's place. Larger still, the title alone.
        Assert.Equal(MiniWindowLines.Two, At(Card, 1.3));
        Assert.Equal(MiniWindowLines.Three, At(Card with { Lyrics = false }, 1.3));
        Assert.Equal(MiniWindowLines.One, At(Card, 2.25));

        // Never more than the core says, and over a cover they have the room they want.
        Assert.Equal(MiniWindowLines.One, At(Bar with { Lines = MiniWindowLines.One }, 1));
        Assert.Equal(Cover.Lines, At(Cover, 2.25));
    }

    [Fact]
    public void Windows_text_size_makes_small_type_larger_than_large_type()
    {
        Assert.Equal(14, TextSizes.Shown(14, 1));
        Assert.Equal(17.25, TextSizes.Shown(14, 1.3), 0.01);
        Assert.Equal(42.39, TextSizes.Shown(40, 1.3), 0.01);
        Assert.Equal(1000, TextSizes.Shown(1000, 2.25));
    }

    // ---- its place ----

    private static readonly DesktopDisplay Laptop = new(new(0, 0, 2880, 1800), new(0, 0, 2880, 1728), 1.5);
    private static readonly DesktopDisplay Monitor = new(new(2880, 0, 1920, 1080), new(2880, 0, 1920, 1040), 1);

    [Fact]
    public void Displays_of_different_scales_are_measured_at_the_scale_of_the_one_the_window_is_on()
    {
        var core = new FakeCore();
        WindowRect asked = default;
        IReadOnlyList<WindowScreen> screens = [];
        core.Dock = (window, all) =>
        {
            (asked, screens) = (window, all);
            return new WindowDock(WindowEdge.Left, window with { X = 8 }, window with { X = -window.Width }, new WindowRect(0, 60, 12, 72));
        };
        var desktop = new MiniDesktop(core, [Laptop, Monitor]);

        // On the laptop at 150 %: its lengths are the core's, and the monitor still begins where the laptop ends.
        var dock = desktop.Dock(new(6, 90, 510, 183));
        Assert.Equal(1.5, desktop.ScaleAt(new(6, 90, 510, 183)));
        Assert.Equal(new WindowRect(4, 60, 340, 122), asked);
        Assert.Equal(new WindowRect(0, 0, 1920, 1200), screens[0].Bounds);
        Assert.Equal(new WindowRect(0, 0, 1920, 1152), screens[0].Work);
        Assert.Equal(1920, screens[1].Bounds.X);
        Assert.Equal(1280, screens[1].Bounds.Width);

        // … and its answer in the displays' own pixels.
        Assert.Equal(new MiniDock(WindowEdge.Left, new(12, 90, 510, 183), new(-510, 90, 510, 183), new(0, 90, 18, 108)), dock);

        // On the monitor at 100 % the same space is the monitor's.
        desktop.Dock(new(3000, 10, 340, 122));
        Assert.Equal(new WindowRect(3000, 10, 340, 122), asked);
        Assert.Equal(new WindowRect(2880, 0, 1920, 1080), screens[1].Bounds);
        Assert.Equal(2880, screens[0].Bounds.Width);
    }

    [Fact]
    public void The_window_belongs_to_the_display_it_shares_most_with_or_the_nearest()
    {
        var desktop = new MiniDesktop(new FakeCore(), [Laptop, Monitor]);
        Assert.Equal(1.5, desktop.ScaleAt(new(2700, 100, 340, 122)));
        Assert.Equal(1, desktop.ScaleAt(new(2800, 100, 340, 122)));
        Assert.Equal(1, desktop.ScaleAt(new(5000, 100, 340, 122)));
        Assert.True(desktop.Shows(new(4700, 100, 340, 122)));
        Assert.False(desktop.Shows(new(5000, 100, 340, 122)));
        Assert.Equal(1, new MiniDesktop(new FakeCore(), []).ScaleAt(new(0, 0, 340, 122)));
    }

    [Fact]
    public void It_opens_at_the_top_corner_the_first_time_and_where_it_was_after_that()
    {
        var desktop = new MiniDesktop(new FakeCore(), [Laptop, Monitor]);
        Assert.Equal(new PixelRect(2880 - 510 - 36, 36, 510, 183), desktop.FirstPlace(Card, Laptop));

        // Where it was, at the size it had: to the pixel.
        Assert.Equal(new PixelRect(301, 77, 510, 183), desktop.Resized(new(301, 77, 510, 183), Card));

        // Another size: the core says where to.
        Assert.Equal(new PixelRect(301, 77, 600, 78), desktop.Resized(new(301, 77, 510, 183), Bar));
    }

    // ---- its edge ----

    [Fact]
    public void Its_edge_is_six_wide_and_its_corners_change_both_sides()
    {
        MiniEdge? At(double x, double y) => MiniEdge.At(x, y, 340, 122, 16);
        Assert.Equal(new MiniEdge(-1, 0), At(3, 60));
        Assert.Equal(new MiniEdge(1, 0), At(337, 60));
        Assert.Equal(new MiniEdge(0, -1), At(170, 2));
        Assert.Equal(new MiniEdge(0, 1), At(170, 119));
        Assert.Equal(new MiniEdge(1, 1), At(334, 116));
        Assert.Null(At(170, 60));
        Assert.Null(At(8, 60));
        Assert.Null(At(1, 1)); // outside the rounded corner

        // On a circle the edge follows the circle.
        Assert.Equal(new MiniEdge(1, 0), MiniEdge.At(221, 112, 224, 224, 112));
        Assert.Null(MiniEdge.At(200, 24, 224, 224, 112));
    }

    [Fact]
    public void Dragging_a_side_moves_that_side_only()
    {
        Assert.Equal((360.0, 122.0), new MiniEdge(1, 0).Size(340, 122, 20, 9, square: false));
        Assert.Equal((320.0, 131.0), new MiniEdge(-1, 1).Size(340, 122, 20, 9, square: false));
        Assert.Equal((234.0, 234.0), new MiniEdge(1, 0).Size(224, 224, 10, 50, square: true));
        Assert.Equal((214.0, 214.0), new MiniEdge(0, -1).Size(224, 224, 50, 10, square: true));

        // The other side stays where it is; the middle does where nothing is dragged.
        var start = new PixelRect(100, 100, 340, 122);
        Assert.Equal(new PixelRect(80, 100, 360, 122), new MiniEdge(-1, 0).Place(start, 360, 122));
        Assert.Equal(new PixelRect(100, 90, 340, 132), new MiniEdge(1, -1).Place(start, 340, 132));
        Assert.Equal(new PixelRect(95, 100, 350, 132), new MiniEdge(0, 1).Place(start, 350, 132));
    }

    // ---- hiding at the screen's edge ----

    private static EdgeHiding Hiding() => new(hideDelayMs: 600, showDelayMs: 80);

    [Fact]
    public void It_hides_a_while_after_the_pointer_has_left_it_and_comes_back_at_its_tab()
    {
        var hiding = Hiding();
        Assert.Null(hiding.Due); // clear of the edges
        hiding.Dragged = true;
        hiding.Docked = true;
        Assert.Null(hiding.Due);
        hiding.Dragged = false; // dropped there
        Assert.Equal(new EdgeDue(EdgeStep.Hide, 600), hiding.Due);
        hiding.Pointed = true;
        Assert.Null(hiding.Due);
        hiding.Pointed = false;
        hiding.Take(EdgeStep.Hide);
        Assert.True(hiding.Hidden);
        Assert.Null(hiding.Due);
        hiding.Pointed = true; // on the tab
        Assert.Equal(new EdgeDue(EdgeStep.Show, 80), hiding.Due);
        hiding.Take(EdgeStep.Show);
        Assert.False(hiding.Hidden);
        Assert.Equal(new EdgeDue(EdgeStep.Hide, 600), hiding.Due); // until the pointer comes on the window
    }

    [Fact]
    public void At_an_edge_it_came_to_by_itself_it_shows_until_the_person_has_been_at_it()
    {
        // Opened where it was the last time, at an edge: it shows, and hides once the pointer has been on it and left.
        var opened = Hiding();
        opened.Docked = true;
        Assert.Null(opened.Due);
        opened.Pointed = true;
        opened.Pointed = false;
        Assert.Equal(new EdgeDue(EdgeStep.Hide, 600), opened.Due);

        // Its display went, and its new place is at an edge as well: it shows there first, also when it was hidden.
        opened.Moved();
        Assert.Null(opened.Due);
        opened.Focused = true;
        opened.Focused = false;
        Assert.Equal(new EdgeDue(EdgeStep.Hide, 600), opened.Due);
        opened.Take(EdgeStep.Hide);
        Assert.Null(opened.Due);
        opened.Moved();
        Assert.Equal(new EdgeDue(EdgeStep.Show, 0), opened.Due);
        opened.Take(EdgeStep.Show);
        Assert.Null(opened.Due);
    }

    [Fact]
    public void It_stays_while_its_menu_is_open_the_keyboard_is_in_it_or_it_is_dragged()
    {
        foreach (var hold in new Action<EdgeHiding>[] { h => h.MenuOpen = true, h => h.Focused = true, h => h.Dragged = true })
        {
            var hiding = Hiding();
            hiding.Docked = true;
            hiding.Pointed = true;
            hiding.Pointed = false;
            Assert.NotNull(hiding.Due);
            hold(hiding);
            Assert.Null(hiding.Due);
        }

        // Hidden, it shows at once when its edge goes, or when the keyboard comes to it.
        var hidden = Hiding();
        hidden.Docked = true;
        hidden.Take(EdgeStep.Hide);
        hidden.Focused = true;
        Assert.Equal(new EdgeDue(EdgeStep.Show, 0), hidden.Due);
        hidden.Focused = false;
        hidden.Docked = false;
        Assert.Equal(new EdgeDue(EdgeStep.Show, 0), hidden.Due);
    }

    // ---- what it says, and its menu ----

    [Fact]
    public void It_shows_the_look_s_window_and_its_size_while_the_edge_is_dragged()
    {
        using var h = new AppHarness().Started();
        var mini = h.App.MiniWindow;
        Assert.Equal(Card, mini.Window);

        h.Emit(new CoreEvent.Look(LookState.Default with { Version = 9, MiniWindow = Bar }));
        Assert.Equal(Bar, mini.Window);

        // Dragged: the nearest size the layout can have; kept as Custom when the person lets go.
        Assert.Equal(500, mini.Drag(500, 60).Width);
        Assert.Equal((500f, 92f), (mini.Window.Width, mini.Window.Height)); // the fake's limits are the card's
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings);
        mini.EndDrag();
        var kept = Assert.IsType<CoreCommand.SetSettings>(h.Core.Sent[^1]).Settings.MiniPlayer!;
        Assert.Equal((MiniPlayerSize.Custom, 500u, 92u), (kept.Size, kept.Width, kept.Height));
    }

    [Fact]
    public void Let_go_it_keeps_the_size_it_was_dragged_to_until_the_core_s_window_comes()
    {
        using var h = new AppHarness().Started();
        var mini = h.App.MiniWindow;
        h.Emit(new CoreEvent.Look(LookState.Default with { Version = 9, MiniWindow = Card }));
        var shown = new List<(float, float)>();
        mini.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(MiniWindowViewModel.Window))
            {
                shown.Add((mini.Window.Width, mini.Window.Height));
            }
        };

        // A look that comes meanwhile, the next song's colours, does not take the window out of the person's hand.
        mini.Drag(400, 142);
        h.Emit(new CoreEvent.Look(LookState.Default with { Version = 10, MiniWindow = Card }));
        Assert.Equal((400f, 142f), (mini.Window.Width, mini.Window.Height));

        mini.EndDrag();
        Assert.Equal((400f, 142f), (mini.Window.Width, mini.Window.Height));
        h.Emit(new CoreEvent.Look(LookState.Default with { Version = 11, MiniWindow = Card with { Width = 400, Height = 142 } }));
        Assert.Equal((400f, 142f), (mini.Window.Width, mini.Window.Height));
        Assert.All(shown, size => Assert.Equal((400f, 142f), size)); // never the old size in between

        // From then on it is the core's again.
        h.Emit(new CoreEvent.Look(LookState.Default with { Version = 12, MiniWindow = Bar }));
        Assert.Equal(Bar, mini.Window);
    }

    [Fact]
    public void Dragged_back_to_the_size_it_was_dragged_to_before_it_asks_for_nothing()
    {
        using var h = new AppHarness().Started();
        var mini = h.App.MiniWindow;
        var kept = MiniPlayerSettings.Default with { Size = MiniPlayerSize.Custom, Width = 400, Height = 142 };
        var window = Card with { Width = 400, Height = 142 };
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { MiniPlayer = kept }));
        h.Emit(new CoreEvent.Look(LookState.Default with { Version = 9, MiniWindow = window }));
        var sent = h.Core.Sent.Count;
        mini.Drag(500, 160);
        mini.Drag(400, 142);
        mini.EndDrag();
        Assert.Equal(sent, h.Core.Sent.Count);
        Assert.Equal(window, mini.Window); // nothing comes that would end what the drag showed
    }

    [Fact]
    public void Its_lines_are_the_title_and_the_artist_on_one_where_there_is_room_for_one_only()
    {
        using var h = new AppHarness().Started();
        h.Emit(new CoreEvent.NowPlaying(new NowPlayingInfo(4, new TrackRef.Library(1), "/a.flac", "Harbour Lights", "Glass Harbour", null, null, null, null)));
        var mini = h.App.MiniWindow;
        Assert.Equal(("Harbour Lights", "Glass Harbour"), (mini.FirstLine, mini.SecondLine));
        h.Emit(new CoreEvent.Look(LookState.Default with { Version = 9, MiniWindow = Bar with { Lines = MiniWindowLines.One } }));
        Assert.Equal("Harbour Lights · Glass Harbour", mini.FirstLine);
        Assert.Equal("Harbour Lights, Glass Harbour", mini.Song);
    }

    [Fact]
    public void Its_menu_changes_one_setting_each()
    {
        using var h = new AppHarness().Started();
        var mini = h.App.MiniWindow;
        MiniPlayerSettings Kept() => Assert.IsType<CoreCommand.SetSettings>(h.Core.Sent[^1]).Settings.MiniPlayer!;

        mini.ChooseLayoutCommand.Execute(MiniPlayerLayout.Cover);
        Assert.Equal(MiniPlayerSettings.Default with { Layout = MiniPlayerLayout.Cover }, Kept());
        mini.ChooseShapeCommand.Execute(MiniPlayerShape.Capsule);
        Assert.Equal(MiniPlayerSettings.Default with { Shape = MiniPlayerShape.Capsule }, Kept());
        mini.ChooseSizeCommand.Execute(MiniPlayerSize.Large);
        Assert.Equal(MiniPlayerSettings.Default with { Size = MiniPlayerSize.Large }, Kept());
        mini.ToggleKeepOnTopCommand.Execute(null);
        Assert.Equal(MiniPlayerSettings.Default with { KeepOnTop = false }, Kept());
        mini.ToggleLyricsLineCommand.Execute(null);
        Assert.Equal(MiniPlayerSettings.Default with { ShowLyricsLine = false }, Kept());

        // The one in use, chosen again, sends nothing.
        var sent = h.Core.Sent.Count;
        mini.ChooseSizeCommand.Execute(MiniPlayerSize.Medium);
        Assert.Equal(sent, h.Core.Sent.Count);
    }

    [Fact]
    public void Hiding_at_the_edge_is_pros_and_opens_its_sheet_without()
    {
        using var h = new AppHarness().Started();
        var mini = h.App.MiniWindow;
        var sheets = 0;
        h.App.Pro.SheetRequested += () => sheets++;
        Assert.True(h.App.MiniPlayer.HideAtEdge); // the setting's default
        Assert.False(mini.HideAtEdge);
        Assert.True(mini.HideAtEdgeNeedsPro);
        mini.SetHideAtEdge(true);
        Assert.Equal(1, sheets);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings);

        h.Emit(new CoreEvent.Pro(ProState.Initial with { Version = 1, Active = true }));
        Assert.True(mini.HideAtEdge);
        mini.SetHideAtEdge(false);
        Assert.False(Assert.IsType<CoreCommand.SetSettings>(h.Core.Sent[^1]).Settings.MiniPlayer!.HideAtEdge);
    }

    private static bool Overlaps(WindowRect a, WindowRect b) =>
        a.X < b.X + b.Width && b.X < a.X + a.Width && a.Y < b.Y + b.Height && b.Y < a.Y + a.Height;
}
