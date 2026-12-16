namespace Jellyfesh.Core;

/// <summary>
/// This PC as the Jellyfesh Pro server is told it when a code signs it in (ADR-0043 §2): the system
/// and its version, and the model from the firmware (never the name its owner gave it).
/// </summary>
public static class ProDevice
{
    /// <summary>"Windows 11 (10.0.26100)": Windows 10's version numbers with build 22000 or later are Windows 11.</summary>
    public static string Os(Version version)
    {
        ArgumentNullException.ThrowIfNull(version);
        string number = $"{version.Major}.{version.Minor}.{version.Build}";
        string name = version.Major == 10 && version.Build >= 22000 ? "Windows 11" : version.Major == 10 ? "Windows 10" : "Windows";
        return $"{name} ({number})";
    }

    /// <summary>
    /// "Microsoft Surface Laptop 7" from the firmware's manufacturer and product names, the maker once,
    /// without what firmware writes when nobody filled the fields in; empty when it gives neither.
    /// </summary>
    public static string Model(string? manufacturer, string? product)
    {
        string maker = Usable(manufacturer);
        string name = Usable(product);
        if (name.Length == 0)
        {
            return maker;
        }

        return maker.Length == 0 || name.StartsWith(maker, StringComparison.OrdinalIgnoreCase) ? name : $"{maker} {name}";
    }

    private static string Usable(string? value)
    {
        string text = (value ?? string.Empty).Trim();
        string lower = text.ToUpperInvariant();
        bool placeholder = lower.Length == 0
            || lower.Contains("TO BE FILLED", StringComparison.Ordinal)
            || lower.Contains("NOT SPECIFIED", StringComparison.Ordinal)
            || lower.Contains("DEFAULT STRING", StringComparison.Ordinal)
            || lower.Contains("SYSTEM PRODUCT NAME", StringComparison.Ordinal)
            || lower.Contains("SYSTEM MANUFACTURER", StringComparison.Ordinal)
            || lower is "NONE" or "O.E.M." or "OEM";
        return placeholder ? string.Empty : text;
    }
}
