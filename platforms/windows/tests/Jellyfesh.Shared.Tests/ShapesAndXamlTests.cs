using System.Text.RegularExpressions;
using System.Xml.Linq;
using Jellyfesh.Drawing;
using Jellyfesh.Tests.Support;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// The v0.1.1 hotfix's shapes and the rules the app's XAML keeps since (read as text here; the XAML
/// compiler runs only on Windows): radii as macOS draws them (Drawing.CornerFit, Theming/Corners),
/// never an ellipse; no keyboard accelerator shown as a tooltip.
/// </summary>
public class ShapesAndXamlTests
{
    private static readonly string AppFolder = AppXaml.Folder;

    [Fact]
    public void A_radius_is_at_most_half_the_shorter_side()
    {
        // r-full (999) on a 300 by 4 seek line: a capsule with 2 epx ends, not a flat ellipse.
        Assert.Equal(2, CornerFit.Fit(300, 4, 999));
        // The Customize row's highlight, 1700 by 120: half its height.
        Assert.Equal(60, CornerFit.Fit(1700, 120, 999));
        // A radius that fits stays as it is; none below 0.
        Assert.Equal(12, CornerFit.Fit(220, 120, 12));
        Assert.Equal(0, CornerFit.Fit(40, 40, -3));
        Assert.Equal(0, CornerFit.Fit(0, 40, 24));
        Assert.Equal(0, CornerFit.Fit(40, 40, double.NaN));
        // A 44 by 44 icon button with r-full is a circle.
        Assert.Equal(22, CornerFit.Fit(44, 44, 999));
        // Each corner alone: a card rounded at the top only.
        Assert.Equal((24, 24, 0, 0), CornerFit.Fit(300, 100, 24, 24, 0, 0));
        Assert.Equal((15, 15, 15, 15), CornerFit.Fit(80, 30, 999, 999, 999, 999));
    }

    [Fact]
    public void A_radius_larger_than_half_the_shorter_side_draws_an_ellipse()
    {
        // About's "Welcome Guide…" in v0.1.1: 999 drew 73 across and 18 down.
        Assert.False(CornerFit.IsRound(146, 36, 999));
        Assert.False(CornerFit.IsRound(36, 146, 999));
        Assert.False(CornerFit.IsRound(120, 28, 24));
        // Fitted, it is a capsule; a square is a circle either way; a radius that fits is its own.
        Assert.True(CornerFit.IsRound(146, 36, CornerFit.Fit(146, 36, 999)));
        Assert.True(CornerFit.IsRound(44, 44, 999));
        Assert.True(CornerFit.IsRound(300, 200, 24));
        Assert.True(CornerFit.IsRound(300, 200, 0));
        // Half a pixel of rounding is not an ellipse.
        Assert.True(CornerFit.IsRound(146, 35.5, 18));
    }

    [Fact]
    public void The_system_picture_splits_along_its_diagonal()
    {
        // macOS's DiagonalHalf: the dark window shows below the line from the bottom-left corner to the top-right one.
        var below = HalfPlane.Clip(HalfPlane.Rect(0, 0, 72, 48), (0, 48), (72, 0));
        Assert.Equal(3, below.Count);
        Assert.Equal([(0.0, 48.0), (72.0, 0.0), (72.0, 48.0)], below.Order().ToArray());
        // The second line of text (24 to 58 across, 14 to 17 down) is cut where the diagonal crosses it.
        var line = HalfPlane.Clip(HalfPlane.Rect(24, 14, 34, 3), (0, 48), (72, 0));
        Assert.Equal([(46.5, 17.0), (51.0, 14.0), (58.0, 14.0), (58.0, 17.0)], line.Select(p => (Math.Round(p.X, 3), Math.Round(p.Y, 3))).Order().ToArray());
        // Wholly above: nothing; wholly below: the shape as it is.
        Assert.Empty(HalfPlane.Clip(HalfPlane.Rect(24, 6, 26, 4), (0, 48), (72, 0)));
        Assert.Equal(4, HalfPlane.Clip(HalfPlane.Rect(57, 33, 9, 9), (0, 48), (72, 0)).Count);
    }

