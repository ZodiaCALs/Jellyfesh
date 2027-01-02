using System.Globalization;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// One shape and one size for each kind of button (docs/ui.md, "Buttons (v0.1.2)"): Styles/Buttons.xaml
/// has the design's sizes, every button of the app is one of its kinds, and no view gives one a size
/// or a shape of its own. The app's XAML is read as text here; the smoke test looks at what is drawn.
/// </summary>
public class ButtonStylesTests
{
    /// <summary>What the design does not count as buttons: areas that act as one (a row, a card, a place, a picture to choose).</summary>
    private static readonly string[] Areas = ["JfBareButtonStyle", "JfCardButtonStyle", "JfSidebarActionStyle", "JfChoiceTileStyle"];

    private static readonly string[] Buttons = ["Button", "ToggleButton", "RepeatButton", "HyperlinkButton", "DropDownButton", "SplitButton", "ToggleSplitButton"];

    /// <summary>What only a kind says. Where a button stands (margins, alignment) is its view's.</summary>
    private static readonly string[] Look =
        ["Width", "Height", "MinWidth", "MinHeight", "Padding", "CornerRadius", "FontSize", "FontWeight", "Background", "Foreground", "BorderBrush", "BorderThickness"];

    // The table of docs/ui.md: a button with words is so high, with so much at its sides, so large its words.
    [Theory]
    [InlineData("JfPillStyle", 36, 18, 13, 96)]
    [InlineData("JfPagePillStyle", 36, 18, 13, 96)]
    [InlineData("JfAccentPillStyle", 36, 18, 13, 96)]
    [InlineData("JfDangerPillStyle", 36, 18, 13, 96)]
    [InlineData("JfSmallPillStyle", 28, 12, 12, 0)]
    [InlineData("JfSmallAccentPillStyle", 28, 12, 12, 0)]
    [InlineData("JfSmallDangerPillStyle", 28, 12, 12, 0)]
    [InlineData("JfSmallPillToggleStyle", 28, 12, 12, 0)]
    [InlineData("JfSmallPillLinkStyle", 28, 12, 12, 0)]
    [InlineData("JfQualityBadgeStyle", 28, 12, 12, 0)]
    [InlineData("JfStagePillStyle", 40, 18, 13, 0)]
    public void Buttons_with_words_have_the_designs_size(string kind, double height, double sides, double words, double least)
    {
        var styles = AppXaml.Styles();
        Assert.Equal(height, Number(styles, kind, "MinHeight"));
        Assert.Equal(least, Number(styles, kind, "MinWidth"));
        Assert.Equal(words, Number(styles, kind, "FontSize"));
        Assert.Equal("SemiBold", AppXaml.Value(styles, kind, "FontWeight"));
        var padding = AppXaml.Value(styles, kind, "Padding")!.Split(',');
        Assert.Equal(sides, double.Parse(padding[0], CultureInfo.InvariantCulture) + Number(styles, kind, "BorderThickness"));
        Assert.Equal("0", padding[1]);
        Capsule(styles, kind);
    }

    // … and one with only an icon is a circle so large, its icon drawn so large.
    [Theory]
    [InlineData("JfLargeCircleStyle", 44, 18)]
    [InlineData("JfLargeToggleCircleStyle", 44, 18)]
    [InlineData("JfCapsulePlayStyle", 44, 18)]
    [InlineData("JfBarCircleStyle", 40, 16)]
    [InlineData("JfBarTransportStyle", 40, 16)]
    [InlineData("JfBarToggleCircleStyle", 40, 16)]
    [InlineData("JfStageCircleStyle", 40, 16)]
    [InlineData("JfStageToggleCircleStyle", 40, 16)]
    [InlineData("JfCoverCircleStyle", 40, 16)]
    [InlineData("JfPageCircleStyle", 36, 15)]
    [InlineData("JfPlaceActionStyle", 36, 15)]
    [InlineData("JfHeartCircleStyle", 32, 13)]
    [InlineData("JfWindowCircleStyle", 32, 12)]
    [InlineData("JfWindowCloseStyle", 32, 12)]
    [InlineData("JfSmallTransportStyle", 32, 13)]
    [InlineData("JfSmallCircleStyle", 28, 13)]
    [InlineData("JfCoverSmallCircleStyle", 28, 13)]
    [InlineData("JfPlayCircleStyle", 54, 18)]
    [InlineData("JfBarPlayCircleStyle", 44, 16)]
    public void Buttons_with_an_icon_have_the_designs_size(string kind, double side, double icon)
    {
        var styles = AppXaml.Styles();
        Assert.Equal((side, side), (Number(styles, kind, "Width"), Number(styles, kind, "Height")));
        Assert.Equal(icon, Number(styles, kind, "controls:StrokeIcon.Drawing"));
        Capsule(styles, kind);
    }

