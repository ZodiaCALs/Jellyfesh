namespace Jellyfesh.Formatting;

/// <summary>
/// Words with a part in bold between ** **, as docs/translations.md writes them: the first word of a line in
/// the plugin guide, which stands elsewhere in other languages.
/// </summary>
public static class Emphasis
{
    /// <summary>The text's parts in order, each with whether it is bold; none is empty.</summary>
    public static IReadOnlyList<(string Text, bool Strong)> Parts(string text)
    {
        ArgumentNullException.ThrowIfNull(text);
        return [.. text.Split("**").Select((part, i) => (part, i % 2 == 1)).Where(p => p.part.Length > 0)];
    }
}
