using Jellyfesh.Core;

namespace Jellyfesh.Appearance;

/// <summary>
/// What Now Playing shows behind it (docs/ui.md v0.0.10, "Now Playing Backdrop"; ADR-0029 §6):
/// Artwork, the backdrop the core bakes from the cover; Blurred Cover, the cover itself, blurred and
/// toned by the core for each appearance (the app scales it up and never blurs it); Misty, the
/// Misty field; Fluid (v0.1.1, ADR-0039, Jellyfesh Pro), the cover's colours in glows that move
/// slowly over the field. A Blurred Cover or Artwork without a picture shows the Misty field.
/// </summary>
public static class NowPlayingBackdrops
{
    /// <summary>The background chosen; a Misty style kept before v0.0.10 reads as Misty.</summary>
    public static NowPlayingBackground Of(AppSettings settings) =>
        settings.NowPlayingBackground == NowPlayingBackground.Artwork && settings.Style == BackdropStyle.Misty
            ? NowPlayingBackground.Misty
            : settings.NowPlayingBackground;

    /// <summary>
    /// The background drawn: the chosen one, with Fluid read as Artwork while the core does not draw
    /// it (Jellyfesh Pro off, or a look without its motion).
    /// </summary>
    public static NowPlayingBackground Drawn(AppSettings settings, LookState? look) =>
        Of(settings) == NowPlayingBackground.Fluid && (look is null || look.Backdrop != NowPlayingBackground.Fluid || look.Fluid is null)
            ? NowPlayingBackground.Artwork
            : Of(settings);

    /// <summary>Choosing Fluid needs Jellyfesh Pro: without it the Pro sheet opens instead.</summary>
    public static bool NeedsPro(NowPlayingBackground background) => background == NowPlayingBackground.Fluid;

    /// <summary>The picture behind Now Playing in <paramref name="appearance"/>; null shows the Misty field (and Fluid over it).</summary>
    public static string? PathFor(AppSettings settings, ThemeState? theme, Core.Appearance appearance, LookState? look = null) => Drawn(settings, look) switch
    {
        NowPlayingBackground.Artwork => theme?.BackdropFor(appearance),
        NowPlayingBackground.BlurredCover => theme?.BlurredCoverFor(appearance),
        _ => null,
    };

    /// <summary>Choosing a background: it, with the style kept in step (Misty, else Artwork).</summary>
    public static AppSettings Choose(AppSettings settings, NowPlayingBackground background) =>
        settings with
        {
            NowPlayingBackground = background,
            Style = background == NowPlayingBackground.Misty ? BackdropStyle.Misty : BackdropStyle.Artwork,
        };
}
