using System.Globalization;
using System.Text;
using Jellyfesh.Settings;

namespace Jellyfesh.Appearance;

/// <summary>
/// The interface font (ADR-0039): Customize's Typeface is a font setting (<c>"format": "font"</c>,
/// plugin API 1.6) whose value is one of its presets (System, Rounded, Serif, Monospaced) or the
/// family name of a font installed on this PC. The picker lists the presets, then the installed
/// families (DirectWrite's system collection), searchable; the core reads the family into the look,
/// and XAML draws it with the typeface's faces after it, so a missing family falls back cleanly.
/// Jellyfesh adds no fonts (ADR-0020).
/// </summary>
public static class FontChoices
{
    /// <summary>The longest family name a font setting keeps (jf_plugin_model::MAX_FONT_NAME).</summary>
    public const int MaxNameLength = 128;

    private static readonly string[] Signs = ["Webdings", "Wingdings", "Marlett", "MDL2 Assets", "Fluent Icons", "Bookshelf Symbol", "MS Outlook", "MS Reference Specialty", "MT Extra"];

    /// <summary>
    /// The families to offer: each once (the first spelling kept), without empty or too long names,
    /// vertical ones ("@…") or the presets' values, sorted, and filtered by <paramref name="query"/>
    /// (any part, case and accents aside).
    /// </summary>
    public static IReadOnlyList<string> Families(IEnumerable<string> installed, IEnumerable<string>? presets = null, string query = "")
    {
        var seen = new HashSet<string>((presets ?? []).Select(Fold), StringComparer.Ordinal);
        var families = new List<string>();
        foreach (var name in installed)
        {
            var family = name.Trim();
            if (family.Length == 0 || family.Length > MaxNameLength || family.StartsWith('@') || !seen.Add(Fold(family)))
            {
                continue;
            }

            families.Add(family);
        }

        families.Sort(StringComparer.CurrentCultureIgnoreCase);
        var wanted = Fold(query);
        return wanted.Length == 0 ? families : families.Where(f => Fold(f).Contains(wanted, StringComparison.Ordinal)).ToList();
    }

    /// <summary>The picker's suggestions: the presets matching <paramref name="query"/>, then the families.</summary>
    public static IReadOnlyList<SettingChoice> Suggestions(IReadOnlyList<SettingChoice> presets, IEnumerable<string> installed, string query)
    {
        var wanted = Fold(query);
        var shown = wanted.Length == 0
            ? presets
            : presets.Where(p => Fold(p.Title).Contains(wanted, StringComparison.Ordinal) || Fold(p.Value).Contains(wanted, StringComparison.Ordinal)).ToList();
        return [.. shown, .. Families(installed, presets.Select(p => p.Value), query).Select(f => new SettingChoice(f, f))];
    }

    /// <summary>What the picker shows for a value: a preset's title, else the family name.</summary>
    public static string Title(string value, IReadOnlyList<SettingChoice> presets) =>
        presets.FirstOrDefault(p => p.Value == value)?.Title ?? value;

    /// <summary>Whether a value is a family this PC lacks (a preset never is): the form says the system's font stands in.</summary>
    public static bool IsMissing(string value, IReadOnlyList<SettingChoice> presets, IEnumerable<string> installed)
    {
        var family = value.Trim();
        if (family.Length == 0 || presets.Any(p => p.Value == value))
        {
            return false;
        }

        var wanted = Fold(family);
        return !installed.Any(f => Fold(f) == wanted);
    }

    /// <summary>
    /// A family as a XAML font list takes it: commas would split it and "#" names a file, so both go;
    /// null or empty for none.
    /// </summary>
    public static string? ForXaml(string? family)
    {
        if (family is null)
        {
            return null;
        }

        var clean = family.Replace(",", " ", StringComparison.Ordinal).Replace("#", " ", StringComparison.Ordinal).Trim();
        return clean.Length is > 0 and <= MaxNameLength ? clean : null;
    }

    /// <summary>A font of signs and pictures: a name written in it cannot be read.</summary>
    public static bool HasOnlySymbols(string family)
    {
        ArgumentNullException.ThrowIfNull(family);
        return family.Equals("Symbol", StringComparison.OrdinalIgnoreCase) || Signs.Any(s => family.Contains(s, StringComparison.OrdinalIgnoreCase));
    }

    /// <summary>Text compared without case or accents.</summary>
    public static string Fold(string text)
    {
        var decomposed = text.Trim().Normalize(NormalizationForm.FormKD);
        var plain = new StringBuilder(decomposed.Length);
        foreach (var c in decomposed)
        {
            if (CharUnicodeInfo.GetUnicodeCategory(c) != UnicodeCategory.NonSpacingMark)
            {
                plain.Append(c);
            }
        }

        return plain.ToString().ToLowerInvariant();
    }
}
