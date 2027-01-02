using Jellyfesh.Appearance;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Windows.UI;
using Windows.UI.ViewManagement;

namespace Jellyfesh.App.Theming;

/// <summary>
/// The app's colours as shared brush resources (JfInk90, JfAccent, …) whose colours come from the
/// core's Theme slice (Misty PLT-03): one hue, resolved by the core, identical on every platform.
/// Brushes are created once and their colours changed in place, so a new hue restyles every
/// element without re-templating. A hue change crossfades over dur-4 with the Fluid curve, driven
/// per frame only for those 600 ms; under reduced motion the crossfade is short (dur-1). Glass brushes (in-app acrylic
/// tinted Clear, Mist and Veil) fall back to solid Cloud when transparency is off. The
/// Transparency setting sets each grade's tint opacity through the glass-alpha port
/// (platforms/shared/csharp, tests/contract/glass-alpha.json): the token's own alpha at 50 %,
/// opaque toward Solid (solid Cloud at 0 %), half the alpha toward Clear. Menus and popovers open on
/// the Panel Material (docs/ui.md v0.0.10; Misty 1.2 MAT-05, MAT-06): solid Cloud, or with Frosted a
/// 90 % Cloud fill over in-app acrylic; solid whenever glass is (transparency off, high contrast,
/// battery saver, Reduce Motion and Transparency). The system's menu and flyout presenters take it
/// through their lightweight-styling resources, with one hairline edge (line-soft) and radius r-lg;
/// their own shadow is the one shadow. A glass style (v0.1.1, ADR-0039, Jellyfesh Pro) scales each
/// grade's tint alpha and, for Smoked, Milky and Deep, tints every grade with its own colour; in-app
/// acrylic keeps the system's blur and saturation (GlassStyles).
/// </summary>
internal static class ThemeBrushes
{
    private static readonly Dictionary<string, SolidColorBrush> Solid = [];
    private static readonly Dictionary<string, AcrylicBrush> Glass = [];
    private static readonly List<(RadialGradientBrush Brush, string Color, double Alpha)> Auroras = [];
    private static readonly SolidColorBrush MistSurface = new();
    private static readonly SolidColorBrush VeilSurface = new();
    private static readonly AcrylicBrush Panel = new();

    /// <summary>The line around the place shown in high contrast, where a tint of the accent is no colour of Windows'; else nothing.</summary>
    private static readonly SolidColorBrush ContrastLine = new(Microsoft.UI.Colors.Transparent);
    private static PanelMaterial _panelMaterial = PanelMaterial.Solid;
    private static ThemePalette _current = FallbackTheme.Value.Light;
    private static ThemePalette? _from;
    private static ThemePalette? _to;
    private static DateTime _fadeStart;
    private static TimeSpan _fadeDuration = TokenValues.Duration(4);
    private static bool _rendering;
    private static bool _solidGlass;
    private static float _transparency = global::Jellyfesh.Shared.Glass.DefaultTransparency;
    private static GlassRecipe _recipe = GlassRecipe.Standard;

    /// <summary>WinUI's resources that are filled with the accent, each with its PointerOver and Pressed.</summary>
    private static readonly string[] AccentFills =
    [
        "ToggleSwitchFillOn", "ToggleSwitchStrokeOn",
        "RadioButtonOuterEllipseCheckedFill", "RadioButtonOuterEllipseCheckedStroke",
        "CheckBoxCheckBackgroundFillChecked", "CheckBoxCheckBackgroundStrokeChecked",
        "CheckBoxCheckBackgroundFillIndeterminate", "CheckBoxCheckBackgroundStrokeIndeterminate",
        "SliderTrackValueFill", "SliderThumbBackground",
    ];

    /// <summary>What stands on those fills: the switch's knob, the dot and the tick.</summary>
    private static readonly string[] AccentMarks =
    [
        "ToggleSwitchKnobFillOn", "RadioButtonCheckGlyphFill", "CheckBoxCheckGlyphForegroundChecked", "CheckBoxCheckGlyphForegroundIndeterminate",
    ];

