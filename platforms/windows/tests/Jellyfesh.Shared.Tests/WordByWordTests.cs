using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Interop;
using Jellyfesh.Tests.Support;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>Words that light one by one (ADR-0059): how far each is, how it rises and swells, and where it is cut out of its line.</summary>
public class WordByWordTests
{
    private static LyricLineViewModel Line(string text, params (string Text, uint From, uint To, bool Joins)[] words) =>
        new(0, new LyricLine(0, words[0].From, words[^1].To, null, text, [.. words.Select(w => new LyricWord(w.From, w.To, w.Text, w.Joins))], [], TextDirection.Ltr), null, null, false, false);

    private static string[] Written(LyricLineViewModel line) => [.. line.Pieces.Select(p => line.Text.Substring(p.Characters.Start, p.Characters.Length))];

    [Fact]
    public void What_the_person_chose_counts_as_far_as_the_app_moves()
    {
        var chosen = AppSettings.Default;
        Assert.Equal(new WordStyle(WordLight.Fills, Rises: true, Grows: true), WordStyle.Of(chosen, Moving.Lively));
        Assert.Equal(new WordStyle(WordLight.Fills, Rises: false, Grows: true), WordStyle.Of(chosen with { WordRise = false }, Moving.Lively));
        Assert.Equal(new WordStyle(WordLight.Fills, Rises: true, Grows: false), WordStyle.Of(chosen with { WordGrow = false }, Moving.Lively));
        Assert.Equal(new WordStyle(WordLight.Fills), WordStyle.Of(chosen, Moving.Calm)); // only the fill
        Assert.Equal(new WordStyle(WordLight.Line), WordStyle.Of(chosen, Moving.Fades)); // the whole line at once, as before
        Assert.Equal(new WordStyle(WordLight.Steps), WordStyle.Of(chosen, Moving.Nothing)); // a word when it begins, without a fill
        foreach (var moving in Enum.GetValues<Moving>())
        {
            Assert.Equal(new WordStyle(WordLight.Line), WordStyle.Of(chosen with { WordByWord = false }, moving));
        }
    }

    [Fact]
    public void What_is_written_at_a_word_belongs_to_it_and_other_text_lights_after_the_word_before_it()
    {
        var line = Line("(ooh), yeah ! again,” no?", ("yeah", 1000, 1400, false), ("again", 1500, 2000, false), ("no", 2000, 2600, false));
        Assert.Equal(["(ooh),", "yeah", "!", "again,”", "no?"], Written(line));
        Assert.Equal([1, 0, 0, 0, 0], line.Pieces.Select(p => p.ProgressAt(900))); // what stands before the first word comes with the line
        Assert.Equal([1, 1, 0, 0, 0], line.Pieces.Select(p => Math.Round(p.ProgressAt(1399.9))));
        Assert.Equal([1, 1, 1, 0, 0], line.Pieces.Select(p => p.ProgressAt(1400)));
        Assert.Equal([1, 1, 1, 0.5, 0], line.Pieces.Select(p => p.ProgressAt(1750)));
        Assert.Equal([1, 1, 1, 1, 1], line.Pieces.Select(p => p.ProgressAt(2600)));

        // Words that join stand side by side, and share nothing.
        var joined = Line("海の灯り、", ("海の", 0, 500, true), ("灯り", 500, 900, false));
        Assert.Equal(["海の", "灯り、"], Written(joined));
        Assert.DoesNotContain(Line("five", ("", 0, 0, false)).Pieces, p => p.Characters.Length == 0);
    }

    [Fact]
    public void A_word_lights_when_it_begins_where_nothing_moves()
    {
        var line = Line("one two three", ("one", 1000, 1400, false), ("two", 1500, 2000, false), ("three", 2000, 2600, false));
        int Lit(int word, float progress, bool running = true) => line.Shown.LitInSteps(new SweepState(0, word, progress, TimeSpan.FromMilliseconds(100), running));
        Assert.Equal(0, Lit(0, 0, running: false)); // before the first word
        Assert.Equal(3, Lit(0, 0.1f));
        Assert.Equal(4, Lit(0, 1)); // over, and the space after it
        Assert.Equal(7, Lit(1, 0));
        Assert.Equal(13, Lit(2, 0.5f));
        Assert.Equal(13, Lit(3, 0));
    }

