namespace Jellyfesh.Drawing;

/// <summary>
/// Switching places, pages and Now Playing (ADR-0045, the <c>switching</c> tokens of
/// design/tokens.json): quicker than Misty's dur-2 and dur-3 they replace, on the same curves (Fluid
/// in, Exit out), with only opacity and translation moving. Under reduced motion each is a fade of
/// its own length, at most dur-1, and nothing moves.
/// </summary>
public static class SwitchMotion
{
    /// <summary>motion.dur-1: the longest a switch takes under reduced motion.</summary>
    public const int ReducedMaxMs = 160;

    /// <summary>switching.page-in: a place or page appearing, fading in and rising <see cref="PageRise"/>.</summary>
    public const int PageInMs = 180;

    /// <summary>switching.page-back: back to the page underneath, a fade.</summary>
    public const int PageBackMs = 120;

    /// <summary>switching.now-playing-open: Now Playing rising out of the player (Misty's Deeper), on Fluid.</summary>
    public const int NowPlayingOpenMs = 240;

    /// <summary>switching.now-playing-close: Now Playing sinking back (Misty's Back), on Exit.</summary>
    public const int NowPlayingCloseMs = 200;

    /// <summary>switching.morph: the player's artwork growing into Now Playing's (the connected animation).</summary>
    public const int MorphMs = 240;

    /// <summary>How far a page rises as it appears, in epx.</summary>
    public const double PageRise = 8;

    /// <summary>How far Now Playing rises as it opens and sinks as it closes, in epx.</summary>
    public const double NowPlayingRise = 32;

    public const double NowPlayingSink = 24;

    /// <summary>A switch under reduced motion: a fade of its own length, at most dur-1.</summary>
    public static TimeSpan Reduced(int milliseconds) => TimeSpan.FromMilliseconds(Math.Min(milliseconds, ReducedMaxMs));

    /// <summary>A page appearing (<paramref name="back"/>: the page under one left) and how far it rises.</summary>
    public static (TimeSpan Duration, double Rise) Page(bool back, bool reduceMotion)
    {
        var ms = back ? PageBackMs : PageInMs;
        return reduceMotion ? (Reduced(ms), 0) : (TimeSpan.FromMilliseconds(ms), back ? 0 : PageRise);
    }

    /// <summary>Now Playing opening or closing: how long, and how far it moves (nothing under reduced motion).</summary>
    public static (TimeSpan Duration, double Distance) NowPlaying(bool opening, bool reduceMotion)
    {
        var ms = opening ? NowPlayingOpenMs : NowPlayingCloseMs;
        return reduceMotion ? (Reduced(ms), 0) : (TimeSpan.FromMilliseconds(ms), opening ? NowPlayingRise : NowPlayingSink);
    }
}
