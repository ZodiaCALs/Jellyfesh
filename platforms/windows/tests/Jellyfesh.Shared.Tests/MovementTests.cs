using System.Text.Json;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Tests.Support;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// Movement (ADR-0056; docs/ui.md, "Movement"): what Lively, Calm and Off come to, the springs, and each row of the table,
/// held to tests/contract/movement.json, to design/tokens.json and to the rules that keep it quick.
/// </summary>
public class MovementTests
{
    private static readonly Moving[] Levels = [Moving.Nothing, Moving.Fades, Moving.Calm, Moving.Lively];

    /// <summary>Everything that comes or goes, by the row of the table it is for.</summary>
    private static Dictionary<string, Passage> Passages(Moving moving) => new()
    {
        ["a place further down"] = Movement.PlaceComes(moving, further: true),
        ["a place further up"] = Movement.PlaceComes(moving, further: false),
        ["back"] = Movement.BackComes(moving),
        ["what leaves"] = Movement.Leaves(moving),
        ["a section towards the end"] = Movement.SectionComes(moving, further: true),
        ["a section towards the start"] = Movement.SectionComes(moving, further: false),
        ["the section left"] = Movement.SectionLeaves(moving, further: true),
        ["a list's first row"] = Movement.Cascade(moving, 0, cover: false),
        ["a list's first cover"] = Movement.Cascade(moving, 0, cover: true),
        ["a new row"] = Movement.RowComes(moving),
        ["a cover's Play button"] = Movement.PlayComes(moving),
        ["what a row shows under the pointer"] = Movement.Pointed(moving),
        ["a menu"] = Movement.MenuComes(moving),
        ["a sheet"] = Movement.SheetComes(moving),
        ["a sheet that closes"] = Movement.SheetLeaves(moving),
        ["a notice"] = Movement.NoticeComes(moving),
        ["a notice that goes"] = Movement.NoticeLeaves(moving),
        ["a part of the stage"] = Movement.StageComes(moving, 0),
        ["Now Playing"] = Movement.NowPlayingComes(moving),
        ["Now Playing closing"] = Movement.NowPlayingLeaves(moving),
        ["the next song"] = Movement.SongComes(moving, forward: true),
        ["the song before it"] = Movement.SongLeaves(moving, forward: true),
        ["its names"] = Movement.NamesCome(moving, forward: true),
        ["the player"] = Movement.PlayerComes(moving, 90),
        ["the player when the queue ends"] = Movement.PlayerLeaves(moving, 90),
        ["the mini player"] = Movement.WindowComes(moving),
        ["what was loading"] = Movement.Arrives(moving),
    };

    private static Dictionary<string, Pace> Paces(Moving moving) => new()
    {
        ["the mark"] = Movement.Mark(moving),
        ["a row"] = Movement.Row(moving),
        ["a press"] = Movement.Press(moving).Pace,
        ["a cover pointed at"] = Movement.Hover(moving).Pace,
        ["a heart"] = Movement.Pop(moving),
        ["play and pause"] = Movement.Turn(moving),
        ["a cover that grows into its page"] = Movement.Cover(moving),
        ["the artwork paused"] = Movement.Paused(moving),
        ["a number"] = Movement.Runs(moving),
        ["colours"] = Movement.Colours(moving),
    };

    [Fact]
    public void What_moves_is_what_the_contract_says()
    {
        using var contract = Contract.Read("movement.json");
        var rows = contract.RootElement.GetProperty("allowed").EnumerateArray().ToList();
        Assert.Equal(24, rows.Count);
        foreach (var row in rows)
        {
            bool Is(string name) => row.GetProperty(name).GetBoolean();
            var animations = Enum.Parse<Animations>(row.GetProperty("animations").GetString()!, ignoreCase: true);
            var expected = row.GetProperty("movement").GetString() switch
            {
                "lively" => Moving.Lively,
                "calm" => Moving.Calm,
                "fades" => Moving.Fades,
                _ => Moving.Nothing,
            };
            Assert.Equal(expected, Movement.Of(animations, Is("system_less"), Is("system_none"), Is("reduce_effects")));
        }
    }