    /// <summary>Adds the brushes to the application's resources (before any XAML that uses them loads).</summary>
    public static void Install(ResourceDictionary resources)
    {
        foreach (var (key, color) in TokenValues.Brushes)
        {
            var brush = new SolidColorBrush(ToColor(_current[color]));
            Solid[key] = brush;
            resources[key] = brush;
        }

        foreach (var (key, tint) in new[] { ("JfGlassClear", "JfTintClear"), ("JfGlassMist", "JfTintMist"), ("JfGlassVeil", "JfTintVeil") })
        {
            var brush = new AcrylicBrush { FallbackColor = Solid["JfCloud"].Color };
            Glass[key] = brush;
            resources[key] = brush;
            ApplyGlass(key, tint);
        }

        // Grouped surfaces (Settings groups, cards): the Mist tint without live blur (Luminous), so a
        // screen stays within the glass budget.
        resources["JfMistSurface"] = MistSurface;

        // What stands on Now Playing's stage beside the dock: the Veil tint without a live blur, over a
        // backdrop that is a blurred picture already (ADR-0039: the dock is the one live blur there).
        resources["JfVeilSurface"] = VeilSurface;
        resources["JfContrastLine"] = ContrastLine;

        // Menus and popovers (the song menu, More, the quality menu, Devices, the volume) on the
        // Panel Material, more opaque than the Veil bar they open over.
        resources["JfPanelMaterial"] = Panel;
        resources["MenuFlyoutPresenterBackground"] = Panel;
        resources["FlyoutPresenterBackground"] = Panel;
        resources["MenuFlyoutPresenterBorderBrush"] = Solid["JfLineSoft"];
        resources["FlyoutBorderThemeBrush"] = Solid["JfLineSoft"];

        ApplyToControls(resources);

        // Their edge's thickness is in Styles/Controls.xaml and their radius r-lg the look's (LookResources).
        ApplyPanel();

        // The Luminous field: four large glows at the theme hue over the sky, as strong as
        // field.aurora-strength (Jellyfesh.Drawing.AuroraField, shared with the tests).
        var strength = TokenValues.Number("Field.AuroraStrength");
        for (var i = 0; i < AuroraField.Glows.Count; i++)
        {
            resources[$"JfAuroraGlow{i + 1}"] = Aurora(AuroraField.Glows[i], strength);
        }

        ApplySurfaces();
    }

    /// <summary>
    /// WinUI's own controls in the theme's colours, never the system's blue (docs/ui.md, "The accent"): put into
    /// the application's resources, and into a dialog's own, whose controls would find WinUI's first.
    /// </summary>
    public static void ApplyToControls(ResourceDictionary resources)
    {
        // Switches, round marks, check boxes, sliders and progress in the accent.
        foreach (var (state, fill) in new[] { ("", "JfAccent"), ("PointerOver", "JfAccentHover"), ("Pressed", "JfAccentPress") })
        {
            foreach (var key in AccentFills)
            {
                resources[key + state] = Solid[fill];
            }

            foreach (var key in AccentMarks)
            {
                resources[key + state] = Solid["JfOnAccent"];
            }
        }

        resources["ProgressBarForeground"] = Solid["JfAccent"];
        resources["ProgressRingForegroundThemeBrush"] = Solid["JfAccent"];
        resources["TextControlBorderBrushFocused"] = Solid["JfAccent"];

        // List rows as macOS's (TrackRows): the theme's fill under the pointer, the press fill, and a
        // chosen row (the queue's, a playlist's) in the fill too, without the system's accent pill.
        resources["ListViewItemBackgroundPointerOver"] = Solid["JfFill"];
        resources["ListViewItemBackgroundPressed"] = Solid["JfFillPress"];
        resources["ListViewItemBackgroundSelected"] = Solid["JfFill"];
        resources["ListViewItemBackgroundSelectedPointerOver"] = Solid["JfFillHover"];
        resources["ListViewItemBackgroundSelectedPressed"] = Solid["JfFillPress"];
        resources["ListViewItemSelectionIndicatorVisualEnabled"] = false;

        // A card says that it is pointed at by itself (it lifts, and shows Play and More): no box around it.
        foreach (var key in new[] { "GridViewItemBackgroundPointerOver", "GridViewItemBackgroundPressed", "GridViewItemPointerOverBorderBrush" })
        {
            resources[key] = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        }

        // The keyboard's focus in the accent, as on every button, around rows and cards too.
        foreach (var kind in new[] { "ListViewItem", "GridViewItem" })
        {
            resources[kind + "FocusVisualPrimaryBrush"] = Solid["JfAccentText"];
            resources[kind + "FocusVisualSecondaryBrush"] = Solid["JfSky"];
        }

        resources["FocusStrokeColorOuterBrush"] = Solid["JfAccentText"];
        resources["FocusStrokeColorInnerBrush"] = Solid["JfSky"];
        resources["SystemControlFocusVisualPrimaryBrush"] = Solid["JfAccentText"];
        resources["SystemControlFocusVisualSecondaryBrush"] = Solid["JfSky"];
    }

