using System.Text.Json;
using Jellyfesh.Interop;
using Jellyfesh.Tests.Support;
using Xunit;
using F = Jellyfesh.Ffi;
using M = Jellyfesh.Core;

namespace Jellyfesh.Tests;

/// <summary>The v0.1.2 contract (docs/core-api.md): the layouts, the mini player's window, the two guides' flags and the lyrics' settings.</summary>
public class V012MappingTests
{
    private static List<T> Events<T>(string type)
        where T : M.CoreEvent
    {
        using var contract = Contract.Read("ffi-types.json");
        return contract.RootElement.GetProperty("samples").EnumerateArray()
            .Where(s => s.GetProperty("name").GetString() == "Event")
            .Select(s => s.GetProperty("json"))
            .Where(j => j.GetProperty("type").GetString() == type)
            .Select(j => Assert.IsType<T>(FfiMapping.ToModel(j.Deserialize(F.JellyfeshJsonContext.Default.Event)!)))
            .ToList();
    }

    [Fact]
    public void Every_new_setting_reaches_the_core_and_comes_back()
    {
        var settings = M.AppSettings.Default with
        {
            PluginGuideSeen = true,
            OpeningAnimation = false,
            LyricsGradual = false,
        };
        foreach (var navigation in Enum.GetValues<M.Navigation>())
        {
            foreach (var home in Enum.GetValues<M.HomeLayout>())
            {
                var sent = settings with { Navigation = navigation, HomeLayout = home };
                var json = JsonSerializer.Serialize(FfiMapping.ToFfi(new M.CoreCommand.TrySettings(sent)), F.JellyfeshJsonContext.Default.Command);
                Assert.Contains($"\"navigation\":\"{navigation}\",\"home_layout\":\"{home}\",\"lyrics_gradual\":false", json, StringComparison.Ordinal);
                Assert.Contains("\"plugin_guide_seen\":true,\"opening_animation\":false", json, StringComparison.Ordinal);
                var command = Assert.IsType<F.Command.TrySettings>(JsonSerializer.Deserialize(json, F.JellyfeshJsonContext.Default.Command));
                var back = FfiMapping.ToModel(command.Settings);
                Assert.Equal(sent with { Eq = back.Eq }, back);
            }
        }
    }

    [Fact]
    public void Settings_saved_before_v012_read_with_the_defaults()
    {
        var defaults = M.AppSettings.Default;
        Assert.Equal(
            (false, true, M.Navigation.Sidebar, M.HomeLayout.Shelves, true),
            (defaults.PluginGuideSeen, defaults.OpeningAnimation, defaults.Navigation, defaults.HomeLayout, defaults.LyricsGradual));

        // The binding fills in what an older record leaves out with the core's own defaults.
        var ffi = FfiMapping.ToFfi(defaults);
        Assert.Equal(new F.MiniPlayerSettings(), ffi.MiniPlayer);
        Assert.Equal(M.MiniPlayerSettings.Default, FfiMapping.ToModel(new F.MiniPlayerSettings()));
    }

    [Fact]
    public void The_mini_players_settings_go_both_ways()
    {
        foreach (var layout in Enum.GetValues<M.MiniPlayerLayout>())
        {
            foreach (var shape in Enum.GetValues<M.MiniPlayerShape>())
            {
                foreach (var size in Enum.GetValues<M.MiniPlayerSize>())
                {
                    var mini = new M.MiniPlayerSettings(false, true, false, true, layout, shape, size, 512, 190, HideAtEdge: false);
                    var ffi = FfiMapping.ToFfi(mini);
                    Assert.Equal((layout.ToString(), shape.ToString(), size.ToString()), (ffi.Layout.ToString(), ffi.Shape.ToString(), ffi.Size.ToString()));
                    Assert.Equal(mini, FfiMapping.ToModel(ffi));
                }
            }
        }
    }

    [Fact]
    public void The_look_has_the_mini_players_window()
    {
        var looks = Events<M.CoreEvent.Look>("Look").Select(l => l.State).ToList();
        Assert.Equal(M.MiniWindow.Default, looks.Single(l => !l.Customized).MiniWindow);

        var window = looks.Single(l => l.Customized).MiniWindow!;
        Assert.Equal((M.MiniPlayerLayout.Bar, M.MiniPlayerShape.Capsule, 560f, 72f), (window.Layout, window.Shape, window.Width, window.Height));
        Assert.Equal(new M.MiniWindowLimits(260, 40, 960, 88, false), window.Limits);
        Assert.Equal((36f, 8f, 44f, 56f, 28f, 14f), (window.Corner, window.Padding, window.EndPadding, window.Cover, window.CoverCorner, window.Gap));
        Assert.Equal((M.MiniWindowLines.Two, false, false, M.MiniWindowClose.End, M.MiniWindowProgress.Line), (window.Lines, window.Lyrics, window.LyricsLine, window.CloseAt, window.Progress));
        Assert.Equal((18f, 16f, 17f, 45f, 41f, 18f, 22f), (window.Title, window.Second, window.Lyric, window.Play, window.Skip, window.Glyph, window.Close));
        Assert.Equal((2f, 36f, true, 1.5f, 1.15f), (window.ProgressWidth, window.ProgressInset, window.HideAtEdge, window.CornerScale, window.TextScale));

        // It goes back as it came, to be made again at another size.
        Assert.Equal(window, FfiMapping.ToModel(FfiMapping.ToFfi(window)));
        var circle = window with { Layout = M.MiniPlayerLayout.Cover, Lines = M.MiniWindowLines.One, CloseAt = M.MiniWindowClose.Top, Progress = M.MiniWindowProgress.Ring };
        Assert.Equal(circle, FfiMapping.ToModel(FfiMapping.ToFfi(circle)));
    }

