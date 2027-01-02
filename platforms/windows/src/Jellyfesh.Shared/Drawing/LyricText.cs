using Jellyfesh.Core;

namespace Jellyfesh.Drawing;

/// <summary>Some of a line's characters: <paramref name="Length"/> of them from <paramref name="Start"/>.</summary>
public readonly record struct TextSpan(int Start, int Length)
{
    public int End => Start + Length;
}

/// <summary>
/// How a line's text is drawn while it is sung: its first <paramref name="Sung"/> characters are lit,
/// <paramref name="Filling"/> is the word being sung (null: none), and the rest is still to come.
/// </summary>
public readonly record struct LitText(int Sung, TextSpan? Filling);

/// <summary>
/// A lyric line as the views lay it out: its text, and where in it each timed word stands. The text is
/// laid out once, as one piece, whether the line is sung or not. Only its inks change while it is sung,
/// so no letter ever moves.
///
/// A line's words are not all of its text: text without a time of its own ("(ooh), yeah !" may time only
/// "yeah") is in the line's text and in no word. It lights up once the word before it is over, and with
/// the line when it comes first.
/// </summary>
public sealed class LyricText
{
    private LyricText(string text, IReadOnlyList<TextSpan> words)
    {
        Text = text;
        Words = words;
    }

    /// <summary>An instrumental the lyrics mark, as every app draws it.</summary>
    public static LyricText Dots { get; } = new("• • •", []);

    public string Text { get; }

    /// <summary>Where each timed word stands in <see cref="Text"/>, in order; none for a line without word timing.</summary>
    public IReadOnlyList<TextSpan> Words { get; }

    /// <summary>
    /// The line's text with its words found in it. When they cannot be found (no parser writes that), the
    /// text is the words, with a space where they do not join.
    /// </summary>
    public static LyricText Of(string text, IReadOnlyList<LyricWord> words)
    {
        ArgumentNullException.ThrowIfNull(text);
        ArgumentNullException.ThrowIfNull(words);
        var spans = new TextSpan[words.Count];
        var at = 0;
        for (var i = 0; i < words.Count; i++)
        {
            var word = words[i].Text.Trim();
            var start = word.Length == 0 ? at : Find(word, text, at, joins: i > 0 && words[i - 1].JoinsNext);
            if (start < 0)
            {
                return Joined(words);
            }

            spans[i] = new TextSpan(start, word.Length);
            at = start + word.Length;
        }

        return new LyricText(text, spans);
    }

    /// <summary>
    /// What lights by itself in the line, in order, with the times of its words. What is written at a word's end without a space
    /// (a comma, a bracket) belongs to it; other text without a time of its own lights when the word before it is over,
    /// or with the line when it comes first.
    /// </summary>
    public IReadOnlyList<SungPiece> Pieces(IReadOnlyList<LyricWordViewModel> words)
    {
        ArgumentNullException.ThrowIfNull(words);
        var pieces = new List<SungPiece>(words.Count);
        var (from, over) = (0, double.NegativeInfinity); // where the next piece may begin, and when the word before it ends
        for (var i = 0; i < Words.Count; i++)
        {
            var word = Words[i];
            Between(from, word.Start);
            var end = word.End;
            var room = i + 1 < Words.Count ? Words[i + 1].Start : Text.Length;
            while (end < room && !char.IsWhiteSpace(Text[end]))
            {
                end++;
            }

            if (word.Length > 0)
            {
                pieces.Add(new SungPiece(new TextSpan(word.Start, end - word.Start), words[i].StartMs, Math.Max(words[i].StartMs, words[i].EndMs), words[i].IsHeld));
            }

            (from, over) = (end, Math.Max(words[i].StartMs, words[i].EndMs));
        }

        Between(from, Text.Length);
        return pieces;

        void Between(int start, int end)
        {
            while (start < end && char.IsWhiteSpace(Text[start]))
            {
                start++;
            }

            while (end > start && char.IsWhiteSpace(Text[end - 1]))
            {
                end--;
            }

            if (end > start)
            {
                pieces.Add(new SungPiece(new TextSpan(start, end - start), over, over, false));
            }
        }
    }

    /// <summary>
    /// How many of the line's first characters are lit when a word lights as it begins (<see cref="WordLight.Steps"/>).
    /// </summary>
    public int LitInSteps(SweepState sweep)
    {
        var lit = Lit(sweep);
        return lit.Filling is { } word ? word.End : lit.Sung;
    }

    /// <summary>What is lit when the line's sweep is at <paramref name="sweep"/>.</summary>
    public LitText Lit(SweepState sweep)
    {
        if (sweep.Word >= Words.Count)
        {
            return new LitText(Text.Length, null);
        }

        var word = Words[Math.Max(0, sweep.Word)];
        if (sweep.Progress < 1 && word.Length > 0)
        {
            // A word that has not begun is drawn like the ones after it.
            return new LitText(word.Start, sweep.Progress > 0 || sweep.Running ? word : null);
        }

        // The word is over, and with it the text after it that has no time of its own.
        return new LitText(sweep.Word + 1 < Words.Count ? Words[sweep.Word + 1].Start : Text.Length, null);
    }

    /// <summary>
    /// Where <paramref name="word"/> starts in <paramref name="text"/> from <paramref name="from"/> on:
    /// right there when it joins the word before it, else at the start of the text or after a space.
    /// </summary>
    private static int Find(string word, string text, int from, bool joins)
    {
        if (joins)
        {
            return string.CompareOrdinal(text, from, word, 0, word.Length) == 0 ? from : -1;
        }

        var at = text.IndexOf(word, from, StringComparison.Ordinal);
        while (at > 0 && !char.IsWhiteSpace(text[at - 1]))
        {
            at = text.IndexOf(word, at + 1, StringComparison.Ordinal);
        }

        return at;
    }