    [Fact]
    public void The_springs_are_the_contracts()
    {
        using var contract = Contract.Read("movement.json");
        foreach (var said in contract.RootElement.GetProperty("springs").EnumerateArray())
        {
            var spring = said.GetProperty("name").GetString() == "standard" ? Spring.Standard : Spring.Snappy;
            Assert.Equal(said.GetProperty("response_ms").GetDouble(), spring.Response);
            Assert.Equal(said.GetProperty("bounce").GetDouble(), spring.Bounce, 6);
            Assert.Equal(said.GetProperty("damping_ratio").GetDouble(), spring.Damping, 6);
            Assert.InRange(spring.Settles() - said.GetProperty("settles_ms").GetDouble(), -2, 2);
            foreach (var at in said.GetProperty("at").EnumerateArray())
            {
                Assert.InRange(spring.At(at[0].GetDouble()) - at[1].GetDouble(), -0.002, 0.002);
            }
        }
    }

    /// <summary>Where a mark that turns round is by now.</summary>
    [Fact]
    public void A_pace_says_how_far_it_has_come()
    {
        Assert.Equal((0, 1), (Pace.In(200).At(0), Pace.In(200).At(200)));
        Assert.InRange(Pace.In(200).At(100), 0.9, 1); // Fluid starts quickly
        Assert.InRange(Pace.In(200, MotionCurve.Exit).At(100), 0.2, 0.5);
        Assert.Equal(Spring.Standard.At(120), Pace.On(Spring.Standard).At(120));
        Assert.Equal(1, Pace.AtOnce.At(0));
    }

    /// <summary>The compositor gets key frames: the spring from 0 to 1, past it on the way, and at rest at the end.</summary>
    [Fact]
    public void A_spring_as_key_frames_starts_and_ends_at_rest_and_is_the_spring_between_them()
    {
        foreach (var (spring, within) in new[] { (Spring.Standard, 0.0035), (Spring.Snappy, 0.0035), (new Spring(340, 0), 0.006) })
        {
            var curves = spring.Curves();
            Assert.Equal((1, 1), (curves[^1].Time, curves[^1].At));
            Assert.InRange(curves.Count, 8, 14);
            Assert.Equal(curves.OrderBy(c => c.Time), curves);
            Assert.Equal(spring.Bounce > 0, curves.Any(c => c.At > 1));
            var (from, began) = (0.0, 0.0);
            foreach (var (time, at, curve) in curves)
            {
                for (var share = 0.0; share <= 1; share += 0.05)
                {
                    var drawn = from + ((at - from) * (curve?.Ease(share) ?? share));
                    Assert.InRange(drawn - spring.At((began + ((time - began) * share)) * spring.Settles()), -within, within);
                }

                (from, began) = (at, time);
            }
        }
    }

