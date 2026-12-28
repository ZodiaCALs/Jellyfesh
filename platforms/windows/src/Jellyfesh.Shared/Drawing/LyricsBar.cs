using Jellyfesh.Core;

namespace Jellyfesh.Drawing;

/// <summary>
/// What the one-line lyrics bar (and Desktop Lyrics) shows at a time (docs/core-api.md, "The
/// lyrics bar"): the line, the line after it, how much of each word is sung, and for lines without
/// word timing how much of the line is over.
/// </summary>
/// <param name="Line">Where the lyrics stay (<see cref="LyricPlace"/>): the line being sung, and in a
/// pause the one sung last; null before the first line and for unsynced lyrics.</param>
/// <param name="Next">The next line with words to start (before the first line, the first one).</param>
/// <param name="Words">Each word of <paramref name="Line"/> from 0 (to come) to 1 (sung); empty for
/// lines without word timing.</param>
/// <param name="LineProgress">0–1 through <paramref name="Line"/>, for lines without word timing.</param>
/// <param name="Current">Whether <paramref name="Line"/> is the current line: false once it has dimmed in a long pause.</param>
/// <param name="Dots">Whether <paramref name="Line"/> is an instrumental the lyrics mark, shown as dots.</param>
public sealed record LyricsBarState(int? Line, int? Next, IReadOnlyList<float> Words, float LineProgress, bool Current, bool Dots)
{
    public static LyricsBarState Empty { get; } = new(null, null, [], 0f, false, false);
}

/// <summary>
/// The port of jf_core::lyrics_bar (core/jf-core/src/timing.rs) over the timeline's flat arrays,
/// replayed against tests/contract/lyrics-bar.json. It costs a binary search and one pass over a
/// line's words, so it may run every frame while words are swept.
/// </summary>
public static class LyricsBars
{
    private const uint Untimed = uint.MaxValue;

    /// <summary>
    /// The bar at <paramref name="tMs"/>; <paramref name="activeLine"/> is the lyrics cursor's line at
    /// that time (<see cref="ILyricsCursor.Cursor"/>) and <paramref name="place"/> where the lyrics
    /// stay (<see cref="ILyricsCursor.Place"/>).
    /// </summary>
    public static LyricsBarState At(LyricTimelineData timeline, int? activeLine, LyricPlace place, uint tMs)
    {
        ArgumentNullException.ThrowIfNull(timeline);
        var starts = timeline.LineStarts;
        var kinds = timeline.LineKinds;
        int? next = null;
        for (var i = PartitionPoint(starts, tMs); i < starts.Length; i++)
        {
            if (starts[i] != Untimed && i < kinds.Length && kinds[i] == LyricLineKind.Words)
            {
                next = i;
                break;
            }
        }

        if (place.Line is not { } l)
        {
            return LyricsBarState.Empty with { Next = next };
        }

        // In a pause the line is over, however late its words are said to end.
        var over = activeLine != l;
        float Share(uint start, uint end) =>
            over || tMs >= end ? 1f : tMs < start ? 0f : (float)(tMs - start) / (float)(end - start);

        var offsets = timeline.WordOffsets;
        var (first, last) = l + 1 < offsets.Length ? ((int)offsets[l], (int)offsets[l + 1]) : (0, 0);
        var words = new float[Math.Max(0, last - first)];
        for (var w = first; w < last; w++)
        {
            var start = timeline.WordStarts[w];
            words[w - first] = !over && tMs < start ? 0f : Share(start, Math.Max(timeline.WordEnds[w], start));
        }

        uint? lineEnd = l < timeline.LineEnds.Length && timeline.LineEnds[l] != Untimed
            ? timeline.LineEnds[l]
            : next is { } n ? starts[n] : null;
        var progress = lineEnd is { } end ? Share(starts[l], end) : over ? 1f : 0f;
        return new LyricsBarState(l, next, words, progress, place.Current, l < kinds.Length && kinds[l] == LyricLineKind.Dots);
    }

    /// <summary>The number of leading starts at or before <paramref name="tMs"/> (starts are in order).</summary>
    private static int PartitionPoint(uint[] starts, uint tMs)
    {
        int lo = 0, hi = starts.Length;
        while (lo < hi)
        {
            var mid = lo + ((hi - lo) / 2);
            if (starts[mid] <= tMs)
            {
                lo = mid + 1;
            }
            else
            {
                hi = mid;
            }
        }

        return lo;
    }
}
