namespace Jellyfesh.Drawing;

/// <summary>
/// A line of names side by side ("Artist · Album", under a song's title and in the player bar): how wide
/// each part may be. The first name keeps what it needs, or all there is, ending with "…"; the next ones
/// get what is left. One that would show only a letter or two is left out, with the dot before it.
/// </summary>
public static class InlineParts
{
    /// <summary>The least of a later name that says something: a few letters and the "…".</summary>
    public const double Least = 32;

    /// <summary>
    /// The room of each part in <paramref name="room"/>, from the widths the parts would like and
    /// whether each is a separator.
    /// </summary>
    public static double[] Fit(double room, IReadOnlyList<(double Width, bool Separator)> parts)
    {
        var rooms = new double[parts.Count];
        double used = 0;
        var names = 0;
        for (var i = 0; i < parts.Count; i++)
        {
            var (width, separator) = parts[i];
            var left = Math.Max(0, room - used);
            if (width <= left)
            {
                rooms[i] = width;
                used += width;
                names += separator || width <= 0 ? 0 : 1;
                continue;
            }

            if (names == 0 || (!separator && left >= Least))
            {
                rooms[i] = left;
                return rooms; // the last one that shows, with an ellipsis
            }

            break;
        }

        // Nothing stands after the last dot that fitted: it goes too.
        if (names > 0 && rooms.Length > 0)
        {
            var last = Array.FindLastIndex(rooms, r => r > 0);
            var hidden = rooms.Length - 1 - last > 0 && parts.Skip(last + 1).Any(p => p.Width > 0);
            if (last >= 0 && hidden && parts[last].Separator)
            {
                rooms[last] = 0;
            }
        }

        return rooms;
    }
}
