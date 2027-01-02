using Jellyfesh.App.Theming;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Windows.UI;
using Windows.UI.Text;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The lyrics' part of the Look slice (ADR-0020 §2, ADR-0059) as the lyric controls draw it: the lines'
/// font and weight and the colour the current line lights up in. Lines are crisp: no glow (ADR-0038 §1).
/// The rules are LookRules'; this only turns them into brushes and weights.
/// </summary>
internal sealed record LyricsLook(string Font, FontWeight Weight, Brush Highlight)
{
    /// <summary>The Luminous lyrics (v0.0.6): bold, lit in ink-90.</summary>
    public static LyricsLook Default => From(LookState.Default);

    public static LyricsLook From(LookState look)
    {
        var res = Application.Current.Resources;
        var (ink, rgb) = LookRules.Highlight(look);
        var highlight = ink switch
        {
            HighlightInk.Accent => (Brush)res["JfAccentText"],
            HighlightInk.Custom => new SolidColorBrush(Rgb(rgb)),
            _ => (Brush)res["JfInk90"],
        };
        return new LyricsLook(LookRules.LyricsFontFamily(look), new FontWeight { Weight = LookRules.LyricsFontWeight(look) }, highlight);
    }

    /// <summary>The colour the lyrics bar lights words in: its accent unless the look chose a colour of its own.</summary>
    public static Brush BarHighlight(LookState look) => LookRules.Highlight(look) is (HighlightInk.Custom, var rgb)
        ? new SolidColorBrush(Rgb(rgb))
        : (Brush)Application.Current.Resources["JfAccentText"];

    /// <summary>
    /// The weight of the one line outside Now Playing (the bars, Desktop Lyrics): the one chosen for the lyrics, and
    /// semibold while that is as it was made, as the words around the line are.
    /// </summary>
    public static FontWeight BarWeight(LookState look) =>
        look.LyricsWeight == LookState.Default.LyricsWeight ? FontWeights.SemiBold : new FontWeight { Weight = LookRules.LyricsFontWeight(look) };

    /// <summary>Gradual Change (ADR-0051): how long a line's colours take when it becomes the current one or stops being it; dur-1 when less is to move, and none when nothing is.</summary>
    public static TimeSpan Change(bool gradual, Moving moving) => moving switch
    {
        Moving.Nothing => TimeSpan.Zero,
        Moving.Fades => TokenValues.Duration(1),
        _ => gradual ? TimeSpan.FromMilliseconds(TokenValues.Number("Lyrics.ChangeGradualMs")) : TokenValues.Duration(2),
    };

    /// <summary>How soft the edge of the sung part of a word is, in ems: sharp without Gradual Change.</summary>
    public static double Edge(bool gradual) => gradual ? TokenValues.Number("Lyrics.SweepEdge") : 0;

    /// <summary>The share of the pane's height over which the lines fade out at its top and at its bottom.</summary>
    public static double Fade(bool gradual) => TokenValues.Number(gradual ? "Lyrics.FadeGradual" : "Lyrics.Fade");

    private static Color Rgb(uint rgb) => Color.FromArgb(255, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);
}