    [Fact]
    public void A_word_goes_up_over_its_own_length_but_never_faster_than_three_hundred_milliseconds()
    {
        var quick = new SungPiece(new TextSpan(0, 3), 1000, 1100, false);
        Assert.Equal((0, 1), (quick.RiseAt(1000), quick.RiseAt(1300)));
        Assert.InRange(quick.RiseAt(1100), 0.5, 0.95); // it is sung, and still goes up
        Assert.Equal(1, quick.ProgressAt(1100));
        var slow = new SungPiece(new TextSpan(0, 3), 1000, 2000, false);
        Assert.InRange(slow.RiseAt(1300), 0.7, 0.99);
        Assert.Equal(1, slow.RiseAt(2000));

        // The way there, told before it starts, in the middle of it, and when it is over.
        var way = quick.Rise(600);
        Assert.Equal((400, 300), (way.WaitMs, way.TakesMs));
        Assert.Equal((0, 1), (way.Values[0], way.Values[^1]));
        Assert.Equal(way.Values.Order(), way.Values);
        var late = quick.Rise(1150);
        Assert.Equal((0, 150), (late.WaitMs, late.TakesMs));
        Assert.Equal(quick.RiseAt(1150), late.Values[0], 9);
        Assert.Equal(1, late.Values[^1]);
        Assert.True(quick.Rise(1300) is { Stays: true, Values: [1] });
        Assert.True(new SungPiece(new TextSpan(0, 2), double.NegativeInfinity, double.NegativeInfinity, false).Rise(0) is { Stays: true, Values: [1] });
    }

    [Fact]
    public void The_letters_of_a_long_note_swell_one_after_another()
    {
        foreach (var letters in new[] { 1, 2, 5, 12 })
        {
            var times = Enumerable.Range(0, letters).Select(i => WordMoves.SwellTime(i, letters)).ToArray();
            Assert.Equal((0, 1), (Math.Round(times[0].From, 9), Math.Round(times[^1].To, 9))); // from the note's start to its end
            for (var i = 0; i < letters; i++)
            {
                var (from, to) = times[i];
                Assert.Equal(0, WordMoves.Swell(i, letters, from), 9);
                Assert.Equal(0, WordMoves.Swell(i, letters, to), 9);
                Assert.Equal(1, WordMoves.Swell(i, letters, (from + to) / 2), 9);
                Assert.True(i == 0 || (from > times[i - 1].From && from < times[i - 1].To)); // in step with the one before it
            }

            Assert.All(Enumerable.Range(0, letters), i => Assert.Equal((0, 0), (WordMoves.Swell(i, letters, 0), WordMoves.Swell(i, letters, 1))));
        }

        var held = new SungPiece(new TextSpan(0, 4), 2000, 4000, true);
        var second = held.Swell(1000, 1, 4);
        var (start, end) = WordMoves.SwellTime(1, 4);
        Assert.Equal(1000 + (2000 * start), second.WaitMs, 6);
        Assert.Equal(2000 * (end - start), second.TakesMs, 6);
        Assert.Equal((0, 0), (Math.Round(second.Values[0], 9), Math.Round(second.Values[^1], 9)));
        Assert.InRange(second.Values.Max(), 0.95, 1);
        Assert.True(held.Swell(4000, 1, 4).Stays);
    }

    [Fact]
    public void A_letter_is_what_a_reader_takes_for_one()
    {
        IReadOnlyList<TextSpan> Letters(string text) => WordMoves.Letters(text, new TextSpan(0, text.Length));
        Assert.Equal([1, 1, 1], Letters("run").Select(l => l.Length));
        Assert.Equal([1, 2, 1], Letters("se\u0301e").Select(l => l.Length)); // an accent of its own stays with its letter
        Assert.Equal([1, 1], Letters("걸어").Select(l => l.Length));
        Assert.Equal([new TextSpan(3, 1), new TextSpan(4, 1)], WordMoves.Letters("the 海x", new TextSpan(3, 2)));
        Assert.Single(Letters("نمشي")); // letters that are written joined up do not come apart
        Assert.Single(Letters("नमस्ते"));

        Assert.True(WordMoves.HasPictures("love ❤️"));
        Assert.True(WordMoves.HasPictures("🎵 la"));
        Assert.False(WordMoves.HasPictures("♪ la 海 걸"));
    }