    private static LyricText Joined(IReadOnlyList<LyricWord> words)
    {
        var text = new System.Text.StringBuilder();
        var spans = new TextSpan[words.Count];
        for (var i = 0; i < words.Count; i++)
        {
            var word = words[i].Text.Trim();
            spans[i] = new TextSpan(text.Length, word.Length);
            text.Append(word);
            if (!words[i].JoinsNext && i < words.Count - 1)
            {
                text.Append(' ');
            }
        }

        return new LyricText(text.ToString(), spans);
    }
}

/// <summary>
/// Where one character of a laid-out text stands, in the text's own coordinates: across from its
/// leading edge to its trailing one (which is to the left of it in right-to-left text), in a row from
/// <paramref name="Top"/>, <paramref name="Height"/> high.
/// </summary>
public readonly record struct CharacterBox(double Leading, double Trailing, double Top, double Height);

/// <summary>
/// A word in one row of a laid-out line, or the part of it there when it is broken over rows. The edge
/// between what is sung and what is to come goes from <paramref name="From"/> to <paramref name="To"/>
/// while the word's progress goes from <paramref name="Start"/> to <paramref name="End"/>.
/// <paramref name="Top"/> and <paramref name="Bottom"/> cut it from the word's parts in other rows, with
/// room for what reaches past the type's own bounds.
/// </summary>
public readonly record struct WordPart(double Top, double Bottom, double From, double To, double Start, double End)
{
    /// <summary>Two characters whose tops differ by more than this are in different rows.</summary>
    private const double SameRow = 0.5;

    /// <summary>The word reads, and fills, towards the left.</summary>
    public bool IsLeftwards => To < From;

    /// <summary>The parts of the word with these characters, one for each row it stands in; none without characters.</summary>
    public static IReadOnlyList<WordPart> Of(IReadOnlyList<CharacterBox> characters)
    {
        ArgumentNullException.ThrowIfNull(characters);
        var rows = new List<(double Top, double Height, double Left, double Right, bool Leftwards)>();
        foreach (var c in characters)
        {
            var (left, right) = c.Leading <= c.Trailing ? (c.Leading, c.Trailing) : (c.Trailing, c.Leading);
            if (rows.Count > 0 && Math.Abs(rows[^1].Top - c.Top) <= SameRow)
            {
                // The word fills the way its first character with a width reads.
                var row = rows[^1];
                rows[^1] = (row.Top, Math.Max(row.Height, c.Height), Math.Min(row.Left, left), Math.Max(row.Right, right),
                    row.Right > row.Left ? row.Leftwards : c.Trailing < c.Leading);
            }
            else
            {
                rows.Add((c.Top, c.Height, left, right, c.Trailing < c.Leading));
            }
        }

        // A word broken over rows fills the one and then the next, each in its share of the word's time.
        var width = rows.Sum(r => r.Right - r.Left);
        var parts = new WordPart[rows.Count];
        var done = 0.0;
        for (var i = 0; i < rows.Count; i++)
        {
            var row = rows[i];
            // Two rows meet halfway between them, so nothing of the type is cut off or drawn twice.
            var top = i == 0 ? row.Top - row.Height : (rows[i - 1].Top + rows[i - 1].Height + row.Top) / 2;
            var bottom = i == rows.Count - 1 ? row.Top + (2 * row.Height) : (row.Top + row.Height + rows[i + 1].Top) / 2;
            var start = done;
            done = width <= 0 || i == rows.Count - 1 ? 1 : Math.Min(1, done + ((row.Right - row.Left) / width));
            parts[i] = row.Leftwards
                ? new WordPart(top, bottom, row.Right, row.Left, start, done)
                : new WordPart(top, bottom, row.Left, row.Right, start, done);
        }

        return parts;
    }

    /// <summary>
    /// This part for an edge that is a gradient <paramref name="width"/> wide (Gradual Change): its middle
    /// goes from half of it before the part to half of it after, so that nothing of the part is lit when
    /// it begins and all of it when it is over.
    /// </summary>
    public WordPart Soft(double width)
    {
        var half = IsLeftwards ? -width / 2 : width / 2;
        return width > 0 ? this with { From = From - half, To = To + half } : this;
    }

    /// <summary>
    /// The gradient of an edge <paramref name="width"/> wide whose middle is at <paramref name="edge"/>: where all is in the sung
    /// colour and where all is in the other, the way the part fills. An edge without a width is a <paramref name="pixel"/> wide.
    /// </summary>
    public (double Sung, double ToCome) Gradient(double edge, double width, double pixel)
    {
        var half = Math.Max(width, pixel) / 2 * (IsLeftwards ? -1 : 1);
        return (edge - half, edge + half);
    }

    /// <summary>Where the edge is when the word is sung up to <paramref name="progress"/>.</summary>
    public double EdgeAt(double progress)
    {
        var share = End > Start ? Math.Clamp((progress - Start) / (End - Start), 0, 1) : progress >= End ? 1 : 0;
        return From + ((To - From) * share);
    }

    /// <summary>
    /// When the edge goes through this part, for a word at <paramref name="progress"/> with
    /// <paramref name="remaining"/> to go: how long until it starts here, and how long it takes to the
    /// part's end (zero when it has been through).
    /// </summary>
    public (TimeSpan Wait, TimeSpan Duration) Timing(double progress, TimeSpan remaining)
    {
        var rest = 1 - progress;
        var from = Math.Max(Start, progress);
        return rest <= 0 || End <= from
            ? (TimeSpan.Zero, TimeSpan.Zero)
            : (remaining * ((from - progress) / rest), remaining * ((End - from) / rest));
    }
}
