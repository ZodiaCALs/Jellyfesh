using System.Globalization;
using System.Text.RegularExpressions;
using System.Xml.Linq;

namespace Jellyfesh.Tests.Support;

/// <summary>
/// The app's XAML and C#, read as text: the XAML compiler runs only on Windows, and the rules the
/// views keep (their shapes, their button kinds, the resources they name) can be checked everywhere.
/// </summary>
internal static partial class AppXaml
{
    public const string ThemingNamespace = "using:Jellyfesh.App.Theming";

    public const string ControlsNamespace = "using:Jellyfesh.App.Controls";

    private const string XamlNamespace = "http://schemas.microsoft.com/winfx/2006/xaml";

    public static string Folder { get; } = Contract.PathOf("platforms", "windows", "src", "Jellyfesh.App");

    /// <summary>Every element of every XAML file, with its file's path in the app's folder.</summary>
    public static IEnumerable<(string File, XElement Element)> Elements()
    {
        foreach (var path in Files("*.xaml"))
        {
            var document = XDocument.Load(path, LoadOptions.SetLineInfo);
            var name = Path.GetRelativePath(Folder, path);
            foreach (var element in document.Descendants())
            {
                yield return (name, element);
            }
        }
    }

    /// <summary>The app's files like <paramref name="pattern"/>, without what a build made.</summary>
    public static IEnumerable<string> Files(string pattern) =>
        Directory.EnumerateFiles(Folder, pattern, SearchOption.AllDirectories)
            .Where(p => !p.Contains($"{Path.DirectorySeparatorChar}obj{Path.DirectorySeparatorChar}", StringComparison.Ordinal)
                && !p.Contains($"{Path.DirectorySeparatorChar}bin{Path.DirectorySeparatorChar}", StringComparison.Ordinal))
            .Order(StringComparer.Ordinal);

    /// <summary>The styles with a key, by it: the app's, before one a page has of the same name for itself.</summary>
    public static Dictionary<string, XElement> Styles() =>
        Elements().Where(e => e.Element.Name.LocalName == "Style" && Key(e.Element) is not null)
            .OrderBy(e => e.File.StartsWith("Styles", StringComparison.Ordinal) ? 0 : 1)
            .GroupBy(e => Key(e.Element)!, StringComparer.Ordinal)
            .ToDictionary(g => g.Key, g => g.First().Element, StringComparer.Ordinal);

    /// <summary>What a style sets <paramref name="property"/> to, itself or through the styles it is based on.</summary>
    public static string? Value(IReadOnlyDictionary<string, XElement> styles, string key, string property)
    {
        for (var style = styles.GetValueOrDefault(key); style is not null; style = BasedOn(style) is { } from ? styles.GetValueOrDefault(from) : null)
        {
            if (Setter(style, property) is { } value)
            {
                return value;
            }
        }

        return null;
    }

    /// <summary>The type sizes that are resources of the look, by their keys (Theming/LookResources): JfType13 is 13 at the standard Text Size.</summary>
    public static Dictionary<string, double> TypeSizes() =>
        SizeList().Match(File.ReadAllText(Path.Combine(Folder, "Theming", "LookResources.cs"))).Groups[1].Value
            .Split(',', StringSplitOptions.TrimEntries).ToDictionary(size => "JfType" + size, size => double.Parse(size, CultureInfo.InvariantCulture), StringComparer.Ordinal);

    public static string? Key(XElement element) => (string?)element.Attribute(XName.Get("Key", XamlNamespace));

    /// <summary>The key of the style a style is based on.</summary>
    public static string? BasedOn(XElement style) => (string?)style.Attribute("BasedOn") is { } from ? Named(from) : null;

    /// <summary>The key of an element's style, or null when it names none.</summary>
    public static string? StyleOf(XElement element) => (string?)element.Attribute("Style") is { } style ? Named(style) : null;

    /// <summary>The key in "{StaticResource JfPillStyle}".</summary>
    public static string Named(string reference) => ReferencedKey().Match(reference).Groups[1].Value;

    /// <summary>The value of a style's own setter for <paramref name="property"/>.</summary>
    public static string? Setter(XElement style, string property) =>
        style.Elements().Where(e => e.Name.LocalName == "Setter" && (string?)e.Attribute("Property") == property).Select(e => (string?)e.Attribute("Value")).FirstOrDefault();

    /// <summary>An element as a failed check names it: its type, its name and its line.</summary>
    public static string Describe(XElement element)
    {
        var name = (string?)element.Attribute(XName.Get("Name", XamlNamespace)) ?? (string?)element.Attribute(XName.Get("Uid", XamlNamespace)) ?? Key(element);
        return element.Name.LocalName + (name is null ? string.Empty : $" {name}") + $" (line {((System.Xml.IXmlLineInfo)element).LineNumber})";
    }

    [GeneratedRegex(@"(\w+)\}?$")]
    private static partial Regex ReferencedKey();

    [GeneratedRegex(@"double\[\] Sizes = \[([\d., ]+)\]")]
    private static partial Regex SizeList();
}