    [Fact]
    public void A_choice_is_a_capsule_three_inside_its_track_and_as_high_as_the_buttons_beside_it()
    {
        var styles = AppXaml.Styles();
        foreach (var (track, height) in new[] { ("JfSegmentTrackStyle", 36.0), ("JfStageSegmentTrackStyle", 40.0) })
        {
            Assert.Equal(height, Number(styles, track, "MinHeight"));
            Assert.Equal(3, Number(styles, track, "Padding") + Number(styles, track, "BorderThickness"));
            Capsule(styles, track);
        }

        Assert.Equal("16,0", AppXaml.Value(styles, "JfSegmentStyle", "Padding"));
        Assert.Equal((13.0, "SemiBold"), (Number(styles, "JfSegmentStyle", "FontSize"), AppXaml.Value(styles, "JfSegmentStyle", "FontWeight")));
        Capsule(styles, "JfSegmentStyle");
        Capsule(styles, "JfTabTrackStyle");
        Capsule(styles, "JfTabStyle");
    }

    [Fact]
    public void Every_choice_from_a_list_is_a_capsule_as_high_as_the_buttons()
    {
        // The implicit style: no view needs to name it.
        var style = Assert.Single(AppXaml.Elements(), e => e.Element.Name.LocalName == "Style" && (string?)e.Element.Attribute("TargetType") == "ComboBox" && AppXaml.Key(e.Element) is null).Element;
        var pill = Assert.Single(style.Descendants(), e => AppXaml.Describe(e).StartsWith("Grid Pill ", StringComparison.Ordinal));
        Assert.Equal(("36", "96"), ((string?)pill.Attribute("MinHeight"), (string?)pill.Attribute("MinWidth")));
        Assert.Contains(pill.Elements(), e => (string?)e.Attribute(XName.Get("Corners.Fit", AppXaml.ThemingNamespace)) == "True");
        Assert.All(AppXaml.Elements().Where(e => e.Element.Name.LocalName == "ComboBox"), e => Assert.True(
            e.Element.Attribute("Style") is null && Look.All(p => e.Element.Attribute(p) is null), $"{e.File}: {AppXaml.Describe(e.Element)} has a look of its own"));
    }

    [Fact]
    public void The_heart_keeps_its_column_in_song_rows() =>
        Assert.Equal(SongRowColumns.HeartWidth, Number(AppXaml.Styles(), "JfHeartCircleStyle", "Width"));

    [Fact]
    public void Every_button_of_a_view_is_of_a_kind_and_has_no_size_of_its_own()
    {
        var kinds = AppXaml.Elements().Where(e => e.File.EndsWith("Buttons.xaml", StringComparison.Ordinal) && e.Element.Name.LocalName == "Style")
            .Select(e => AppXaml.Key(e.Element)).OfType<string>().ToHashSet(StringComparer.Ordinal);
        var seen = 0;
        foreach (var (file, element) in AppXaml.Elements())
        {
            // The dialogs' buttons take their style from their dialog; a template's parts are the kinds themselves.
            if (!Buttons.Contains(element.Name.LocalName) || (string?)element.Attribute("Style") is { } bound && bound.StartsWith("{TemplateBinding", StringComparison.Ordinal))
            {
                continue;
            }

            seen++;
            var what = $"{file}: {AppXaml.Describe(element)}";
            var style = AppXaml.StyleOf(element);
            Assert.True(style is not null, $"{what} has WinUI's own look");
            if (Areas.Contains(style))
            {
                continue;
            }

            Assert.True(kinds.Contains(style!), $"{what} has the style {style}, which is no kind of Styles/Buttons.xaml");
            Assert.All(Look, p => Assert.True(element.Attribute(p) is null, $"{what} sets {p}: its kind says it"));
            Assert.All(
                element.Descendants(XName.Get("StrokeIcon", AppXaml.ControlsNamespace)),
                icon => Assert.True(icon.Attribute("Size") is null, $"{what} sizes its icon: its kind says it"));
        }

        Assert.True(seen > 120, $"looked at {seen} buttons");

        // Radio buttons are segments or pictures to choose, or a list of choices with WinUI's round marks.
        Assert.All(
            AppXaml.Elements().Where(e => e.Element.Name.LocalName == "RadioButton"),
            e => Assert.True(AppXaml.StyleOf(e.Element) is null or "JfSegmentStyle" or "JfChoiceTileStyle", $"{e.File}: {AppXaml.Describe(e.Element)}"));
    }

