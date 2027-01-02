namespace Jellyfesh.Drawing;

/// <summary>
/// Where the lyrics' menu stands over Now Playing (ADR-0059), which the lyrics follow while it is open: before them, over the
/// artwork; where that has no room, under its button, over the ends of their lines; and where that would leave too
/// little of them, in a narrow window, as a sheet from below, on the dock.
/// </summary>
/// <param name="X">Its left side.</param>
/// <param name="Y">Its upper side, or its lower one where it stands <paramref name="Low"/>.</param>
/// <param name="Most">How high it may be; what has no room scrolls.</param>
public readonly record struct LyricsLookPlace(double X, double Y, double Width, double Most, bool Low)
{
    public const double Wide = 320;

    /// <summary>The widest it gets as a sheet.</summary>
    private const double Sheet = 420;

    /// <summary>The least of the lyrics that stays in sight beside it.</summary>
    private const double Beside = 260;

    private const double Edge = 16;
    private const double Gap = 20;

    /// <param name="width">How wide Now Playing is.</param>
    /// <param name="top">Under its top bar.</param>
    /// <param name="floor">Over the dock.</param>
    /// <param name="button">The right side of the button that opens it.</param>
    /// <param name="lyrics">Where the lyrics begin; null in the Artwork layout, where the line being sung stands at the foot of the page.</param>
    public static LyricsLookPlace For(double width, double top, double floor, double button, double? lyrics)
    {
        var room = Math.Max(0, floor - top);
        var atButton = Math.Max(Edge, Math.Min(button, width - Edge) - Wide);
        if (lyrics is not { } begin)
        {
            return new(atButton, top, Wide, Math.Max(0, room - 120), false);
        }

        var before = begin - Gap - Wide;
        if (before >= Edge)
        {
            return new(before, top, Wide, room, false);
        }

        if (atButton - begin >= Beside)
        {
            return new(atButton, top, Wide, room, false);
        }

        var wide = Math.Min(Sheet, width - (2 * Edge));
        return new(Math.Round((width - wide) / 2), floor, wide, Math.Round(room * 0.46), true);
    }
}
