using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Interop;
using Jellyfesh.Tests.Support;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// Lyrics that stay still (ADR-0051): which line is the current one in the pauses too, a line's one
/// text whatever of it is sung, and the edge that goes through the word being sung.
/// </summary>
public class LyricsTests
{
    private static readonly IDrawingTime Time = PortDrawingTime.Instance;

    /// <summary>The core's lyrics with pauses (core/jf-lyrics/tests/golden/lrc/pauses.lrc): dots, 6 s, 9 s only an end, 10.5, dots, 19, 22 to 24 word by word, 33, 36, and an end.</summary>
    private static LyricsPresenter Pauses()
    {
        var lyrics = new LyricsPresenter(Time);
        lyrics.Load(Timelines.Lyrics(5, "lrc/pauses.lrc"), currentUid: 5);
        return lyrics;
    }

    private static TimedFrame At(uint ms, bool running = true, long serial = 1) => new(ms * 1_000L, running, 0, serial);

    private static string Roles(LyricsPresenter lyrics) =>
        string.Concat(lyrics.Lines.Select(l => l.Role switch { LyricLineRole.Sung => 's', LyricLineRole.Active => 'A', _ => '-' }));

    [Fact]
    public void Lines_that_only_end_the_one_before_them_are_not_shown_and_marked_pauses_are_dots()
    {
        var lyrics = Pauses();
        Assert.Equal(["• • •", "Line 1", "Line 3", "• • •", "Line 5", "w1 w2 w3 w4", "w1 w2", "Line 8"], lyrics.Lines.Select(l => l.Shown.Text));
        Assert.Equal([0, 3], lyrics.Lines.Where(l => l.IsInstrumental).Select(l => l.Index));
        Assert.Equal(Enumerable.Range(0, 8), lyrics.Lines.Select(l => l.Index));
    }

    [Fact]
    public void The_line_just_sung_stays_the_current_one_and_what_was_sung_stays_dim()
    {
        var lyrics = Pauses();
        lyrics.Render(At(6_000));
        Assert.Equal((1, 1, "sA------"), (lyrics.ActiveIndex, lyrics.ScrollIndex, Roles(lyrics)));

        // It ends at 9 s and the next begins at 10.5 s: nothing changes between them.
        lyrics.Render(At(10_000));
        Assert.Equal((1, 1, "sA------"), (lyrics.ActiveIndex, lyrics.ScrollIndex, Roles(lyrics)));
        lyrics.Render(At(10_500));
        Assert.Equal((2, "ssA-----"), (lyrics.ActiveIndex, Roles(lyrics)));

        // The marked pause from 13.5 s: its dots are the current line.
        lyrics.Render(At(15_000));
        Assert.Equal((3, "sssA----"), (lyrics.ActiveIndex, Roles(lyrics)));
        Assert.Null(lyrics.Sweep);
    }

    [Fact]
    public void In_a_long_pause_the_line_dims_and_the_lyrics_stay_where_they_are()
    {
        var lyrics = Pauses();
        lyrics.Render(At(23_900));
        Assert.Equal((5, "sssssA--"), (lyrics.ActiveIndex, Roles(lyrics)));
        lyrics.Render(At(24_000));
        Assert.Equal((-1, 5, "ssssss--"), (lyrics.ActiveIndex, lyrics.ScrollIndex, Roles(lyrics)));
        Assert.Null(lyrics.Sweep);
        lyrics.Render(At(33_000));
        Assert.Equal((6, 6, "ssssssA-"), (lyrics.ActiveIndex, lyrics.ScrollIndex, Roles(lyrics)));
    }

    [Fact]
    public void Before_the_first_line_the_lyrics_stand_at_it()
    {
        var lyrics = new LyricsPresenter(Time);
        lyrics.Load(Timelines.Lyrics(5, "lrc/basic.lrc"), currentUid: 5);
        lyrics.Render(At(500));
        Assert.Equal((-1, 0, "-----"), (lyrics.ActiveIndex, lyrics.ScrollIndex, Roles(lyrics)));

        // Seeking back to the start brings them there again.
        lyrics.Render(At(20_000));
        Assert.Equal(2, lyrics.ScrollIndex);
        lyrics.Render(At(0, serial: 2));
        Assert.Equal((-1, 0, "-----"), (lyrics.ActiveIndex, lyrics.ScrollIndex, Roles(lyrics)));
    }