    [Fact]
    public void Nothing_is_drawn_again_for_what_goes_on_by_itself()
    {
        var then = new SungMoment(1000, Running: true, Over: false);
        Assert.Equal(1250, then.After(TimeSpan.FromMilliseconds(250)).AtMs);
        Assert.True(new SungMoment(1262, true, false).GoesOn(then, TimeSpan.FromMilliseconds(250)));
        Assert.False(new SungMoment(1400, true, false).GoesOn(then, TimeSpan.FromMilliseconds(250))); // somebody went on in the song
        Assert.False(new SungMoment(1250, false, false).GoesOn(then, TimeSpan.FromMilliseconds(250))); // paused
        Assert.False(new SungMoment(1250, true, true).GoesOn(then, TimeSpan.FromMilliseconds(250))); // the line is over
        var paused = then with { Running = false };
        Assert.Equal(1000, paused.After(TimeSpan.FromSeconds(3)).AtMs);
        Assert.True(paused.GoesOn(paused, TimeSpan.FromSeconds(3)));
    }

    [Fact]
    public void A_presenter_says_where_the_song_is_and_which_words_are_held()
    {
        var words = new LyricWord[] { new(1000, 1200, "hold", false), new(1200, 3000, "on", false) };
        var line = new LyricLine(7, 1000, 3000, null, "hold on", words, [], TextDirection.Ltr);
        var timeline = new LyricTimelineData([1000], [3000], [1000, 3000], [0, uint.MaxValue], [0, 2], [1000, 1200], [1200, 3000])
        {
            LineKinds = [LyricLineKind.Words],
            PlaceStarts = [0, 1000],
            PlaceLines = [uint.MaxValue, 0],
            PlaceCurrent = [false, true],
            WordHeld = [false, true],
        };
        Assert.Equal([false, true], timeline.HeldIn(0).ToArray());
        Assert.Empty((timeline with { WordHeld = [] }).HeldIn(0).ToArray());
        Assert.Empty(timeline.HeldIn(1).ToArray());

        var state = new LyricsState(3, new LyricDocument(null, LyricTiming.Word, 0, [line], [], "ttml", null), timeline, null);
        var lyrics = new LyricsPresenter(PortDrawingTime.Instance);
        lyrics.Load(state, currentUid: 3);
        Assert.Equal([false, true], lyrics.Lines[0].Pieces.Select(p => p.IsHeld));
        lyrics.Render(new TimedFrame(1_100_500, true, 0, 1));
        Assert.Equal(new SungMoment(1100.5, true, false), lyrics.Moment);

        // Another style is told at once, also when the song stands still.
        var told = new List<SweepState?>();
        lyrics.SweepChanged += told.Add;
        lyrics.Style = new WordStyle(WordLight.Line);
        lyrics.Render(new TimedFrame(1_100_500, true, 0, 1));
        Assert.Equal([null], told);
        Assert.Null(lyrics.Sweep);
        lyrics.Style = new WordStyle(WordLight.Fills);
        lyrics.Render(new TimedFrame(1_100_500, true, 0, 1));
        Assert.Equal(2, told.Count);
        Assert.Equal(0, told[1]?.Word);
    }

    // ---- where a word is cut out of its line ----

    /// <summary>A text whose characters are 10 wide and 20 high, in rows 24 apart that begin where the numbers say.</summary>
    private static TextRows Rows(string text, params int[] starts) => new(text, [.. Enumerable.Range(0, text.Length).Select(i =>
    {
        var row = starts.Count(s => s <= i);
        var at = i - (row == 0 ? 0 : starts[row - 1]);
        return new CharacterBox(at * 10, (at + 1) * 10, row * 24, 20);
    })]);