    [Fact]
    public void Buttons_made_in_code_are_of_a_kind_too()
    {
        // The start-up error's window opens when the styles may not have loaded: it keeps WinUI's buttons.
        var made = new Regex(@"new (?:Button|ToggleButton|HyperlinkButton|RepeatButton|DropDownButton)\b", RegexOptions.CultureInvariant);
        foreach (var path in AppXaml.Files("*.cs").Where(p => !p.EndsWith("StartupErrorWindow.cs", StringComparison.Ordinal)))
        {
            var code = File.ReadAllText(path);
            foreach (Match match in made.Matches(code))
            {
                var end = code.IndexOf(';', match.Index);
                Assert.True(code[match.Index..end].Contains("Style = ", StringComparison.Ordinal), $"{Path.GetRelativePath(AppXaml.Folder, path)}: {code[match.Index..end].Split('\n')[0]} has WinUI's own look");
            }
        }
    }

    /// <summary>The controls WinUI restyled since its first release: their newer look is in the styles Default…Style, not in the controls' own.</summary>
    private static readonly string[] Restyled =
    [
        "AutoSuggestBox", "Button", "CheckBox", "ComboBox", "ComboBoxItem", "DropDownButton", "GridViewItem", "HyperlinkButton", "ListViewItem", "PasswordBox",
        "RadioButton", "RepeatButton", "Slider", "SplitButton", "TextBox", "ToggleButton", "ToggleSwitch",
    ];

    [Fact]
    public void A_style_of_WinUIs_controls_has_a_template_or_builds_on_WinUIs()
    {
        // A style with neither falls back to the control's look before WinUI 2.6: a switch 154 wide with a thick edge.
        var keyed = AppXaml.Styles();
        foreach (var (file, style) in AppXaml.Elements().Where(e => e.Element.Name.LocalName == "Style" && Restyled.Contains((string?)e.Element.Attribute("TargetType"))))
        {
            var from = style;
            while (from is not null && !from.Elements().Any(e => (string?)e.Attribute("Property") == "Template"))
            {
                var name = AppXaml.BasedOn(from);
                Assert.True(name is not null, $"{file}: {AppXaml.Describe(style)} has no template and is not based on WinUI's style");
                from = name!.StartsWith("Default", StringComparison.Ordinal) ? null : keyed[name];
            }
        }
    }

    [Fact]
    public void The_focus_ring_of_a_choice_has_its_shape()
    {
        // WinUI's radio buttons keep the ring 7 away at the sides and 3 above and below: an oval around a circle.
        var choices = AppXaml.Elements()
            .Where(e => e.Element.Name.LocalName == "Style" && (string?)e.Element.Attribute("TargetType") is "RadioButton" or "controls:SidebarItem" && AppXaml.Setter(e.Element, "UseSystemFocusVisuals") == "True")
            .ToList();
        Assert.True(choices.Count >= 8, $"found {choices.Count} styles");
        Assert.All(choices, c => Assert.True(
            AppXaml.Setter(c.Element, "FocusVisualMargin") is { } margin && !margin.Contains(',', StringComparison.Ordinal),
            $"{c.File}: {AppXaml.Describe(c.Element)} leaves the ring WinUI's sides"));
    }

