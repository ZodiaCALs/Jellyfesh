// Shortcut keys as the core has them (ADR-0052; docs/shortcut-keys.md): the commands, the keys each has
// now, what a pressed key is for, and what comes of a key being recorded. The app has no table of keys of
// its own: it reports each press, does the command the core answers with, and shows what the look lists.

/// Something a key can do (`ShortcutCommand`), in the order lists and settings show them.
enum KeyCommand: Hashable, Sendable, CaseIterable {
    case playPause, stop, next, previous
    /// 5 seconds on, and back.
    case skipForward, skipBack
    case volumeUp, volumeDown, mute, shuffle
    /// The next repeat mode.
    case `repeat`
    /// The heart of the song playing.
    case like
    /// Shows Now Playing, or closes it.
    case nowPlaying
    /// Now Playing's lyrics, and its queue.
    case lyrics, queue
    case translations, desktopLyrics, miniPlayer
    /// Reloads the page shown.
    case refresh
    case home, forYou, albums, artists, songs, playlists, favourites, downloads, search, sources, settings
    /// Closes Now Playing, or goes back to the page before.
    case back
}

/// A key with the modifiers held (`ShortcutChord`), as it is shown and as a menu item's.
struct KeyChord: Hashable, Sendable {
    /// The key caps to show, in order: `⇧`, `⌘`, `K`. Only `Space` is a word to translate.
    var caps: [String]
    /// What is stored, the same on every platform; never shown.
    var text: String
    var ctrl = false
    var cmd = false
    var alt = false
    var shift = false
    /// The character it types, a letter as a capital, or a name (`Space`, `Left`, `F5`).
    var key: String
    /// It works while a text field has the focus too.
    var whileTyping = false
}

/// A command and the keys it has now (`Shortcut`): the one to show first; none when it has none.
struct CommandKeys: Hashable, Sendable {
    var command: KeyCommand
    var chords: [KeyChord]
    /// They are not the Mac's own.
    var changed = false
}

/// A key press as the app reports it (`PressedKey`): what the key is, not what it means.
struct ReportedKey: Hashable, Sendable {
    var ctrl = false
    var cmd = false
    var alt = false
    var shift = false
    /// The character the key types alone, or its name; empty for a key that is none by itself.
    var key: String
    /// The character it types with Shift, and on a layout with Latin letters; empty for none.
    var shifted = ""
    var latin = ""
}

/// A shortcut setting of a plugin's form (`ShortcutRow`): its name in the schema, and its command with the
/// keys it has with the form's settings.
struct KeySetting: Hashable, Sendable {
    var setting: String
    var keys: CommandKeys
}

/// What the person does with a command's key there (`ShortcutChoice`).
enum KeyChoice: Hashable, Sendable {
    /// They pressed a key while its row listens: Esc and Backspace too.
    case press(ReportedKey)
    case noKey
    /// The Mac's own again.
    case reset
}

/// A setting to change, and its new value (`ShortcutChange`).
struct KeyChange: Hashable, Sendable {
    var setting: String
    var value: String
}

/// What comes of it (`ShortcutAnswer`).
enum KeyAnswer: Hashable, Sendable {
    /// Only modifiers are down: go on listening.
    case waiting
    /// Esc: stop, and change nothing.
    case cancelled
    /// Stop, and make these changes.
    case done([KeyChange])
    /// Another command has the key: ask, and make these changes if it is to be replaced.
    case inUse(KeyChord, by: KeyCommand, [KeyChange])
    /// The command cannot have the key: say why, and go on listening. No chord for an unknown key.
    case refused(KeyChord?, KeyRefusal)
}

/// Why a command cannot have a key (`ShortcutRefusal`).
enum KeyRefusal: Hashable, Sendable, CaseIterable {
    case unknownKey, textEditing, navigation, system, browser, app
}
