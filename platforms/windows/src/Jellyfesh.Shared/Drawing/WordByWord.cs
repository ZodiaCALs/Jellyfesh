using System.Globalization;
using Jellyfesh.Core;

namespace Jellyfesh.Drawing;

/// <summary>How the current line's words light (ADR-0059).</summary>
public enum WordLight
{
    /// <summary>The whole line, when it begins.</summary>
    Line,

    /// <summary>A word, when it begins.</summary>
    Steps,

    /// <summary>A word from its start to its end.</summary>
    Fills,
}

/// <summary>What the person chose for the words that are sung, as far as the app moves (ADR-0056).</summary>
/// <param name="Rises">A word goes up as it begins, and comes down with its line.</param>
/// <param name="Grows">The letters of a long note swell one after another.</param>
public readonly record struct WordStyle(WordLight Light, bool Rises = false, bool Grows = false)
{
    public static WordStyle Of(AppSettings settings, Moving moving)
    {
        ArgumentNullException.ThrowIfNull(settings);
        return !settings.WordByWord ? new(WordLight.Line) : moving switch
        {
            Moving.Lively => new(WordLight.Fills, settings.WordRise, settings.WordGrow),
            Moving.Calm => new(WordLight.Fills),
            Moving.Fades => new(WordLight.Line),
            _ => new(WordLight.Steps),
        };
    }
}

/// <summary>Where the song is in the current line.</summary>
/// <param name="AtMs">The song's position.</param>
/// <param name="Running">It goes on from there.</param>
/// <param name="Over">The line is over, a pause after it: all of it is sung, however late its words are said to end.</param>
public readonly record struct SungMoment(double AtMs, bool Running, bool Over)
{
    /// <summary>Drift between the song's clock and the screen's that nobody sees (ms).</summary>
    private const double Unseen = 30;

    /// <summary>This moment <paramref name="elapsed"/> later.</summary>
    public SungMoment After(TimeSpan elapsed) => Running && elapsed > TimeSpan.Zero ? this with { AtMs = AtMs + elapsed.TotalMilliseconds } : this;

    /// <summary>What was drawn for <paramref name="earlier"/>, <paramref name="elapsed"/> ago, still goes: nothing has jumped, stopped or ended since.</summary>
    public bool GoesOn(SungMoment earlier, TimeSpan elapsed) =>
        Running == earlier.Running && Over == earlier.Over && Math.Abs(earlier.After(elapsed).AtMs - AtMs) < Unseen;
}

/// <summary>A value on its way to its end: it waits, and is then at each of <paramref name="Values"/> in turn, evenly through the time it takes.</summary>
public sealed record WordPath(double WaitMs, double TakesMs, IReadOnlyList<double> Values)
{
    /// <summary>It stays where it is.</summary>
    public bool Stays => Values.Count == 1;

    public static WordPath Still(double value) => new(0, 0, [value]);

    /// <summary>The way of <paramref name="at"/> (a value by the song's time) from <paramref name="now"/>, between the two times at which it moves.</summary>
    internal static WordPath Between(double now, double from, double to, Func<double, double> at)
    {
        if (to <= now || to <= from)
        {
            return Still(at(Math.Max(now, to)));
        }

        // A step a little longer than a frame: straight lines that short read as the curve.
        var start = Math.Max(now, from);
        var steps = (int)Math.Clamp(Math.Ceiling((to - start) / 25), 4, 40);
        return new(start - now, to - start, [.. Enumerable.Range(0, steps + 1).Select(i => at(start + ((to - start) * i / steps)))]);
    }
}

/// <summary>
/// Something of a line that lights by itself, in the song's time (ms): a word with what is written at it, or text
/// between two words that has no time of its own, which lights when the word before it is over.
/// </summary>
/// <param name="IsHeld">It is held on a long note, and its letters may swell.</param>
public sealed record SungPiece(TextSpan Characters, double FromMs, double ToMs, bool IsHeld)
{
    /// <summary>How much of it is sung, 0 to 1.</summary>
    public double ProgressAt(double ms) => ms >= ToMs ? 1 : ms <= FromMs ? 0 : (ms - FromMs) / (ToMs - FromMs);

    /// <summary>How far it is up, 0 to 1: over its own length, and at least <see cref="WordMoves.RiseMs"/>, on Misty's curve.</summary>
    public double RiseAt(double ms) => WordMoves.Rise(ms - FromMs, ToMs - FromMs);