    [Fact]
    public void Every_style_and_icon_the_app_names_exists()
    {
        // A key that is not there fails only when the page opens. The brushes are made by Theming.
        var literal = new Regex("\"((?:Jf|Icon)[A-Z0-9]\\w*)\"", RegexOptions.CultureInvariant);
        var reference = new Regex(@"\{(?:StaticResource|ThemeResource) ((?:Jf|Icon)[A-Z0-9]\w*)\}", RegexOptions.CultureInvariant);
        var quoted = new Regex(@"'((?:Jf|Icon)[A-Z0-9]\w*)'", RegexOptions.CultureInvariant);
        var defined = AppXaml.Elements().Select(e => AppXaml.Key(e.Element)).OfType<string>().ToHashSet(StringComparer.Ordinal);
        foreach (var path in AppXaml.Files("*.cs").Where(p => p.Contains($"{Path.DirectorySeparatorChar}Theming{Path.DirectorySeparatorChar}", StringComparison.Ordinal)))
        {
            defined.UnionWith(literal.Matches(File.ReadAllText(path)).Select(m => m.Groups[1].Value));
        }

        defined.UnionWith(Enumerable.Range(1, 4).Select(i => $"JfAuroraGlow{i}")); // the field's glows, numbered as they are made
        defined.UnionWith(AppXaml.TypeSizes().Keys); // the look's type sizes, by their numbers

        string[] build = ["JfWebsite", "JfEdition", "JfDistribution"]; // what the build wrote into the app, no resources
        var used = AppXaml.Files("*.cs").SelectMany(path => literal.Matches(File.ReadAllText(path)).Select(m => (path, m.Groups[1].Value)))
            .Where(u => !build.Contains(u.Value))
            .Concat(AppXaml.Files("*.xaml").SelectMany(path =>
            {
                var text = File.ReadAllText(path);
                return reference.Matches(text).Concat(quoted.Matches(text)).Select(m => (path, m.Groups[1].Value));
            }))
            .ToList();
        Assert.True(used.Count > 500, $"found {used.Count} names");
        Assert.All(used, u => Assert.True(defined.Contains(u.Value), $"{Path.GetRelativePath(AppXaml.Folder, u.path)} names {u.Value}, which is not there"));
    }

    [Fact]
    public void Every_design_token_the_app_names_is_in_its_table()
    {
        // One that is not there fails only when it is asked for, and ends the app: v0.1.2's first mini player did not
        // open, and a later one could not slide past the screen's edge. So every text that begins like a token counts,
        // also one chosen by a condition.
        var table = File.ReadAllText(Path.Combine(AppXaml.Folder, "Theming", "TokenValues.cs"));
        var known = Regex.Matches(table, "\\[\"([A-Z][\\w.]*)\"\\] = ").Select(m => m.Groups[1].Value).ToHashSet(StringComparer.Ordinal);
        var groups = string.Join('|', known.Select(key => key.Split('.')[0]).Distinct().Order(StringComparer.Ordinal));
        var code = new Regex($"(?<!\\$)\"((?:{groups})\\.[A-Z0-9]\\w*)\"", RegexOptions.CultureInvariant);
        var xaml = new Regex(@"\{th:Token Key=([\w.]+)", RegexOptions.CultureInvariant);
        var used = AppXaml.Files("*.cs").Where(p => Path.GetFileName(p) != "TokenValues.cs").SelectMany(p => code.Matches(File.ReadAllText(p)).Select(m => (Path: p, Key: m.Groups[1].Value)))
            .Concat(AppXaml.Files("*.xaml").SelectMany(p => xaml.Matches(File.ReadAllText(p)).Select(m => (Path: p, Key: m.Groups[1].Value))))
            .ToList();
        Assert.Contains(used, u => u.Key == "MiniWindow.SlideOutMs");
        Assert.True(used.Count > 60, $"found {used.Count} names");
        Assert.All(used, u => Assert.True(known.Contains(u.Key), $"{Path.GetRelativePath(AppXaml.Folder, u.Path)} names the token {u.Key}, which TokenValues does not have"));
    }

    private static void Capsule(IReadOnlyDictionary<string, XElement> styles, string kind)
    {
        var radius = AppXaml.Value(styles, kind, "CornerRadius") ?? string.Empty;
        Assert.True(radius.Contains("Radius.Full", StringComparison.Ordinal) || radius.Contains("JfFullRadius", StringComparison.Ordinal), $"{kind} has the radius {radius}");
        Assert.Equal("True", AppXaml.Value(styles, kind, "th:Corners.Fit"));
    }

    private static double Number(IReadOnlyDictionary<string, XElement> styles, string kind, string property)
    {
        var value = AppXaml.Value(styles, kind, property);
        Assert.True(value is not null, $"{kind} does not say its {property}");
        return AppXaml.TypeSizes().TryGetValue(AppXaml.Named(value!), out var size) ? size : double.Parse(value!, CultureInfo.InvariantCulture);
    }
}
