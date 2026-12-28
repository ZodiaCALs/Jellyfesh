using System.Globalization;
using System.Text.Json;
using Jellyfesh.Core;

namespace Jellyfesh.Tests.Support;

/// <summary>The core's lyric timelines from the contract files, and lyrics made to fit one.</summary>
internal static class Timelines
{
    public static LyricTimelineData Read(JsonElement timeline)
    {
        uint[] A(string name) => timeline.GetProperty(name).EnumerateArray().Select(e => e.GetUInt32()).ToArray();
        return new LyricTimelineData(
            A("line_starts"), A("line_ends"), A("segment_starts"), A("segment_lines"),
            A("word_offsets"), A("word_starts"), A("word_ends"))
        {
            LineKinds = timeline.GetProperty("line_kinds").EnumerateArray().Select(k => Enum.Parse<LyricLineKind>(k.GetString()!)).ToArray(),
            PlaceStarts = A("place_starts"),
            PlaceLines = A("place_lines"),
            PlaceCurrent = timeline.GetProperty("place_current").EnumerateArray().Select(c => c.GetBoolean()).ToArray(),
        };
    }

    /// <summary>Lyrics with the timeline of <paramref name="name"/> in lyrics-cursor.json: "Line 3", or its words "w1 w2", and no text where the core says it has none.</summary>
    public static LyricsState Lyrics(ulong uid, string name)
    {
        using var contract = Contract.Read("lyrics-cursor.json");
        var found = contract.RootElement.GetProperty("cases").EnumerateArray().First(c => c.GetProperty("name").GetString() == name);
        var t = Read(found.GetProperty("timeline"));
        var lines = t.LineStarts.Select((start, i) =>
        {
            var words = Enumerable.Range((int)t.WordOffsets[i], (int)(t.WordOffsets[i + 1] - t.WordOffsets[i]))
                .Select((w, n) => new LyricWord(t.WordStarts[w], t.WordEnds[w], string.Create(CultureInfo.InvariantCulture, $"w{n + 1}"), false))
                .ToArray();
            var text = t.LineKinds[i] != LyricLineKind.Words ? string.Empty
                : words.Length > 0 ? string.Join(' ', words.Select(w => w.Text))
                : string.Create(CultureInfo.InvariantCulture, $"Line {i}");
            return new LyricLine((uint)i, start, t.LineEnds[i] == uint.MaxValue ? null : t.LineEnds[i], null, text, words, [], TextDirection.Ltr);
        }).ToArray();
        var doc = new LyricDocument("en", t.WordStarts.Length > 0 ? LyricTiming.Word : LyricTiming.Line, 0, lines, [], "EnhancedLrc", null);
        return new LyricsState(uid, doc, t, new LyricsOrigin.Embedded());
    }
}