    /// <summary>Restyles every brush for <paramref name="palette"/>: a crossfade as long as <paramref name="pace"/> (Movement.Colours), or at once.</summary>
    public static void Apply(ThemePalette palette, Pace pace)
    {
        ContrastLine.Color = Microsoft.UI.Colors.Transparent;
        if (pace.IsAtOnce || ReferenceEquals(palette, _current))
        {
            StopFade();
            Set(palette, palette, 1);
            _current = palette;
            return;
        }

        _from = _current;
        _to = palette;
        _fadeStart = DateTime.UtcNow;
        _fadeDuration = TimeSpan.FromMilliseconds(pace.Ms);
        if (!_rendering)
        {
            CompositionTarget.Rendering += OnRendering;
            _rendering = true;
        }
    }

    /// <summary>Solid Cloud instead of glass: transparency effects off, battery saver, high contrast, reduce effects.</summary>
    public static void SetSolidGlass(bool solid)
    {
        _solidGlass = solid;
        ApplyGlass("JfGlassClear", "JfTintClear");
        ApplyGlass("JfGlassMist", "JfTintMist");
        ApplyGlass("JfGlassVeil", "JfTintVeil");
        ApplySurfaces();
        ApplyPanel();
    }

    /// <summary>Menus and popovers open on solid Cloud, and nothing behind it shows through.</summary>
    public static bool PanelIsSolid => Panel.AlwaysUseFallback;

    /// <summary>Settings › Appearance › Transparency › Panel Material: what menus and popovers open on.</summary>
    public static void SetPanelMaterial(PanelMaterial material)
    {
        _panelMaterial = material;
        ApplyPanel();
    }

    /// <summary>The Transparency setting (0 solid … 1 clearest): re-tints the three glass grades at once.</summary>
    public static void SetTransparency(float transparency)
    {
        if (transparency == _transparency)
        {
            return;
        }

        _transparency = transparency;
        ApplyGlass("JfGlassClear", "JfTintClear");
        ApplyGlass("JfGlassMist", "JfTintMist");
        ApplyGlass("JfGlassVeil", "JfTintVeil");
        ApplySurfaces();
    }

    /// <summary>The glass style's recipe (ADR-0039), from the look: re-tints the three grades and the grouped surfaces.</summary>
    public static void SetGlassStyle(GlassRecipe recipe)
    {
        if (recipe == _recipe)
        {
            return;
        }

        _recipe = recipe;
        ApplyGlass("JfGlassClear", "JfTintClear");
        ApplyGlass("JfGlassMist", "JfTintMist");
        ApplyGlass("JfGlassVeil", "JfTintVeil");
        ApplySurfaces();
    }