    [Fact]
    public void The_values_are_the_tokens()
    {
        using var tokens = JsonDocument.Parse(File.ReadAllText(Contract.PathOf("design", "tokens.json")));
        double Token(string group, string key)
        {
            var value = tokens.RootElement.GetProperty(group).GetProperty(key).GetProperty("$value");
            return value.ValueKind == JsonValueKind.Number ? value.GetDouble() : value.GetProperty("value").GetDouble();
        }

        foreach (var (group, key, value) in new (string, string, double)[]
        {
            ("movement", "response", Spring.Standard.Response), ("movement", "bounce", Spring.Standard.Bounce),
            ("movement", "snappy-response", Spring.Snappy.Response), ("movement", "snappy-bounce", Spring.Snappy.Bounce),
            ("movement", "fade", Movement.Fade), ("movement", "fade-out", Movement.FadeOut),
            ("movement", "page-rise", Movement.PageRise), ("movement", "section-shift", Movement.SectionShift),
            ("movement", "section-shift-calm", Movement.SectionShiftCalm), ("movement", "cascade-step", Movement.CascadeStep),
            ("movement", "cascade-rows", Movement.CascadeRows), ("movement", "cascade-rise", Movement.CascadeRise),
            ("movement", "cascade-scale", Movement.CascadeScale), ("movement", "press-scale", Movement.PressScale),
            ("movement", "press-scale-calm", Movement.PressScaleCalm), ("movement", "hover-lift", Movement.HoverLift),
            ("movement", "hover-scale", Movement.HoverScale), ("movement", "hover-lift-calm", Movement.HoverLiftCalm),
            ("movement", "pop-scale", Movement.PopScale), ("movement", "sheet-scale", Movement.SheetScale),
            ("movement", "sheet-rise", Movement.SheetRise), ("movement", "stage-step", Movement.StageStep),
            ("movement", "stage-rise", Movement.StageRise), ("movement", "song-shift", Movement.SongShift),
            ("movement", "song-scale", Movement.SongScale), ("movement", "notice-shift", Movement.NoticeShift),
            ("movement", "drag-scale", Movement.DragScale),
            ("switching", "page-in", Movement.PageIn), ("switching", "page-back", Movement.PageBack),
            ("switching", "pane", Movement.Pane), ("switching", "popup", Movement.Popup),
            ("switching", "now-playing-open", Movement.NowPlayingOpen), ("switching", "now-playing-close", Movement.NowPlayingClose),
            ("motion", "dur-0", Movement.Dur0), ("motion", "dur-1", Movement.Dur1), ("motion", "dur-3", Movement.Dur3), ("motion", "dur-4", Movement.Dur4),
        })
        {
            Assert.True(Token(group, key) == value, $"{group}.{key} is {Token(group, key)}, not {value}");
        }

        var player = tokens.RootElement.GetProperty("player");
        Assert.Equal($"Deeper {Movement.NowPlayingOpen} ms", player.GetProperty("open-now-playing").GetProperty("$value").GetString());
        Assert.Equal($"Back {Movement.NowPlayingClose} ms", player.GetProperty("close-now-playing").GetProperty("$value").GetString());
    }

    [Fact]
    public void Off_moves_nothing_and_less_movement_only_fades()
    {
        Assert.All(Passages(Moving.Nothing), p => Assert.True(p.Value == Passage.AtOnce, p.Key));
        Assert.All(Paces(Moving.Nothing), p => Assert.True(p.Value.IsAtOnce, p.Key));

        // ADR-0045: a fade of its own length, at most dur-1, and nothing travels.
        Assert.All(Passages(Moving.Fades), p => Assert.True(!p.Value.Travels && p.Value.Ends <= Movement.Dur1, p.Key));
        Assert.All(Paces(Moving.Fades), p => Assert.True(p.Value.Spring is null && p.Value.Ms <= Movement.Dur1, p.Key));
        Assert.Equal((1, 0), (Movement.Press(Moving.Fades).Scale, Movement.Hover(Moving.Fades).Lift));
        Assert.False(Moving.Fades.Travels() || Moving.Nothing.Travels());
    }

    /// <summary>ADR-0056 §4: most of the way in 200 ms, all of it in 500; what is there is clear before it has settled.</summary>
    [Fact]
    public void Movements_are_quick()
    {
        foreach (var (name, passage) in Passages(Moving.Lively).Concat(Passages(Moving.Calm)))
        {
            Assert.True(passage.Ends - passage.DelayMs <= 500, $"{name} takes {passage.Ends} ms");
            if (passage.Travel.Spring is { } spring)
            {
                Assert.True(passage.Fade.Ends < spring.Settles(), name);
                Assert.True(spring.At(200) > 0.9, name);
            }
        }

        Assert.True(Movement.Mark(Moving.Lively).Ends <= 500 && Movement.Row(Moving.Lively).Ends <= 500);
    }