    [Fact]
    public void Where_the_window_hides_maps_with_its_edge()
    {
        foreach (var edge in Enum.GetValues<F.WindowEdge>())
        {
            var dock = FfiMapping.ToModel(new F.WindowDock(edge, new F.WindowRect(8, 300, 340, 122), new F.WindowRect(-340, 300, 340, 122), new F.WindowRect(0, 325, 12, 72)));
            Assert.Equal(edge.ToString(), dock.Edge.ToString());
            Assert.Equal((new M.WindowRect(8, 300, 340, 122), new M.WindowRect(-340, 300, 340, 122), new M.WindowRect(0, 325, 12, 72)), (dock.Shown, dock.Hidden, dock.Tab));
        }

        var screen = new M.WindowScreen(new M.WindowRect(0, 0, 1920, 1080), new M.WindowRect(0, 0, 1920, 1032));
        Assert.Equal(new F.WindowScreen(new F.WindowRect(0, 0, 1920, 1080), new F.WindowRect(0, 0, 1920, 1032)), FfiMapping.ToFfi(screen));
    }

    [Fact]
    public void A_trial_names_the_layouts_and_the_gradual_change()
    {
        var changes = Events<M.CoreEvent.Trial>("Trial").Select(t => t.State.Changes).ToList();
        Assert.Contains(changes, c => c.Contains(M.TrialChange.LyricsGradual) && c.Contains(M.TrialChange.Navigation) && c.Contains(M.TrialChange.HomeLayout));

        // Between them the samples name every change there is, and none reads as another one.
        Assert.Equal(Enum.GetValues<M.TrialChange>(), changes.SelectMany(c => c).Distinct().Order());
        Assert.All(Enum.GetValues<F.TrialChange>(), c => Assert.Equal(c.ToString(), Trial(c).ToString()));
    }

    private static M.TrialChange Trial(F.TrialChange change) =>
        FfiMapping.ToModel(new F.TrialSnapshot(1, true, [change], null, null, false, false)).Changes.Single();

    [Fact]
    public void The_look_lists_the_shortcut_keys()
    {
        // Each key as the core shows it here; what is held and the key by itself are for the Mac's menus.
        var look = Events<M.CoreEvent.Look>("Look")[0].State;
        Assert.Equal(
            [
                new M.Shortcut(M.ShortcutCommand.Like, M.ShortcutGroup.Playback, [new M.ShortcutChord("Ctrl+Cmd+Shift+K", ["\u2303", "\u21e7", "\u2318", "K"], WhileTyping: true)], Changed: true),
                new M.Shortcut(M.ShortcutCommand.Back, M.ShortcutGroup.Go, [new M.ShortcutChord("Esc", ["Esc"], WhileTyping: false), new M.ShortcutChord("Alt+Left", ["Alt", "\u2190"], WhileTyping: false)], Changed: false),
                new M.Shortcut(M.ShortcutCommand.Queue, M.ShortcutGroup.View, [], Changed: false),
            ],
            look.Shortcuts!);
        Assert.Empty(FfiMapping.ToModel(FfiLook() with { Shortcuts = null }).Shortcuts!);
    }

    [Fact]
    public void Every_shortcut_command_and_reason_has_the_cores_name()
    {
        Assert.Equal(Enum.GetNames<F.ShortcutCommand>(), Enum.GetNames<M.ShortcutCommand>()); // in the same order: the one to show them in
        Assert.Equal(Enum.GetNames<F.ShortcutGroup>(), Enum.GetNames<M.ShortcutGroup>());
        Assert.All(Enum.GetValues<F.ShortcutCommand>(), c => Assert.Equal(c, FfiMapping.ToFfi(FfiMapping.ToModel(c))));
        foreach (var reason in Enum.GetValues<F.ShortcutRefusal>())
        {
            var answer = Assert.IsType<M.ShortcutAnswer.Refused>(FfiMapping.ToModel(new F.ShortcutAnswer.Refused(null, reason)));
            Assert.Equal(reason == F.ShortcutRefusal.Browser ? "System" : reason.ToString(), answer.Reason.ToString());
        }
    }

    private static F.LookSnapshot FfiLook()
    {
        using var contract = Contract.Read("ffi-types.json");
        var look = contract.RootElement.GetProperty("samples").EnumerateArray()
            .Where(s => s.GetProperty("name").GetString() == "Event")
            .Select(s => s.GetProperty("json"))
            .First(j => j.GetProperty("type").GetString() == "Look");
        return Assert.IsType<F.Event.Look>(look.Deserialize(F.JellyfeshJsonContext.Default.Event)).Snapshot;
    }
}
