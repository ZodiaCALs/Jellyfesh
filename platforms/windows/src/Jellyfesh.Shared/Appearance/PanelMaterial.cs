namespace Jellyfesh.Appearance;

/// <summary>
/// What menus and popovers open on (docs/ui.md, "Rows, glass and Misty 1.2", v0.0.10; Misty 1.2
/// MAT-05): Settings › Appearance › Transparency › Panel Material.
/// </summary>
public enum PanelMaterial
{
    /// <summary>Solid Cloud, the default: a list behind a menu never shows through.</summary>
    Solid,

    /// <summary>A 90 % Cloud fill over the Veil's blur (in-app acrylic): the page shows faintly through.</summary>
    Frosted,
}

/// <summary>
/// The Panel Material's rules. The core's settings hold the choice (Settings.PanelMaterial, v0.0.10;
/// its fill is the panel.frosted-alpha token); menus are more opaque than the Veil bar they open
/// over (MAT-06).
/// </summary>
public static class PanelMaterials
{
    /// <summary>Where this device kept the choice before the core held it: moved to the core once, then dropped.</summary>
    public const string PreferenceKey = "panel-material";

    /// <summary>A kept choice: anything but "frosted" reads as the default, Solid.</summary>
    public static PanelMaterial Parse(string? value) =>
        string.Equals(value, "frosted", StringComparison.Ordinal) ? PanelMaterial.Frosted : PanelMaterial.Solid;

    /// <summary>How a choice is kept.</summary>
    public static string Format(PanelMaterial material) => material == PanelMaterial.Frosted ? "frosted" : "solid";

    /// <summary>
    /// The material in use: the choice, unless glass is solid anyway (Reduce Motion and
    /// Transparency, the system's transparency effects off, high contrast, battery saver, or no live
    /// blur), when it is Solid.
    /// </summary>
    public static PanelMaterial InUse(PanelMaterial choice, bool solidOnly) => solidOnly ? PanelMaterial.Solid : choice;
}