    /// <summary>How it goes up from <paramref name="ms"/> on.</summary>
    public WordPath Rise(double ms) => double.IsNegativeInfinity(FromMs)
        ? WordPath.Still(1)
        : WordPath.Between(ms, FromMs, FromMs + Math.Max(ToMs - FromMs, WordMoves.RiseMs), RiseAt);

    /// <summary>How one of its letters swells from <paramref name="ms"/> on: 0 at rest, 1 at its largest.</summary>
    public WordPath Swell(double ms, int letter, int letters)
    {
        var (from, to) = WordMoves.SwellTime(letter, letters);
        var length = ToMs - FromMs;
        return WordPath.Between(ms, FromMs + (length * from), FromMs + (length * to), at => WordMoves.Swell(letter, letters, (at - FromMs) / length));
    }
}

/// <summary>
/// How words that are sung move (ADR-0059 §3; docs/ui.md, "The lyrics' menu, and words one by one"): the same numbers in
/// every app. Nothing of it is layout: the words are drawn a little higher, and the letters a little larger, than they stand.
/// </summary>
public static class WordMoves
{
    /// <summary>A word goes up by this much of the text's size.</summary>
    public const double RiseBy = 0.06;

    /// <summary>It takes at least this long.</summary>
    public const double RiseMs = 300;

    /// <summary>The letters of a long note grow by this much of their size.</summary>
    public const double SwellBy = 0.08;

    /// <summary>motion.ease-fluid.</summary>
    private static readonly CubicBezierCurve Fluid = new(0.22, 1, 0.36, 1);

    /// <summary>How far a word of <paramref name="lengthMs"/> is up <paramref name="sinceMs"/> after its start, 0 to 1.</summary>
    public static double Rise(double sinceMs, double lengthMs) =>
        sinceMs <= 0 ? 0 : Fluid.Ease(Math.Min(1, sinceMs / Math.Max(lengthMs, RiseMs)));

    /// <summary>
    /// How much a letter has grown, 0 to 1, when the note has come <paramref name="part"/> of its way: the letters go one
    /// after another, the first from its start and the last until its end, each in step with its neighbours.
    /// </summary>
    public static double Swell(int letter, int letters, double part)
    {
        var (from, to) = SwellTime(letter, letters);
        var off = (part - ((from + to) / 2)) / ((to - from) / 2);
        var shape = 1 - (off * off);
        return shape <= 0 ? 0 : shape * shape;
    }

    /// <summary>From where to where of the note's way a letter swells.</summary>
    public static (double From, double To) SwellTime(int letter, int letters)
    {
        var gaps = Math.Max(letters - 1, 0);
        var half = 1 / (2 + (0.6 * gaps)); // half of a letter's own time; the middles lie between the first's and the last's
        var middle = gaps > 0 ? half + ((1 - (2 * half)) * letter / gaps) : 0.5;
        return (middle - half, middle + half);
    }

    /// <summary>
    /// The letters of a long note as they swell one after another: what a reader takes for one, with its accents. A word whose
    /// letters are written joined up (Arabic, the scripts of India) swells as one, as it would come apart.
    /// </summary>
    public static IReadOnlyList<TextSpan> Letters(string text, TextSpan word)
    {
        ArgumentNullException.ThrowIfNull(text);
        var letters = text.Substring(word.Start, word.Length);
        if (letters.Any(IsJoined))
        {
            return [word];
        }

        var starts = StringInfo.ParseCombiningCharacters(letters);
        return [.. starts.Select((at, i) => new TextSpan(word.Start + at, (i + 1 < starts.Length ? starts[i + 1] : letters.Length) - at))];
    }

    /// <summary>
    /// The text has characters that are pictures in colours of their own: words are drawn from the shapes of their letters, which
    /// such a picture does not have, so these lines light without a fill.
    /// </summary>
    public static bool HasPictures(string text)
    {
        ArgumentNullException.ThrowIfNull(text);
        return text.EnumerateRunes().Any(r => r.Value is (>= 0x1F000 and <= 0x1FAFF) or 0xFE0F);
    }

    private static bool IsJoined(char c) => c is (>= '\u0600' and <= '\u08FF') or (>= '\u0900' and <= '\u0DFF') or (>= '\u1800' and <= '\u18AF')
        or (>= '\uFB50' and <= '\uFDFF') or (>= '\uFE70' and <= '\uFEFF');
}
