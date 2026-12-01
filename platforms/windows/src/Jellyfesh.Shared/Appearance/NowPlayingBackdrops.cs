using Jellyfesh.Core;

namespace Jellyfesh.Appearance;

/// <summary>
/// What Now Playing shows behind it (docs/ui.md v0.0.10, "Now Playing Backdrop"; ADR-0029 §6):
/// Artwork, the backdrop the core bakes from the cover; Blurred Cover, the cover itself, blurred and
/// toned by the core for each appearance (the app scales it up and never blurs it); Misty, the
/// Misty field. A Blurred Cover or Artwork without a picture shows the Misty field.
/// </summary>
public static class NowPlayingBackdrops
{
    /// <summary>The background chosen; a Misty style kept before v0.0.10 reads as Misty.</summary>
    public static NowPlayingBackground Of(AppSettings settings) =>
        settings.NowPlayingBackground == NowPlayingBackground.Artwork && settings.Style == BackdropStyle.Misty
            ? NowPlayingBackground.Misty
            : settings.NowPlayingBackground;

    /// <summary>The picture behind Now Playing in <paramref name="appearance"/>; null shows the Misty field.</summary>
    public static string? PathFor(AppSettings settings, ThemeState? theme, Core.Appearance appearance) => Of(settings) switch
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
