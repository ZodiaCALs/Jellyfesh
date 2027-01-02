namespace Jellyfesh.Drawing;

/// <summary>A part of a laid-out text that something of it is cut out in, in the text's own coordinates; infinite where nothing stands beside it.</summary>
public readonly record struct TextRoom(double Left, double Top, double Right, double Bottom);

/// <summary>A word, or a letter of it, in one row: its characters there, where its edge goes, the room it is cut out in, and how far down its middle is.</summary>
public readonly record struct PlacedPart(TextSpan Characters, WordPart Way, TextRoom Room, double Middle);

/// <summary>
/// Where the characters of a laid-out text stand, for cutting single words and letters out of it: each gets the room up to
/// halfway to what stands beside it and to the rows above and below, so that a letter that leans out of its box is whole, and
/// two that touch meet at one place.
/// </summary>
public sealed class TextRows
{
    /// <summary>Two characters whose tops differ by more than this are in different rows.</summary>
    private const double SameRow = 0.5;

    private readonly IReadOnlyList<CharacterBox> _characters;
    private readonly string _text;
    private readonly List<Row> _rows = [];

    public TextRows(string text, IReadOnlyList<CharacterBox> characters)
    {
        ArgumentNullException.ThrowIfNull(text);
        ArgumentNullException.ThrowIfNull(characters);
        (_text, _characters) = (text, characters);
        for (var i = 0; i < characters.Count; i++)
        {
            var (top, bottom) = (characters[i].Top, characters[i].Top + characters[i].Height);
            if (_rows.Count > 0 && Math.Abs(_rows[^1].Top - top) <= SameRow)
            {
                _rows[^1] = _rows[^1] with { Last = i, Bottom = Math.Max(_rows[^1].Bottom, bottom) };
            }
            else
            {
                _rows.Add(new Row(i, i, top, bottom));
            }
        }
    }

    /// <summary>The characters' part in each row they stand in.</summary>
    public IReadOnlyList<PlacedPart> Parts(TextSpan characters)
    {
        var parts = new List<PlacedPart>();
        var ways = WordPart.Of([.. Enumerable.Range(characters.Start, characters.Length).Select(i => _characters[i])]);
        for (var i = 0; i < _rows.Count && parts.Count < ways.Count; i++)
        {
            var (row, way) = (_rows[i], ways[parts.Count]);
            var (first, last) = (Math.Max(row.First, characters.Start), Math.Min(row.Last, characters.End - 1));
            if (first <= last)
            {
                var room = Room(i, characters, Math.Min(way.From, way.To), Math.Max(way.From, way.To));
                parts.Add(new PlacedPart(new TextSpan(first, last - first + 1), way, room, (row.Top + row.Bottom) / 2));
            }
        }

        return parts;
    }

    /// <summary>The room of these characters in a row, where they stand from <paramref name="left"/> to <paramref name="right"/>.</summary>
    private TextRoom Room(int at, TextSpan characters, double left, double right)
    {
        var row = _rows[at];
        var (before, after) = (double.NegativeInfinity, double.PositiveInfinity);
        for (var i = row.First; i <= row.Last; i++)
        {
            var (from, to) = (Math.Min(_characters[i].Leading, _characters[i].Trailing), Math.Max(_characters[i].Leading, _characters[i].Trailing));
            if ((i >= characters.Start && i < characters.End) || to <= from || char.IsWhiteSpace(_text[i]))
            {
                continue;
            }

            if (from + to < left + right)
            {
                before = Math.Max(before, to);
            }
            else
            {
                after = Math.Min(after, from);
            }
        }

        return new TextRoom(
            (before + left) / 2,
            at == 0 ? double.NegativeInfinity : (_rows[at - 1].Bottom + row.Top) / 2,
            (right + after) / 2,
            at == _rows.Count - 1 ? double.PositiveInfinity : (row.Bottom + _rows[at + 1].Top) / 2);
    }

    private readonly record struct Row(int First, int Last, double Top, double Bottom);
}
