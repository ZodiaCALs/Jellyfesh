namespace Jellyfesh.Drawing;

/// <summary>
/// The player bar's three columns at any width (docs/ui.md, "The player bar and the mini player",
/// v0.0.9; Jellyfesh Web's PlayerBar): what is playing, the transport above the scrubber and its
/// times, then the tools. Each part keeps to its own column, so nothing in the bar overlaps:
/// <list type="bullet">
/// <item>the tools' column is as wide as what it holds, and a narrower bar holds less, folding in
/// this order (docs/ui.md, "Room for the title", v0.0.10): below 1,100 epx the volume slider folds
/// into its button, which opens the slider in a flyout on the Panel Material (scrolling over the
/// button and Ctrl+Up and Ctrl+Down still change the volume); below 900 the mini player button
/// folds into More (Open Mini Player); only then Lyrics and Queue, below 760 as in v0.0.9 (Now
/// Playing has both); no volume button below 640. So the title keeps at least its v0.0.9 room with
/// the heart beside it;</item>
/// <item>the title's and the middle columns share the rest in this order (v0.0.9, <see cref="Columns"/>):
/// the title's column (the artwork and lines) gets at least 112 epx and the transport at least 232;
/// more room goes first to the title's column, up to 280, then to the transport, up to 340, then to
/// the title's column again. So a bar around 1000 epx wide still shows a title of about 14
/// characters (the web's old grid gave the transport its 340 first and left the title 112);</item>
/// <item>the heart follows the lines in the title's column (v0.0.10, "The player bar takes the rows'
/// heart and links"): its 32 epx and the 4 before it (<see cref="Heart"/>) come on top of the lines'
/// 112–280 at every width;</item>
/// <item>the title's lines end with "…" or fade out within their column.</item>
/// </list>
/// Pure: the bar gives it its width and the tools' width, and sizes its columns as it says.
/// </summary>
/// <param name="VolumeLine">The volume line beside the mute button.</param>
/// <param name="Panes">The Lyrics and Queue buttons.</param>
/// <param name="Mute">The mute button (the volume button while the line is folded).</param>
/// <param name="MiniPlayer">The mini player button; folded, More has Open Mini Player.</param>
public sealed record PlayerBarLayout(bool VolumeLine, bool Panes, bool Mute, bool MiniPlayer = true)
{
    /// <summary>The bar's padding, start and end together (8 + 16 epx).</summary>
    public const double Padding = 24;

    /// <summary>space.s4 between the columns.</summary>
    public const double Gap = 16;

    /// <summary>The title's column keeps this much while the bar has room for it beside the transport's least (112 px).</summary>
    public const double TitleMin = 112;

    /// <summary>The title's column grows to this before the transport widens (280 px).</summary>
    public const double TitleFirst = 280;

    /// <summary>The heart after the title's lines (32 epx) and the gap before it (4), outside the lines' 112–280 (v0.0.10).</summary>
    public const double Heart = 36;

    /// <summary>
    /// The transport's least (232 px): shuffle and repeat (40 epx each) 2 beside previous, play and
    /// next (40, 44 and 40, 4 apart), 216 together, with 8 on each side. Never narrower: its controls
    /// would come too near the next column.
    /// </summary>
    public const double MiddleMin = 232;

    /// <summary>The middle column's widest (340 px).</summary>
    public const double MiddleMax = 340;

    /// <summary>
    /// The volume line shows in bars at least this wide (1,100 px, v0.0.10); narrower, it folds into
    /// its button, so the title keeps its v0.0.9 room with the heart beside it.
    /// </summary>
    public const double VolumeLineMinWidth = 1100;

    /// <summary>The mini player button shows in bars at least this wide (900 px, where v0.0.9 folded the volume line).</summary>
    public const double MiniPlayerMinWidth = 900;

    /// <summary>Lyrics and Queue show in bars at least this wide (760 px).</summary>
    public const double PanesMinWidth = 760;

    /// <summary>The mute button shows in bars at least this wide (640 px).</summary>
    public const double MuteMinWidth = 640;

    /// <summary>The volume button opens the slider in a flyout instead of muting: the bar shows the button but not the line.</summary>
    public bool FoldsVolume => Mute && !VolumeLine;

    /// <summary>What a bar <paramref name="width"/> epx wide holds.</summary>
    public static PlayerBarLayout For(double width) =>
        new(width >= VolumeLineMinWidth, width >= PanesMinWidth, width >= MuteMinWidth, width >= MiniPlayerMinWidth);

    /// <summary>
    /// The title's and the middle columns' widths in a bar <paramref name="width"/> epx wide whose
    /// tools' column is <paramref name="tools"/> epx wide (docs/ui.md, v0.0.9): the transport its
    /// <see cref="MiddleMin"/> and the title's column the rest up to <see cref="TitleFirst"/> (and the
    /// <see cref="Heart"/>, v0.0.10); past that the transport widens to <see cref="MiddleMax"/>, and
    /// then the title's column takes the rest. In a bar too narrow for both least widths the title's
    /// lines give way below <see cref="TitleMin"/>, never the transport or the heart, so nothing
    /// overlaps. The title's width counts the heart.
    /// </summary>
    public static (double Title, double Middle) Columns(double width, double tools)
    {
        var free = Free(width, tools);
        var middle = Math.Clamp(free - Heart - TitleFirst, MiddleMin, MiddleMax);
        return (Math.Max(0, free - middle), middle);
    }

    /// <summary>The middle column's width (<see cref="Columns"/>).</summary>
    public static double MiddleWidth(double width, double tools) => Columns(width, tools).Middle;

    /// <summary>The title's column: what the padding, the gaps, the middle column and the tools leave (<see cref="Columns"/>).</summary>
    public static double TitleWidth(double width, double tools) => Columns(width, tools).Title;

    /// <summary>The room the title's and the middle columns share.</summary>
    private static double Free(double width, double tools) =>
        (double.IsFinite(width) ? Math.Max(0, width) : 0) - Padding - (2 * Gap) - (double.IsFinite(tools) ? Math.Max(0, tools) : 0);
}
