// What each shortcut key does (ADR-0052): the menus' items and the keys no menu can carry run the same
// commands, whose keys the look lists. A menu item has the first key of its command that has ⌘; the others
// would be taken from text fields, and go through KeyMonitor.

import AppKit
import SwiftUI

extension AppModel {
    /// Does what `command` is for, asked for in `window` (nil: from a menu). False when there is nothing to
    /// do, and the key press goes on to whoever wants it.
    @discardableResult
    func perform(_ command: KeyCommand, in window: NSWindow? = nil) -> Bool {
        switch command {
        case .playPause:
            playback.togglePlayPause()
        case .stop:
            guard playback.hasTrack else { return false }
            playback.stop()
        case .next:
            guard playback.hasTrack else { return false }
            playback.next()
        case .previous:
            guard playback.hasTrack else { return false }
            playback.previous()
        case .skipForward, .skipBack:
            guard playback.hasTrack else { return false }
            playback.seek(byUs: command == .skipForward ? 5_000_000 : -5_000_000)
        case .volumeUp, .volumeDown:
            guard playback.showsVolume else { return false }
            playback.nudgeVolume(by: command == .volumeUp ? 0.05 : -0.05)
        case .mute:
            guard playback.canMute else { return false }
            playback.toggleMute()
        case .shuffle:
            playback.toggleShuffle()
        case .repeat:
            playback.cycleRepeat()
        case .like:
            return likeSongPlaying()
        case .nowPlaying:
            guard playback.hasTrack || router.nowPlayingShown else { return false }
            showNowPlaying(!router.nowPlayingShown)
        case .lyrics, .queue:
            guard playback.hasTrack else { return false }
            showNowPlaying(true, panel: command == .lyrics ? .lyrics : .queue)
        case .translations:
            guard canTranslate else { return false }
            settings.setShowTranslation(!settings.current.showTranslation)
        case .desktopLyrics:
            guard startupError == nil else { return false }
            settings.setDesktopLyrics(!settings.current.desktopLyrics)
        case .miniPlayer:
            miniPlayer.toggle()
        case .refresh:
            guard canRefresh else { return false }
            refresh.refreshShownPage()
        case .search:
            showMainWindow()
            router.focusSearch()
        case .settings:
            showMainWindow()
            openSettings()
        case .home, .forYou, .albums, .artists, .songs, .playlists, .favourites, .downloads, .sources:
            guard let place = command.place else { return false }
            showMainWindow()
            router.showNowPlaying(false)
            router.select(place)
        case .back:
            return goBack(in: window)
        }
        return true
    }

    /// The menu key of a command's item, or none.
    func menuKey(_ command: KeyCommand) -> KeyboardShortcut? {
        look.state.shortcuts.first { $0.command == command }?.menuKey
    }

    /// Show Translations, as Now Playing's button (ADR-0038 §2): while the lyrics of the song playing have
    /// a translation.
    var canTranslate: Bool {
        !playback.isRemote && NowPlayingLinks.hasTranslation(lyrics.document(for: playback.nowPlaying?.uid))
    }

    /// A page that can refresh is shown, under no Now Playing, and its Refresh is not running.
    var canRefresh: Bool {
        guard let page = refresh.shownPage, !router.nowPlayingShown else { return false }
        return !refresh.isRefreshing(page.target)
    }

    private func showNowPlaying(_ shown: Bool, panel: NowPlayingPanel? = nil) {
        if shown { showMainWindow() }
        router.showNowPlaying(shown, panel: panel)
    }

    /// The heart of the song playing, once the core has said whether it is a favourite; a remote source's
    /// songs have none.
    private func likeSongPlaying() -> Bool {
        guard !playback.isRemote, let track = playback.nowPlaying?.track, !sources.isRemote(track) else { return false }
        Task { [client, library] in
            guard let favorite = try? await client.isFavorite(track) else { return }
            library.setFavorite(track, !favorite)
        }
        return true
    }

    /// Back in the main window: Now Playing closes, or the page before comes back. A popover over the window
    /// closes first, by its own Esc, and the lyrics' menu before Now Playing.
    private func goBack(in window: NSWindow?) -> Bool {
        if let window {
            guard window === system.mainWindow, window.childWindows?.contains(where: \.isVisible) != true else { return false }
        }
        if router.nowPlayingShown {
            if !router.leaveLyricsLook() { showNowPlaying(false) }
            return true
        }
        return router.back()
    }
}