    /// <summary>High contrast: the system's colours instead of the theme's.</summary>
    public static void ApplyHighContrast(UISettings ui)
    {
        StopFade();
        var text = ui.UIElementColor(UIElementType.WindowText);
        var window = ui.UIElementColor(UIElementType.Window);
        var highlight = ui.UIElementColor(UIElementType.Highlight);
        var highlightText = ui.UIElementColor(UIElementType.HighlightText);
        foreach (var (key, brush) in Solid)
        {
            brush.Color = key switch
            {
                "JfSky" or "JfSkyHigh" or "JfCloud" or "JfCloudSoft" or "JfAurora1" or "JfAurora2" or "JfAurora3" => window,
                "JfAccent" or "JfAccentHover" or "JfAccentPress" or "JfAccentText" => highlight,
                "JfOnAccent" => highlightText,
                "JfAccentSoft" or "JfFill" or "JfFillHover" or "JfFillPress" or "JfInk06" or "JfInk10" => window,
                _ => text,
            };
        }

        ContrastLine.Color = highlight;
        SetSolidGlass(true);
    }

    private static void OnRendering(object? sender, object e)
    {
        if (_from is null || _to is null)
        {
            StopFade();
            return;
        }

        var t = (DateTime.UtcNow - _fadeStart).TotalMilliseconds / _fadeDuration.TotalMilliseconds;
        Set(_from, _to, TokenValues.Fluid.Ease(t));
        if (t >= 1)
        {
            _current = _to;
            StopFade();
        }
    }

    private static void StopFade()
    {
        if (_rendering)
        {
            CompositionTarget.Rendering -= OnRendering;
            _rendering = false;
        }

        _from = _to = null;
    }

    private static void Set(ThemePalette from, ThemePalette to, double t)
    {
        foreach (var (key, color) in TokenValues.Brushes)
        {
            var a = from[color] ?? to[color];
            var b = to[color] ?? a;
            if (a is { } ca && b is { } cb)
            {
                Solid[key].Color = ToColor(Rgba.Lerp(ca, cb, t));
            }
        }

        ApplyGlass("JfGlassClear", "JfTintClear");
        ApplyGlass("JfGlassMist", "JfTintMist");
        ApplyGlass("JfGlassVeil", "JfTintVeil");
        ApplySurfaces();
        ApplyPanel();
        foreach (var (brush, color, alpha) in Auroras)
        {
            var a = from[color] ?? to[color];
            var b = to[color] ?? a;
            if (a is { } ca && b is { } cb)
            {
                var c = ToColor(Rgba.Lerp(ca, cb, t));
                brush.GradientStops[0].Color = Color.FromArgb((byte)Math.Round(c.A * alpha), c.R, c.G, c.B);
                brush.GradientStops[1].Color = Color.FromArgb(0, c.R, c.G, c.B);
            }
        }
    }

    /// <summary>
    /// The brushes that follow the glass setting without being glass: grouped surfaces in the Mist
    /// tint and the stage's buttons in the Veil tint, each at its glass alpha (solid Cloud when glass
    /// is off), and the fade above the player.
    /// </summary>
    private static void ApplySurfaces()
    {
        if (!Solid.TryGetValue("JfTintMist", out var mist) || !Solid.TryGetValue("JfTintVeil", out var veil)
            || !Solid.TryGetValue("JfCloud", out var cloud))
        {
            return; // during Install
        }

        MistSurface.Color = Surface(mist.Color, cloud.Color);
        VeilSurface.Color = Surface(veil.Color, cloud.Color);
    }

    /// <summary>A grade's tint at its glass alpha, for a surface without a live blur; solid Cloud when glass is off or opaque.</summary>
    private static Color Surface(Color grade, Color cloud)
    {
        var tint = StyleTint() ?? grade;
        var alpha = global::Jellyfesh.Shared.Glass.Alpha(GlassStyles.StyledAlpha(grade.A / 255f, _recipe), _transparency);
        return _solidGlass || alpha >= 0.999f ? cloud : Color.FromArgb((byte)Math.Round(alpha * 255), tint.R, tint.G, tint.B);
    }