    [Fact]
    public void Every_place_begins_where_the_view_wakes()
    {
        // So no view needs a timer of its own for the pauses.
        var lyrics = Pauses();
        var state = Timelines.Lyrics(5, "lrc/pauses.lrc");
        var at = -1L;
        var woken = new HashSet<uint>();
        while (lyrics.NextChangeUs(at) is { } next)
        {
            woken.Add((uint)(next / 1_000));
            at = next;
        }

        Assert.Subset(woken, state.Timeline!.PlaceStarts.Where(s => s > 0).ToHashSet());
    }

    [Fact]
    public void A_voice_that_is_over_before_the_other_stays_dim()
    {
        // Line 1 begins and ends while line 0 is still sung: back at line 0 it is sung, not to come.
        Assert.Equal(LyricLineRole.Active, NowPlayingMotion.Role(0, new LyricPlace(0, true), started: 2));
        Assert.Equal(LyricLineRole.Sung, NowPlayingMotion.Role(1, new LyricPlace(0, true), started: 2));
        Assert.Equal(LyricLineRole.Upcoming, NowPlayingMotion.Role(2, new LyricPlace(0, true), started: 2));
        Assert.Equal(LyricLineRole.Upcoming, NowPlayingMotion.Role(0, new LyricPlace(null, false), started: 0));
    }

    [Fact]
    public void A_line_with_words_is_told_how_much_of_it_is_sung_at_every_time()
    {
        var lyrics = Pauses();
        lyrics.Render(At(22_200));
        Assert.Equal(new SweepState(5, 0, 0.5f, TimeSpan.FromMilliseconds(200), true), lyrics.Sweep);
        lyrics.Render(At(23_300));
        Assert.Equal(new SweepState(5, 3, 0, TimeSpan.FromMilliseconds(700), true), lyrics.Sweep);

        // Between its last word and the next line all of it is sung.
        lyrics.Render(At(35_000));
        Assert.Equal(new SweepState(6, 2, 0, TimeSpan.Zero, false), lyrics.Sweep);
    }

    [Fact]
    public void The_bar_dims_its_line_in_a_long_pause_and_shows_dots_for_a_marked_one()
    {
        var bar = new LyricsBarPresenter(Time);
        bar.Load(Timelines.Lyrics(5, "lrc/pauses.lrc"), 5);
        bar.Show(true);
        bar.Render(At(14_000));
        Assert.Equal(("• • •", true, true), (bar.Line!.Shown.Text, bar.Line.IsInstrumental, bar.Line.IsActive));
        Assert.Equal("Line 5", bar.Next!.Text);
        bar.Render(At(23_900));
        Assert.True(bar.Line!.IsActive);
        bar.Render(At(25_000));
        Assert.Equal(("w1 w2 w3 w4", false, LyricLineRole.Sung), (bar.Line!.Shown.Text, bar.Line.IsActive, bar.Line.Role));
        Assert.Equal(new SweepState(6, 4, 0, TimeSpan.Zero, false), bar.Sweep);
        bar.Render(At(33_100));
        Assert.True(bar.Line!.IsActive);
    }

    [Fact]
    public void A_word_does_not_fill_before_it_is_sung()
    {
        // A pause between two words: the first is over, and the second waits for its time.
        var words = new[] { new LyricWord(1_000, 1_400, "one", false), new LyricWord(2_000, 2_500, "two", false) };
        var line = new LyricLineViewModel(0, new LyricLine(0, 900, 2_500, null, "one two", words, [], TextDirection.Ltr), null, null, false, false);
        Assert.Equal(new SweepState(0, 0, 0, TimeSpan.Zero, false), SweepState.Of(line, new LyricsCursor(0, null, 0), 950, true));
        Assert.Equal(new SweepState(0, 0, 1, TimeSpan.Zero, true), SweepState.Of(line, new LyricsCursor(0, 0, 1), 1_700, true));
        Assert.Equal(new LitText(4, null), line.Shown.Lit(SweepState.Of(line, new LyricsCursor(0, 0, 1), 1_700, true)!.Value));
        Assert.Equal(new SweepState(0, 1, 0.5f, TimeSpan.FromMilliseconds(250), true), SweepState.Of(line, new LyricsCursor(0, 1, 0.5f), 2_250, true));
        Assert.Equal(new SweepState(0, 2, 0, TimeSpan.Zero, false), SweepState.Of(line, null, 2_400, true));
    }

