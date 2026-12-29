namespace Jellyfesh.Drawing;

/// <summary>
/// How large Now Playing's artwork is, and how wide the column with the title, the names and the heart
/// under it. The window's width says how large it may be; in a low window the artwork gives way, so that
/// two lines of the title and the line of names under them always show, in a column no narrower than
/// words need. Pure: the view gives it its room.
/// </summary>
/// <param name="Column">The column's width.</param>
/// <param name="Artwork">The artwork's width and height.</param>
public readonly record struct NowPlayingStage(double Column, double Artwork)
{
    /// <summary>Narrower than this, one part shows at a time (Player, Lyrics, Queue, Info).</summary>
    public const double CompactWidth = 760;

    /// <summary>Narrower than this, the artwork and the margins are smaller.</summary>
    public const double MediumWidth = 1100;

    /// <summary>The artwork in a wide window (Luminous), and in a medium one.</summary>
    public const double Hero = 380;

    /// <inheritdoc cref="Hero"/>
    public const double MediumHero = 320;

    /// <summary>The look's Artwork layout: the large cover alone, in a wide window and in a medium one.</summary>
    public const double Cover = 520;

    /// <inheritdoc cref="Cover"/>
    public const double MediumCover = 440;

    /// <summary>The artwork never gets smaller than this; lower still, the column scrolls.</summary>
    public const double Least = 96;

    /// <summary>The column never gets narrower than this: the title beside the heart.</summary>
    public const double LeastColumn = 240;

    /// <summary>Between the artwork and what is under it.</summary>
    public const double Gap = 20;

    /// <summary>Two lines of the title and the line of names.</summary>
    public const double Titles = 116;

    /// <summary>The Artwork layout's sung line with its translation.</summary>
    public const double SungLine = 56;

    /// <summary>The narrow dock's distance from the window's edges, and its padding.</summary>
    public const double DockMargin = 12;

    /// <inheritdoc cref="DockMargin"/>
    public const double DockPadding = 16;

    /// <summary>Between the transport, the device button and More.</summary>
    public const double DockSpacing = 8;

    /// <summary>The seven buttons of the narrow dock: Shuffle and Repeat, Previous and Next, Play, the device button and More.</summary>
    private const double DockButtons = (2 * 40) + (2 * 44) + 54 + (2 * 40);

    /// <summary>Between the five of the transport in the narrow dock: 8, and less where all seven would not fit.</summary>
    public static double TransportGap(double width) =>
        Math.Clamp(Math.Floor((width - (2 * (DockMargin + DockPadding)) - DockButtons - (2 * DockSpacing)) / 4), 0, 8);

    /// <summary>
    /// How much higher two lines of the title and the line of names get with Windows' own text size
    /// (<paramref name="shown"/>: how large a font shows).
    /// </summary>
    public static double Larger(Func<double, double> shown, double title, double names)
    {
        ArgumentNullException.ThrowIfNull(shown);
        return 1.33 * ((2 * (shown(title) - title)) + shown(names) - names);
    }

    /// <summary>The sizes for a window <paramref name="width"/> epx wide.</summary>
    /// <param name="width">The window's width.</param>
    /// <param name="room">The height for the column, between the top bar and the dock; infinite before it is laid out.</param>
    /// <param name="cover">The Artwork layout: the cover alone, with the sung line under the titles.</param>
    /// <param name="larger">How much higher the titles are with Windows' own text size (<see cref="Larger"/>).</param>
    public static NowPlayingStage For(double width, double room, bool cover, double larger = 0)
    {
        var widest = cover ? Math.Min(width < MediumWidth ? MediumCover : Cover, Math.Max(LeastColumn, width - 96))
            : width < CompactWidth ? Math.Min(Hero, Math.Max(LeastColumn, width - 48))
            : width < MediumWidth ? MediumHero : Hero;
        var under = Gap + Titles + larger + (cover ? Gap + SungLine : 0);
        var artwork = Math.Clamp(Math.Floor(room - under), Least, widest);
        return new(Math.Max(artwork, LeastColumn), artwork);
    }
}