    /// <summary>The Panel Material in use: Frosted only while chosen and glass may be translucent, else solid Cloud.</summary>
    private static void ApplyPanel()
    {
        if (!Solid.TryGetValue("JfCloud", out var cloud))
        {
            return; // during Install
        }

        var c = cloud.Color;
        Panel.TintColor = Color.FromArgb(255, c.R, c.G, c.B);
        var fill = TokenValues.Number("Panel.FrostedAlpha");
        Panel.TintOpacity = fill;
        Panel.TintLuminosityOpacity = fill;
        Panel.FallbackColor = Color.FromArgb(255, c.R, c.G, c.B);
        Panel.AlwaysUseFallback = PanelMaterials.InUse(_panelMaterial, _solidGlass) == PanelMaterial.Solid;
    }

    private static void ApplyGlass(string key, string tintKey)
    {
        if (!Glass.TryGetValue(key, out var brush))
        {
            return; // during Install, before every grade exists
        }

        var grade = Solid[tintKey].Color;
        var tint = StyleTint() ?? grade;
        var alpha = global::Jellyfesh.Shared.Glass.Alpha(GlassStyles.StyledAlpha(grade.A / 255f, _recipe), _transparency);
        brush.TintColor = Color.FromArgb(255, tint.R, tint.G, tint.B);
        brush.TintOpacity = alpha;
        brush.TintLuminosityOpacity = alpha;
        brush.FallbackColor = Solid["JfCloud"].Color;
        // Opaque glass is the solid Cloud look (and costs no blur).
        brush.AlwaysUseFallback = _solidGlass || alpha >= 0.999f;
    }

    /// <summary>The glass style's own tint (Smoked, Milky, Deep) as it crossfades with the theme, or null for each grade's.</summary>
    private static Color? StyleTint()
    {
        if (_recipe.Tint is not { } name)
        {
            return null;
        }

        foreach (var (key, color) in TokenValues.Brushes)
        {
            if (color == name && Solid.TryGetValue(key, out var brush))
            {
                return brush.Color;
            }
        }

        return null;
    }

    private static RadialGradientBrush Aurora(AuroraGlow glow, double strength)
    {
        var c = ToColor(_current[glow.Color]);
        var alpha = glow.Alpha(strength);
        var brush = new RadialGradientBrush
        {
            Center = new Windows.Foundation.Point(glow.X, glow.Y),
            GradientOrigin = new Windows.Foundation.Point(glow.X, glow.Y),
            RadiusX = glow.RadiusX,
            RadiusY = glow.RadiusY,
            MappingMode = BrushMappingMode.RelativeToBoundingBox,
        };
        brush.GradientStops.Add(new GradientStop { Color = Color.FromArgb((byte)Math.Round(c.A * alpha), c.R, c.G, c.B), Offset = 0 });
        brush.GradientStops.Add(new GradientStop { Color = Color.FromArgb(0, c.R, c.G, c.B), Offset = glow.FadeEnd });
        Auroras.Add((brush, glow.Color, alpha));
        return brush;
    }

    /// <summary>A brush of its own in the colour <paramref name="key"/> (JfCloud, …) has in a palette, for a window without the app's resources.</summary>
    public static SolidColorBrush Of(ThemePalette palette, string key) => new(In(palette, key));

    /// <summary>That colour as 0xRRGGBB, for what Windows draws.</summary>
    public static uint Rgb(ThemePalette palette, string key)
    {
        var c = In(palette, key);
        return ((uint)c.R << 16) | ((uint)c.G << 8) | c.B;
    }

    private static Color In(ThemePalette palette, string key) => ToColor(palette[TokenValues.Brushes.First(b => b.Key == key).Color]);

    public static Color ToColor(Rgba? rgba) =>
        rgba is { } c ? Color.FromArgb(c.A, c.R, c.G, c.B) : Color.FromArgb(0, 0, 0, 0);
}