    [Fact]
    public void A_sweep_goes_on_from_where_it_is_when_it_is_drawn_again()
    {
        var sweep = new SweepState(2, 1, 0.5f, TimeSpan.FromMilliseconds(400), true);
        Assert.Equal(new SweepState(2, 1, 0.75f, TimeSpan.FromMilliseconds(200), true), sweep.After(TimeSpan.FromMilliseconds(200)));
        Assert.Equal(new SweepState(2, 1, 1, TimeSpan.Zero, true), sweep.After(TimeSpan.FromSeconds(1)));
        Assert.Equal(sweep, sweep.After(TimeSpan.Zero));
        var paused = sweep with { Running = false };
        Assert.Equal(paused, paused.After(TimeSpan.FromSeconds(1)));
    }

    // ---- A line's one text -----------------------------------------------------------------------

    private static LyricWord Word(string text, bool joins = false) => new(0, 0, text, joins);

    private static string[] WordsIn(LyricText text) => text.Words.Select(w => text.Text.Substring(w.Start, w.Length)).ToArray();

    [Fact]
    public void A_line_is_its_text_with_its_words_found_in_it()
    {
        // As the lyrics have it, spaces and all: this is what v0.1.1 lost while a line was sung.
        var line = LyricText.Of("No hay nadie más", [Word("No"), Word("hay"), Word("nadie"), Word("más")]);
        Assert.Equal("No hay nadie más", line.Text);
        Assert.Equal([new TextSpan(0, 2), new TextSpan(3, 3), new TextSpan(7, 5), new TextSpan(13, 3)], line.Words);

        var joined = LyricText.Of("wonderful night", [Word("won", true), Word("der", true), Word("ful"), Word("night")]);
        Assert.Equal(["won", "der", "ful", "night"], WordsIn(joined));
        Assert.Equal([0, 3, 6, 10], joined.Words.Select(w => w.Start));
        Assert.Equal([0, 2], LyricText.Of("海の灯", [Word("海の", true), Word("灯")]).Words.Select(w => w.Start));
        Assert.Empty(LyricText.Of("five six", []).Words);
    }

    [Fact]
    public void A_word_is_found_where_a_word_starts_not_inside_another()
    {
        Assert.Equal([5], LyricText.Of("that at", [Word("at")]).Words.Select(w => w.Start));
        Assert.Equal([0, 3, 6], LyricText.Of("la la la", [Word("la"), Word("la"), Word("la")]).Words.Select(w => w.Start));
    }

    [Fact]
    public void Words_the_text_does_not_have_are_the_line_themselves()
    {
        var line = LyricText.Of("something else", [Word("one"), Word("two", true), Word("three")]);
        Assert.Equal("one twothree", line.Text);
        Assert.Equal(["one", "two", "three"], WordsIn(line));
    }

    [Fact]
    public void Text_without_a_time_of_its_own_lights_with_the_word_before_it()
    {
        var line = LyricText.Of("(ooh), yeah ! again", [Word("yeah"), Word("again")]);
        LitText Lit(int word, float progress, bool running = true) =>
            line.Lit(new SweepState(0, word, progress, TimeSpan.FromMilliseconds(100), running));

        Assert.Equal(new LitText(7, new TextSpan(7, 4)), Lit(0, 0.3f));
        Assert.Equal(new LitText(14, null), Lit(0, 1)); // "(ooh), yeah ! "
        Assert.Equal(new LitText(14, new TextSpan(14, 5)), Lit(1, 0));
        Assert.Equal(new LitText(19, null), Lit(1, 1));
        Assert.Equal(new LitText(19, null), Lit(2, 0));

        // A word whose time has not come (paused right at its start) is drawn like the ones after it.
        Assert.Equal(new LitText(14, null), Lit(1, 0, running: false));
    }