    /// <summary>No switch shows its page later than v0.1.2's did (ADR-0045's lengths, which are Calm's).</summary>
    [Fact]
    public void A_page_is_there_as_early_as_before()
    {
        foreach (var moving in Levels)
        {
            Assert.True(Movement.PlaceComes(moving).Fade.Ends <= 180);
            Assert.True(Movement.BackComes(moving).Fade.Ends <= 140);
            Assert.True(Movement.NowPlayingComes(moving).Fade.Ends <= 240);
            Assert.True(Movement.NowPlayingLeaves(moving).Fade.Ends <= 200);
        }

        Assert.Equal(new Passage(0, 8, 1, Pace.In(180), Pace.In(180)), Movement.PlaceComes(Moving.Calm, further: false));
        Assert.Equal(Passage.Fading(Pace.In(120)), Movement.BackComes(Moving.Calm));
        Assert.Equal(new Passage(0, 32, 1, Pace.In(240), Pace.In(240)), Movement.NowPlayingComes(Moving.Calm));
        Assert.Equal(new Passage(0, 24, 1, Pace.In(200, MotionCurve.Exit), Pace.In(200, MotionCurve.Exit)), Movement.NowPlayingLeaves(Moving.Calm));
        Assert.Equal(160, Movement.PlaceComes(Moving.Fades).Fade.Ms);
        Assert.Equal(120, Movement.BackComes(Moving.Fades).Fade.Ms);
    }

    [Fact]
    public void Things_come_from_where_they_are_and_leave_the_other_way()
    {
        Assert.Equal((24, -24), (Movement.PlaceComes(Moving.Lively, further: true).Y, Movement.PlaceComes(Moving.Lively, further: false).Y));
        Assert.Equal(-24, Movement.BackComes(Moving.Lively).Y);
        Assert.Equal((32, -16), (Movement.SectionComes(Moving.Lively, further: true).X, Movement.SectionLeaves(Moving.Lively, further: true).X));
        Assert.Equal((-32, 16), (Movement.SectionComes(Moving.Lively, further: false).X, Movement.SectionLeaves(Moving.Lively, further: false).X));
        Assert.Equal((72, -72), (Movement.SongComes(Moving.Lively, forward: true).X, Movement.SongLeaves(Moving.Lively, forward: true).X));
        Assert.Equal((-72, 72), (Movement.SongComes(Moving.Lively, forward: false).X, Movement.SongLeaves(Moving.Lively, forward: false).X));
        Assert.Equal((12, 30), (Movement.NamesCome(Moving.Lively, forward: true).X, Movement.NamesCome(Moving.Lively, forward: true).DelayMs));
        Assert.Equal(Movement.NoticeComes(Moving.Lively).Y, Movement.NoticeLeaves(Moving.Lively).Y);
    }

    /// <summary>The first screenful one after another, and the rest with the last of it; only with Lively.</summary>
    [Fact]
    public void A_list_comes_in_one_after_another_and_ends()
    {
        var delays = Enumerable.Range(0, 40).Select(i => Movement.Cascade(Moving.Lively, i, cover: false).DelayMs).ToList();
        Assert.Equal([0, 24, 48], delays.Take(3));
        Assert.Equal(13 * 24, delays[13]);
        Assert.All(delays.Skip(13), d => Assert.Equal(13 * 24, d));
        Assert.Equal((1, 0.97), (Movement.Cascade(Moving.Lively, 2, cover: false).Scale, Movement.Cascade(Moving.Lively, 2, cover: true).Scale));
        Assert.Equal(Passage.AtOnce, Movement.Cascade(Moving.Calm, 2, cover: true));
        Assert.Equal([0, 40, 80], Enumerable.Range(0, 3).Select(i => Movement.StageComes(Moving.Lively, i).DelayMs));
    }

    private static NowPlayingInfo Song(ulong uid) => new(uid, new TrackRef.Library((long)uid), "/m/a.flac", $"Song {uid}", "Artist", "Album", 180_000, null, null);

    private static QueueState Queue(uint length, uint position, params ulong[] next) => new(
        1, length, position, null, false, RepeatMode.Off, [.. next.Select(uid => new QueueItem(uid, new TrackRef.Library((long)uid)))]);