    [Fact]
    public void A_word_has_the_room_up_to_halfway_to_what_stands_beside_it()
    {
        var rows = Rows("ab cd  ef");
        var part = Assert.Single(rows.Parts(new TextSpan(3, 2)));
        Assert.Equal((30, 50, 25, 60), (part.Way.From, part.Way.To, part.Room.Left, part.Room.Right));
        Assert.Equal((double.NegativeInfinity, double.PositiveInfinity, 10), (part.Room.Top, part.Room.Bottom, part.Middle));

        // Nothing stands beside the first and the last on their outer sides.
        Assert.Equal((double.NegativeInfinity, 25), (rows.Parts(new TextSpan(0, 2))[0].Room.Left, rows.Parts(new TextSpan(0, 2))[0].Room.Right));
        Assert.Equal((60, double.PositiveInfinity), (rows.Parts(new TextSpan(7, 2))[0].Room.Left, rows.Parts(new TextSpan(7, 2))[0].Room.Right));

        // Two words that join, and the letters of one word, meet at one place.
        var joined = Rows("海の灯り");
        Assert.Equal(20, joined.Parts(new TextSpan(0, 2))[0].Room.Right);
        Assert.Equal(20, joined.Parts(new TextSpan(2, 2))[0].Room.Left);
        Assert.Equal((20, 30), (joined.Parts(new TextSpan(2, 1))[0].Room.Left, joined.Parts(new TextSpan(2, 1))[0].Room.Right));
    }

    [Fact]
    public void A_word_broken_over_two_rows_has_a_part_and_a_room_in_each()
    {
        var rows = Rows("ab cdefgh ij", 6); // "ab cde" and "fgh ij"
        var parts = rows.Parts(new TextSpan(3, 6));
        Assert.Equal([new TextSpan(3, 3), new TextSpan(6, 3)], parts.Select(p => p.Characters));
        Assert.Equal((25, double.PositiveInfinity, 22), (parts[0].Room.Left, parts[0].Room.Right, parts[0].Room.Bottom)); // rows meet halfway between them
        Assert.Equal((double.NegativeInfinity, 35, 22), (parts[1].Room.Left, parts[1].Room.Right, parts[1].Room.Top));
        Assert.Equal((10, 34), (parts[0].Middle, parts[1].Middle));
        Assert.Equal((0, 0.5, 0.5, 1), (parts[0].Way.Start, parts[0].Way.End, parts[1].Way.Start, parts[1].Way.End));
        Assert.Equal(new TextSpan(10, 2), Assert.Single(rows.Parts(new TextSpan(10, 2))).Characters);
    }

    [Fact]
    public void The_lines_glide_on_the_spring_one_after_another()
    {
        var (pace, stagger) = Movement.LinesGlide(Moving.Lively);
        Assert.Equal((Spring.Standard, TimeSpan.FromMilliseconds(40)), (pace.Spring, stagger));
        var delay = NowPlayingMotion.CascadeDelay(6, 4, stagger);
        var frames = NowPlayingMotion.CascadeLag(100, delay, pace);
        Assert.Equal((0, 0), (frames[0].Offset, frames[^1].Offset));
        var total = pace.Ends + delay.TotalMilliseconds;
        foreach (var f in frames.Take(frames.Count - 1))
        {
            // Where the line is drawn is the same spring, started later.
            var t = f.Progress * total;
            Assert.Equal(100 * Spring.Standard.At(t - 80), (100 * Spring.Standard.At(t)) - f.Offset, 9);
        }

        // Calm: all together, over dur-3 on Misty's curve. Else they are there.
        Assert.Equal((Pace.In(380), TimeSpan.Zero), Movement.LinesGlide(Moving.Calm));
        Assert.Equal(TimeSpan.Zero, NowPlayingMotion.CascadeDelay(6, 4, TimeSpan.Zero));
        Assert.True(Movement.LinesGlide(Moving.Fades).Pace.IsAtOnce);
        Assert.True(Movement.LinesGlide(Moving.Nothing).Pace.IsAtOnce);
    }
}