    [Fact]
    public void A_words_letters_make_one_part_for_each_row()
    {
        // Ten characters 10 wide, six in the first row (top 0, 20 high) and four in the second (top 24).
        var characters = Enumerable.Range(0, 10)
            .Select(i => i < 6 ? new CharacterBox(100 + (i * 10), 110 + (i * 10), 0, 20) : new CharacterBox((i - 6) * 10, (i - 5) * 10, 24, 20))
            .ToArray();
        var parts = WordPart.Of(characters);
        Assert.Equal(2, parts.Count);
        Assert.Equal((100, 160, 0, 0.6), (parts[0].From, parts[0].To, parts[0].Start, Math.Round(parts[0].End, 6)));
        Assert.Equal((0, 40, 0.6, 1), (parts[1].From, parts[1].To, Math.Round(parts[1].Start, 6), parts[1].End));
        Assert.Equal(22, parts[0].Bottom); // halfway between the rows
        Assert.Equal(22, parts[1].Top);

        // The edge goes through the first row and then the second, each in its share of the time.
        Assert.Equal(130, parts[0].EdgeAt(0.3), 6);
        Assert.Equal(160, parts[0].EdgeAt(0.8), 6);
        Assert.Equal(0, parts[1].EdgeAt(0.3), 6);
        Assert.Equal(20, parts[1].EdgeAt(0.8), 6);
        var second = parts[1].Timing(0, TimeSpan.FromSeconds(1));
        Assert.Equal((600, 400), (Math.Round(second.Wait.TotalMilliseconds), Math.Round(second.Duration.TotalMilliseconds)));
        var late = parts[1].Timing(0.8, TimeSpan.FromMilliseconds(200));
        Assert.Equal((0, 200), (Math.Round(late.Wait.TotalMilliseconds), Math.Round(late.Duration.TotalMilliseconds)));
        Assert.Equal((TimeSpan.Zero, TimeSpan.Zero), parts[0].Timing(0.8, TimeSpan.FromMilliseconds(200)));
    }

    [Fact]
    public void A_word_written_from_right_to_left_fills_that_way()
    {
        var parts = WordPart.Of([new CharacterBox(90, 80, 0, 20), new CharacterBox(80, 72, 0, 20), new CharacterBox(72, 60, 0, 20)]);
        var part = Assert.Single(parts);
        Assert.True(part.IsLeftwards);
        Assert.Equal((90, 60), (part.From, part.To));
        Assert.Equal(75, part.EdgeAt(0.5), 6);
        Assert.Empty(WordPart.Of([]));
    }

    [Fact]
    public void A_sharp_edge_is_two_colours_and_a_soft_one_a_gradient_without_gaps()
    {
        var sharp = EdgeSlice.Of(0);
        Assert.Equal([new EdgeSlice(double.NegativeInfinity, 0, 1), new EdgeSlice(0, double.PositiveInfinity, 0)], sharp);

        // lyrics.sweep-edge at the largest line: 0.8 of 40 epx; and in the player bar, of 13.
        foreach (var width in new[] { 32.0, 10.4, 1 })
        {
            var slices = EdgeSlice.Of(width);
            Assert.InRange(slices.Count, 4, 14);
            Assert.Equal((double.NegativeInfinity, 1.0), (slices[0].From, slices[0].Share));
            Assert.Equal((double.PositiveInfinity, 0.0), (slices[^1].To, slices[^1].Share));
            Assert.Equal((-width / 2, width / 2), (slices[0].To, slices[^1].From));
            for (var i = 1; i < slices.Count; i++)
            {
                Assert.Equal(slices[i - 1].To, slices[i].From, 9); // each begins where the one before it ends
                Assert.True(slices[i].Share < slices[i - 1].Share);
            }

            // It is half and half in its middle, and no step is wide enough to show.
            Assert.Equal(0.5, slices.Average(x => x.Share), 6);
            Assert.All(slices.Skip(1).SkipLast(1), x => Assert.InRange(x.To - x.From, 0, 3.6));
        }
    }

    [Fact]
    public void A_soft_edge_starts_before_the_word_and_ends_after_it()
    {
        var part = Assert.Single(WordPart.Of([new CharacterBox(100, 130, 0, 40), new CharacterBox(130, 150, 0, 40)])).Soft(32);
        // At its start the gradient's far end touches the word: none of it is lit; at its end its near end has left it.
        Assert.Equal((84.0, 166.0), (part.EdgeAt(0), part.EdgeAt(1)));
        Assert.Equal(125, part.EdgeAt(0.5), 6);

        // Towards the left in right-to-left text, and nothing changes for a sharp edge.
        var leftwards = Assert.Single(WordPart.Of([new CharacterBox(90, 60, 0, 20)]));
        Assert.Equal((106.0, 44.0), (leftwards.Soft(32).EdgeAt(0), leftwards.Soft(32).EdgeAt(1)));
        Assert.Equal(leftwards, leftwards.Soft(0));
    }
}
