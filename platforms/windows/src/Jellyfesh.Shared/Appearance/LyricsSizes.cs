namespace Jellyfesh.Appearance;

/// <summary>
/// The Lyrics Size (ADR-0059): a slider from 60 to 200 per cent in steps of 5, in Settings and in the lyrics'
/// menu, for the core's <c>lyrics_scale</c>.
/// </summary>
public static class LyricsSizes
{
    public const double Least = 60;
    public const double Most = 200;
    public const double Step = 5;

    /// <summary>What the slider says, as the setting: 125 is 1.25.</summary>
    public static float Scale(double percent) => double.IsFinite(percent) ? (float)(Math.Round(Math.Clamp(percent, Least, Most) / Step) * Step / 100) : 1;

    /// <summary>The setting, as the slider says it.</summary>
    public static double Percent(float scale) => float.IsFinite(scale) ? Math.Clamp(Math.Round(scale * 100), Least, Most) : 100;
}