extension KeyCommand {
    /// The place in the sidebar a command opens.
    var place: SidebarItem? {
        switch self {
        case .home: return .home
        case .forYou: return .forYou
        case .albums: return .albums
        case .artists: return .artists
        case .songs: return .songs
        case .playlists: return .playlists
        case .favourites: return .favorites
        case .downloads: return .downloads
        case .search: return .search
        case .sources: return .sources
        case .settings: return .settings
        default: return nil
        }
    }

    /// Its name, as in Customize's Shortcut Keys (plugins/customize/l10n).
    var title: String {
        switch self {
        case .playPause: return String(localized: "Play or Pause")
        case .stop: return String(localized: "Stop")
        case .next: return String(localized: "Next Song")
        case .previous: return String(localized: "Previous Song")
        case .skipForward: return String(localized: "Skip Forward 5 Seconds")
        case .skipBack: return String(localized: "Skip Back 5 Seconds")
        case .volumeUp: return String(localized: "Volume Up")
        case .volumeDown: return String(localized: "Volume Down")
        case .mute: return String(localized: "Mute")
        case .shuffle: return String(localized: "Shuffle")
        case .repeat: return String(localized: "Repeat")
        case .like:
            return String(localized: "Shortcut.Like", defaultValue: "Add to Favourites",
                          comment: "A shortcut key's command, in a list with the place Favourites: the heart of the song playing")
        case .nowPlaying: return String(localized: "Now Playing")
        case .lyrics: return String(localized: "Lyrics")
        case .queue: return String(localized: "Queue")
        case .translations: return String(localized: "Show Translations")
        case .desktopLyrics: return String(localized: "Desktop Lyrics")
        case .miniPlayer: return String(localized: "Open Mini Player")
        case .refresh: return String(localized: "Refresh")
        case .home: return String(localized: "Home")
        case .forYou: return String(localized: "For You")
        case .albums: return String(localized: "Albums")
        case .artists: return String(localized: "Artists")
        case .songs: return String(localized: "Songs")
        case .playlists: return String(localized: "Playlists")
        case .favourites: return String(localized: "Favourites")
        case .downloads: return String(localized: "Downloads")
        case .search: return String(localized: "Search")
        case .sources: return String(localized: "Sources")
        case .settings: return String(localized: "Settings")
        case .back: return String(localized: "Back")
        }
    }
}

extension CommandKeys {
    /// The key of the command's menu item: its first with ⌘.
    var menuKey: KeyboardShortcut? {
        guard let chord = chords.first(where: \.cmd), let key = chord.keyEquivalent else { return nil }
        var held: EventModifiers = .command
        if chord.ctrl { held.insert(.control) }
        if chord.alt { held.insert(.option) }
        if chord.shift { held.insert(.shift) }
        // `.custom`: the key is a character of the person's own layout already.
        return KeyboardShortcut(key, modifiers: held, localization: .custom)
    }
}

extension KeyChord {
    /// The key as a menu item has it. A letter is a small one: AppKit reads a capital as one with Shift.
    var keyEquivalent: KeyEquivalent? {
        switch key {
        case "Space": return .space
        case "Enter": return .return
        case "Tab": return .tab
        case "Esc": return .escape
        case "Backspace": return .delete
        case "Delete": return .deleteForward
        case "Left": return .leftArrow
        case "Right": return .rightArrow
        case "Up": return .upArrow
        case "Down": return .downArrow
        case "Home": return .home
        case "End": return .end
        case "PageUp": return .pageUp
        case "PageDown": return .pageDown
        case "Plus": return "+"
        default: break
        }
        if key.count > 1, key.hasPrefix("F"), let number = UInt32(key.dropFirst()), (1...35).contains(number),
           let scalar = UnicodeScalar(0xF703 + number) {
            return KeyEquivalent(Character(scalar))
        }
        let small = key.lowercased()
        guard small.count == 1, let character = small.first else { return nil }
        return KeyEquivalent(character)
    }

    /// The key in a sentence: `⇧⌘K`, with nothing between the caps.
    var sentence: String { caps.map(Self.word).joined() }

    /// What a key cap says: a symbol or a character, and one word.
    static func word(_ cap: String) -> String {
        cap == "Space" ? String(localized: "Space") : cap
    }
}
