using Jellyfesh.Core;
using Jellyfesh.Formatting;
using Jellyfesh.Settings;

namespace Jellyfesh.ViewModels;

/// <summary>One of the keys in Settings › About › Keyboard Shortcuts: its key caps and what they do.</summary>
public sealed record KeyboardShortcut(IReadOnlyList<string> Caps, string Action)
{
    /// <summary>The keys as one text, for screen readers.</summary>
    public string Keys => string.Join("+", Caps);
}

/// <summary>
/// The keys as the look lists them (ADR-0052): Settings › About › Keyboard Shortcuts, and the key a menu
/// item shows. They follow the look, so a key recorded in Customize shows at once.
/// </summary>
public static class KeyboardShortcuts
{
    /// <summary>The commands that have a key, in the core's order, each with its first.</summary>
    public static IReadOnlyList<KeyboardShortcut> All(LookState look, ILocalizer l)
    {
        ArgumentNullException.ThrowIfNull(look);
        return [.. (look.Shortcuts ?? []).Where(s => s.Chords.Count > 0).Select(s => new KeyboardShortcut(KeyCaps.Of(s.Chords[0], l), Name(s.Command, l)))];
    }

    /// <summary>The key a menu item shows for a command ("Ctrl+M"); empty when it has none.</summary>
    public static string MenuText(LookState look, ShortcutCommand command, ILocalizer l)
    {
        ArgumentNullException.ThrowIfNull(look);
        return look.Shortcuts?.FirstOrDefault(s => s.Command == command) is { Chords: [var first, ..] } ? KeyCaps.Text(first, l) : string.Empty;
    }

    /// <summary>A command's name, as Customize has it.</summary>
    public static string Name(ShortcutCommand command, ILocalizer l)
    {
        ArgumentNullException.ThrowIfNull(l);
        return l.Get("Shortcut_" + command);
    }
}