    /// <summary>Previous: the song that played is the next one now. Anything else, another queue too, comes from further on.</summary>
    [Fact]
    public void The_song_before_comes_from_the_other_side()
    {
        Assert.True(NowPlayingMotion.WentBack(5, Queue(8, 3, 5, 6, 7)));
        Assert.False(NowPlayingMotion.WentBack(5, Queue(8, 5, 6, 7)));
        Assert.False(NowPlayingMotion.WentBack(5, Queue(8, 7)));
        Assert.False(NowPlayingMotion.WentBack(null, Queue(8, 3, 5)));
        Assert.False(NowPlayingMotion.WentBack(5, Queue(2, 1, 5))); // two songs that repeat go round
    }

    [Fact]
    public void The_player_says_when_another_song_comes_before_anything_of_it_shows()
    {
        using var h = new AppHarness().Started();
        var heard = new List<(bool Forward, string Title)>();
        h.App.Player.SongChanging += forward => heard.Add((forward, h.App.Player.Title));
        h.Emit(new CoreEvent.Queue(Queue(4, 1, 2, 3)), new CoreEvent.NowPlaying(Song(1)));
        Assert.Empty(heard); // the first song: the player itself comes

        h.Emit(new CoreEvent.NowPlaying(Song(1) with { Album = "Another" }));
        Assert.Empty(heard); // the same song

        h.Emit(new CoreEvent.Queue(Queue(4, 2, 3, 4)), new CoreEvent.NowPlaying(Song(2)));
        h.Emit(new CoreEvent.Queue(Queue(4, 1, 2, 3)), new CoreEvent.NowPlaying(Song(1)));
        Assert.Equal([(true, "Song 1"), (false, "Song 2")], heard);

        h.Emit(new CoreEvent.NowPlaying(null));
        Assert.Equal(2, heard.Count); // the queue ended: the player goes
    }

    [Fact]
    public void A_heart_pops_only_when_the_person_presses_it()
    {
        using var h = new AppHarness().Started();
        var pressed = new List<bool>();
        h.App.Player.HeartPressed += pressed.Add;
        h.Emit(new CoreEvent.NowPlaying(Song(1)));
        Assert.Empty(pressed);
        h.App.Player.ToggleFavoriteCommand.Execute(null);
        h.App.Player.ToggleFavoriteCommand.Execute(null);
        Assert.Equal([true, false], pressed);
    }

    /// <summary>Settings › Appearance › Animations: applied at once, and what it says while less moves than is chosen.</summary>
    [Fact]
    public void The_animations_are_chosen_in_settings_and_followed_by_the_app()
    {
        using var h = new AppHarness(English.Instance).Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();
        Assert.Equal(Moving.Lively, h.App.Moving);
        Assert.Equal("Lively is springy, Calm is soft and short, and Off changes everything at once.", settings.AnimationsNote);

        settings.Animations = Animations.Off;
        Assert.Equal(Animations.Off, h.Core.LastSent<CoreCommand.SetSettings>().Settings.Animations); // no look being tried
        Assert.False(settings.OpeningAnimationPlays);
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { Animations = Animations.Off }));
        Assert.Equal((Moving.Nothing, true), (h.App.Moving, h.App.ReduceMotion));

        h.Emit(new CoreEvent.Settings(AppSettings.Default with { Animations = Animations.Calm, ReduceEffects = true }));
        Assert.Equal((Animations.Calm, Moving.Fades), (settings.Animations, h.App.Moving));
        Assert.Equal("Reduce Motion and Transparency is on, so Jellyfesh only fades.", settings.AnimationsNote);

        h.App.SetSystemPreferences(isDark: false, standsStill: true);
        settings.SystemStandsStill = h.App.SystemStandsStill;
        Assert.Equal(Moving.Nothing, h.App.Moving);
        Assert.Equal("Windows’ animation effects are off, so everything changes at once.", settings.AnimationsNote);
        Assert.False(settings.OpeningAnimationPlays);
        settings.Deactivate();
    }
}
