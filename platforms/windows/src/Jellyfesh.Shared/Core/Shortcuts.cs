namespace Jellyfesh.Core;

// The app's shortcut keys (ADR-0052, docs/shortcut-keys.md): the core knows which key does what; the app
// reads a press, asks (ICoreClient.ShortcutFor), does the command and shows the keys the look lists.

/// <summary>Something a key can do, in the order lists and settings show them. The app does it and names it.</summary>
public enum ShortcutCommand
{
    PlayPause,
    Stop,
    Next,
    Previous,

    /// <summary>5 seconds on.</summary>
    SkipForward,

    /// <summary>5 seconds back.</summary>
    SkipBack,
    VolumeUp,
    VolumeDown,
    Mute,
    Shuffle,

    /// <summary>The next repeat mode.</summary>
    Repeat,

    /// <summary>The heart of the song playing.</summary>
    Like,

    /// <summary>Shows Now Playing, or closes it.</summary>
    NowPlaying,

    /// <summary>Now Playing's lyrics.</summary>
    Lyrics,

    /// <summary>Now Playing's queue.</summary>
    Queue,

    /// <summary>Show Translations.</summary>
    Translations,
    DesktopLyrics,
    MiniPlayer,

    /// <summary>The page shown.</summary>
    Refresh,
    Home,
    ForYou,
    Albums,
    Artists,
    Songs,
    Playlists,
    Favourites,
    Downloads,
    Search,
    Sources,
    Settings,

    /// <summary>Closes Now Playing first.</summary>
    Back,
}

/// <summary>Where a command belongs in a list of them.</summary>
public enum ShortcutGroup
{
    Playback,
    View,
    Go,
}

/// <summary>A key with what is held, as the app shows it.</summary>
/// <param name="Text">What is stored ("Ctrl+Shift+K"), the same on every platform; never shown.</param>
/// <param name="Caps">The key caps, in order ("Ctrl", "Shift", "K"). Only "Space" is a word to translate.</param>
/// <param name="WhileTyping">It works while a text field has the focus too.</param>
public sealed record ShortcutChord(string Text, IReadOnlyList<string> Caps, bool WhileTyping)
{
    public bool Equals(ShortcutChord? other) => other is not null && Text == other.Text && WhileTyping == other.WhileTyping && Caps.SequenceEqual(other.Caps);

    public override int GetHashCode() => HashCode.Combine(Text, WhileTyping);
}

/// <summary>A command and the keys it has now.</summary>
/// <param name="Chords">The keys, the one to show first; none when it has no key. No key is in two commands.</param>
/// <param name="Changed">They are not Windows' own.</param>
public sealed record Shortcut(ShortcutCommand Command, ShortcutGroup Group, IReadOnlyList<ShortcutChord> Chords, bool Changed)
{
    public bool Equals(Shortcut? other) =>
        other is not null && Command == other.Command && Group == other.Group && Changed == other.Changed && Chords.SequenceEqual(other.Chords);

    public override int GetHashCode() => HashCode.Combine(Command, Group, Changed, Chords.Count);
}

/// <summary>A key press as the app reports it: what the key is, not what it means.</summary>
/// <param name="Key">
/// The character it types alone on the person's layout ("k", "ö", ","), or its name ("Space", "Left",
/// "F5", "Escape"; "Shift" for any key that is only held with others). Empty for what is no key by
/// itself: a dead key, an input method at work, a character typed with AltGr.
/// </param>
/// <param name="Cmd">The Windows key.</param>
/// <param name="Shifted">The character it types with Shift, for toolkits that name digits by what they type; Windows names them by their key.</param>
/// <param name="Latin">The character it types on a layout with Latin letters, likewise.</param>
public sealed record PressedKey(string Key, bool Ctrl = false, bool Cmd = false, bool Alt = false, bool Shift = false, string Shifted = "", string Latin = "");

/// <summary>A shortcut setting's row in a plugin's settings form.</summary>
/// <param name="Setting">The setting's name in the plugin's schema.</param>
/// <param name="Shortcut">Its command, with the keys it has with the form's settings.</param>
public sealed record ShortcutRow(string Setting, Shortcut Shortcut);

/// <summary>What the person does with a command's key in that form.</summary>
public abstract record ShortcutChoice
{
    private ShortcutChoice() { }

    /// <summary>They pressed a key while its row listens. Every press goes to the core, Esc and Backspace too.</summary>
    public sealed record Press(PressedKey Key) : ShortcutChoice;

    public sealed record NoKey : ShortcutChoice;

    /// <summary>Windows' own keys again.</summary>
    public sealed record Reset : ShortcutChoice;
}

/// <summary>A setting to change: its name in the plugin's schema and its new value.</summary>
public sealed record ShortcutChange(string Setting, string Value);

/// <summary>What comes of a <see cref="ShortcutChoice"/>.</summary>
public abstract record ShortcutAnswer
{
    private ShortcutAnswer() { }

    /// <summary>Only keys to hold are down: go on listening.</summary>
    public sealed record Waiting : ShortcutAnswer;

    /// <summary>Esc: stop, and change nothing.</summary>
    public sealed record Cancelled : ShortcutAnswer;

    /// <summary>Stop, and make these changes (none when it was so already).</summary>
    public sealed record Done(IReadOnlyList<ShortcutChange> Changes) : ShortcutAnswer;

    /// <summary>Another command has the key: stop, and offer Replace, which makes these changes.</summary>
    public sealed record InUse(ShortcutChord Chord, ShortcutCommand By, IReadOnlyList<ShortcutChange> Changes) : ShortcutAnswer;

    /// <summary>The command cannot have the key: say why, and go on listening. No chord for an unknown key.</summary>
    public sealed record Refused(ShortcutChord? Chord, ShortcutRefusal Reason) : ShortcutAnswer;
}

/// <summary>Why a command cannot have a key.</summary>
public enum ShortcutRefusal
{
    /// <summary>Not a key that can be told from others.</summary>
    UnknownKey,

    /// <summary>Text fields copy, paste, select, undo or delete with it.</summary>
    TextEditing,

    /// <summary>It moves around in the app: Tab, Enter, Esc, the arrows and the page keys alone.</summary>
    Navigation,

    /// <summary>Windows uses it: Alt+F4, the Windows key.</summary>
    System,

    /// <summary>The app has it for something that keeps its key.</summary>
    App,
}
