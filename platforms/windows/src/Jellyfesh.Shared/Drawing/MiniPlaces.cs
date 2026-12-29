using Jellyfesh.Core;

namespace Jellyfesh.Drawing;

/// <summary>
/// Where the parts of the mini player's window stand (ADR-0049 §1; docs/ui.md, "Its layouts, shapes and
/// sizes"), from the lengths the core gives (<see cref="MiniWindow"/>), as the Mac lays them out: the
/// Card, the cover with the lines over the buttons beside it; the Cover, the picture with the lines and
/// the buttons centred at its bottom; the Bar, one row. In effective pixels from the window's top corner
/// at the start. Pure: the window draws what it says.
/// </summary>
/// <param name="Cover">The cover's square.</param>
/// <param name="Lines">The room of the lines: from its top in a Card, to its bottom over a Cover, in its middle in a Bar.</param>
/// <param name="Buttons">Previous, Play and Next with the gaps between them.</param>
/// <param name="Close">Close Mini Player.</param>
/// <param name="Progress">The straight progress line; empty with a ring.</param>
public readonly record struct MiniPlaces(WindowRect Cover, WindowRect Lines, WindowRect Buttons, WindowRect Close, WindowRect Progress)
{
    /// <summary>Between two buttons (space.s1).</summary>
    public const float ButtonGap = 4;

    /// <summary>Between the lines and the buttons over a cover, and from a corner to Close (space.s2).</summary>
    public const float S2 = 8;

    /// <summary>How far above the lines over a cover its dark begins.</summary>
    public const float Fade = 40;

    /// <summary>A line's height in ems. The core's rooms are made for it: the Mac's type has it by itself, Windows' is higher.</summary>
    public const double LineHeight = 1.2;

    /// <summary>Between two lines.</summary>
    public const double LineSpacing = 1;

    /// <summary>
    /// The lines there is room for: the core's, and fewer where Windows' own text size (<paramref name="shown"/>:
    /// how large a font shows) makes them higher than their room. Over a cover they have all of it.
    /// </summary>
    public static MiniWindowLines LinesIn(MiniWindow w, Func<double, double> shown)
    {
        ArgumentNullException.ThrowIfNull(w);
        ArgumentNullException.ThrowIfNull(shown);
        if (w.Layout == MiniPlayerLayout.Cover)
        {
            return w.Lines;
        }

        double Height(float size) => shown(size * w.TextScale) * LineHeight;
        var room = Of(w).Lines.Height + 1;
        var two = Height(w.Title) + LineSpacing + Math.Max(Height(w.Second), w.Lyrics ? Height(w.Lyric) : 0);
        var three = Height(w.Title) + Height(w.Second) + LineSpacing + (w.Lyrics ? Height(w.Lyric) + LineSpacing : 0);
        return w.Lines == MiniWindowLines.Three && three <= room ? MiniWindowLines.Three
            : w.Lines != MiniWindowLines.One && two <= room ? MiniWindowLines.Two
            : MiniWindowLines.One;
    }

    public static MiniPlaces Of(MiniWindow w)
    {
        ArgumentNullException.ThrowIfNull(w);
        var transport = (2 * w.Skip) + w.Play + (2 * ButtonGap);
        var row = Math.Max(w.Play, w.Skip);
        WindowRect cover, lines, buttons;
        switch (w.Layout)
        {
            case MiniPlayerLayout.Cover:
                cover = new(0, 0, w.Width, w.Height);
                buttons = new((w.Width - transport) / 2, w.Height - w.Inset - row, transport, row);
                lines = new(w.Inset, w.Inset, w.Width - (2 * w.Inset), Math.Max(0, buttons.Y - S2 - w.Inset));
                break;
            case MiniPlayerLayout.Bar:
                cover = new(w.Padding, (w.Height - w.Cover) / 2, w.Cover, w.Cover);
                buttons = new(w.Width - w.EndPadding - transport, (w.Height - row) / 2, transport, row);
                lines = Beside(cover, w, buttons.X - w.Gap, top: 0, bottom: w.Height);
                break;
            default:
                cover = new(w.Padding, w.Padding, w.Cover, w.Cover);
                var end = w.Width - w.EndPadding;
                buttons = new(cover.X + w.Cover + w.Gap, w.Padding + w.Cover - row, transport, row);

                // The lines end before Close, where it is in the corner; elsewhere it has its own room.
                lines = Beside(cover, w, w.CloseAt == MiniWindowClose.Corner ? end - w.Close - 2 : end, w.Padding, buttons.Y);
                break;
        }

        return new(cover, lines, buttons, CloseIn(w), LineIn(w));
    }

    private static WindowRect Beside(WindowRect cover, MiniWindow w, float end, float top, float bottom)
    {
        var start = cover.X + w.Cover + w.Gap;
        return new(start, top, Math.Max(0, end - start), Math.Max(0, bottom - top));
    }

    /// <summary>Close, as far from a corner as what lies over the cover, and at the end of a row in the room the core left for it there.</summary>
    private static WindowRect CloseIn(MiniWindow w)
    {
        switch (w.CloseAt)
        {
            case MiniWindowClose.End:
                // The end padding is Close, the gap before it (4 in a bar, 6 in a card) and the rest.
                var after = w.EndPadding - w.Close - (w.Layout == MiniPlayerLayout.Bar ? 4 : 6);
                return new(w.Width - after - w.Close, (w.Height - w.Close) / 2, w.Close, w.Close);
            case MiniWindowClose.Top:
                return new((w.Width - w.Close) / 2, w.ProgressWidth + 6, w.Close, w.Close);
            default:
                var inset = w.Layout == MiniPlayerLayout.Cover ? w.Inset : S2;
                return new(w.Width - inset - w.Close, inset, w.Close, w.Close);
        }
    }

    private static WindowRect LineIn(MiniWindow w) => w.Progress == MiniWindowProgress.Ring
        ? default
        : new(w.ProgressInset, w.Height - 1 - w.ProgressWidth, Math.Max(0, w.Width - (2 * w.ProgressInset)), w.ProgressWidth);
}