    [Fact]
    public void Elements_with_keyboard_accelerators_show_no_accelerator_tooltip()
    {
        // WinUI shows an element's first accelerator as a tooltip under the pointer: v0.1.1 showed
        // "Space" over Settings and "Esc" over the lyrics. The app's keys come from the core since
        // v0.1.2 (ADR-0052); what is left are the lists' own: moving and removing a song.
        var hosts = 0;
        foreach (var (file, element) in AppXaml.Elements())
        {
            if (!element.Elements().Any(c => c.Name.LocalName.EndsWith(".KeyboardAccelerators", StringComparison.Ordinal)))
            {
                continue;
            }

            hosts++;
            Assert.True(
                (string?)element.Attribute("KeyboardAcceleratorPlacementMode") == "Hidden",
                $"{file}: {element.Name.LocalName} has keyboard accelerators and shows them as a tooltip");
        }

        Assert.True(hosts >= 2, $"found {hosts} elements with accelerators");
    }

    [Fact]
    public void Tooltips_name_the_control_without_its_shortcut()
    {
        // As on the Mac and the other apps: a tooltip is the control's name; shortcuts are in docs/ui.md's Keys and the menus.
        var shortcut = new Regex(@"\((?:Ctrl|Shift|Alt|Esc|Space|F\d)", RegexOptions.CultureInvariant);
        foreach (var (file, element) in AppXaml.Elements())
        {
            var tip = (string?)element.Attribute(XName.Get("ToolTipService.ToolTip"));
            Assert.False(tip is not null && shortcut.IsMatch(tip), $"{file}: {AppXaml.Describe(element)} names a shortcut in its tooltip: {tip}");
        }

        foreach (var resw in Directory.EnumerateFiles(Path.Combine(AppFolder, "Strings"), "Resources.resw", SearchOption.AllDirectories))
        {
            foreach (var data in XDocument.Load(resw).Descendants("data"))
            {
                var name = (string?)data.Attribute("name") ?? string.Empty;
                var value = (string?)data.Element("value") ?? string.Empty;
                Assert.False(
                    name.EndsWith("ToolTipService.ToolTip", StringComparison.Ordinal) && shortcut.IsMatch(value),
                    $"{Path.GetRelativePath(AppFolder, resw)}: {name} names a shortcut: {value}");
            }
        }
    }

    [Fact]
    public void Every_full_radius_is_fitted()
    {
        // r-full (999) is a capsule only where the radius is fitted (Theming/Corners): on the element,
        // or by its style. Template parts whose radius comes from their control follow its fit.
        var fitted = FittedStyles();
        var full = 0;
        foreach (var (file, element) in AppXaml.Elements())
        {
            bool hasFit;
            if (element.Name.LocalName == "Style")
            {
                if (AppXaml.Setter(element, "CornerRadius") is not { } styled || !IsFull(styled))
                {
                    continue;
                }

                hasFit = fitted.Contains(AppXaml.Key(element) ?? string.Empty);
            }
            else
            {
                if ((string?)element.Attribute("CornerRadius") is not { } radius || !IsFull(radius))
                {
                    continue;
                }

                hasFit = (string?)element.Attribute(XName.Get("Corners.Fit", AppXaml.ThemingNamespace)) == "True"
                    || (AppXaml.StyleOf(element) is { } style && fitted.Contains(style));
            }

            full++;
            Assert.True(hasFit, $"{file}: {AppXaml.Describe(element)} has a full radius but is not fitted (th:Corners.Fit)");
        }

        Assert.True(full >= 20, $"found {full} full radii");
    }

    [Fact]
    public void Full_radii_set_in_code_are_on_fitted_elements()
    {
        // Now Playing's dock (JfDockStyle, fitted) and its artwork as a record (square: a circle).
        var code = File.ReadAllText(Path.Combine(AppFolder, "Views", "NowPlayingView.xaml.cs"));
        Assert.Contains("Dock.CornerRadius", code);
        var xaml = File.ReadAllText(Path.Combine(AppFolder, "Views", "NowPlayingView.xaml"));
        Assert.Matches("x:Name=\"Dock\"[^>]*JfDockStyle", xaml);
        Assert.Contains("BasedOn=\"{StaticResource JfVeilCapsuleStyle}\"", File.ReadAllText(Path.Combine(AppFolder, "Styles", "Controls.xaml")));
        Assert.Contains("JfVeilCapsuleStyle", string.Join(",", FittedStyles()));
    }

    private static bool IsFull(string radius) =>
        radius.Contains("Radius.Full", StringComparison.Ordinal) || radius.Contains("JfFullRadius", StringComparison.Ordinal)
        || (double.TryParse(radius, System.Globalization.CultureInfo.InvariantCulture, out var r) && r >= 100);

    /// <summary>Styles that set th:Corners.Fit, and those based on them.</summary>
    private static HashSet<string> FittedStyles()
    {
        var styles = AppXaml.Styles();
        return [.. styles.Keys.Where(key => AppXaml.Value(styles, key, "th:Corners.Fit") == "True")];
    }
}
