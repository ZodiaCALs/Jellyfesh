// The menu bar: the app menu's About Jellyfesh and Settings… (pages of the main window, ADR-0023),
// File (playlists, folders, plugins), View (sections, search, Now Playing, Desktop Lyrics) and
// Controls (transport, volume, shuffle and repeat), with the keys every Jellyfesh shares
// (docs/ui.md, "Keyboard"). Space (play and pause), Shift-Right and Shift-Left (skip 5 seconds)
// and Esc (back) go through SharedKeyMonitor instead of key equivalents, so text fields keep them;
// the skip items also answer Option-Command-arrows, as before. Items that show a page open the main
// window first, as it may be closed while music plays. View › Open Mini Player is ⌥⌘M; View › Show
// Translations is ⌥⌘T, beside Lyrics (⌥⌘L) and Up Next (⌥⌘U), while the song has a translation
// (ADR-0038); View › Refresh (⌘R) reloads the page shown (ADR-0044).

import SwiftUI

struct AppCommands: Commands {
    let model: AppModel

    var body: some Commands {
        CommandGroup(replacing: .appInfo) {
            AboutMenuItem(model: model)
        }

        CommandGroup(replacing: .appSettings) {
            SettingsMenuItem(model: model)
        }

        CommandGroup(replacing: .newItem) {
            FileMenuItems(model: model)
        }

        CommandGroup(after: .sidebar) {
            ViewMenuItems(model: model)
        }

        CommandMenu("Controls") {
            ControlsMenuItems(model: model)
        }
    }
}

/// View › Open Mini Player (⌥⌘M, as ⌘M minimises), or Close Mini Player while it is open. In the
/// View menu, before the Window menu's Minimize All (also ⌥⌘M while Option is held), so the
/// shortcut reaches it first.
private struct MiniPlayerMenuItem: View {
    let miniPlayer: MiniPlayerStore

    var body: some View {
        Button(miniPlayer.shown ? LocalizedStringKey("Close Mini Player") : LocalizedStringKey("Open Mini Player")) {
            miniPlayer.toggle()
        }
        .keyboardShortcut("m", modifiers: [.command, .option])
    }
}

/// About Jellyfesh: Settings › About, in the main window.
private struct AboutMenuItem: View {
    let model: AppModel
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Button("About Jellyfesh") {
            openWindow(id: JellyfeshApp.mainWindowID)
            model.openSettings(.about)
        }
    }
}

/// Settings… (⌘,): the Settings page, in the main window, at the section shown last.
private struct SettingsMenuItem: View {
    let model: AppModel
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Button("Settings…") {
            openWindow(id: JellyfeshApp.mainWindowID)
            model.openSettings()
        }
        .keyboardShortcut(",")
    }
}

private struct FileMenuItems: View {
    let model: AppModel

    var body: some View {
        Button("Open Files…") {
            // They play now, without joining the library.
            FilePanels.chooseAudioFiles { urls in model.open(urls) }
        }
        .keyboardShortcut("o")
        .disabled(model.startupError != nil)

        Divider()

        Button("New Playlist…") {
            // The window asks for the name, then opens the playlist the core makes.
            model.router.showNowPlaying(false, reduceMotion: true)
            model.library.askForNewPlaylist()
        }
        .keyboardShortcut("n")
        .disabled(model.startupError != nil)

        Divider()

        Button("Add Music Folder…") {
            FilePanels.chooseMusicFolders { urls in
                for url in urls { model.library.addFolder(url) }
            }
        }
        .keyboardShortcut("o", modifiers: [.command, .shift])
        .disabled(model.startupError != nil)

        Button("Import Playlist…") {
            FilePanels.choosePlaylist { url in
                model.library.importPlaylist(url.path)
            }
        }
        .disabled(model.startupError != nil)

        // Not in builds that may not install plugins (the App Store's).
        if model.sources.canInstallPlugins {
            Button("Install from File…") {
                FilePanels.choosePlugin { url in
                    model.sources.install(path: url.path)
                }
            }
            .disabled(model.startupError != nil)
        }
    }
}

private struct ViewMenuItems: View {
    let model: AppModel
    @Environment(\.openWindow) private var openWindow

    private struct Shortcut: Identifiable {
        var item: SidebarItem
        var key: KeyEquivalent?
        var id: SidebarItem { item }
    }

    /// The places in the sidebar's order (Search has ⌘F). For You (v0.0.10) keeps ⌘1–⌘8 as they
    /// were and has no key of its own.
    private let shortcuts: [Shortcut] = [
        Shortcut(item: .home, key: "1"), Shortcut(item: .forYou, key: nil),
        Shortcut(item: .albums, key: "2"), Shortcut(item: .artists, key: "3"),
        Shortcut(item: .songs, key: "4"), Shortcut(item: .playlists, key: "5"), Shortcut(item: .favorites, key: "6"),
        Shortcut(item: .downloads, key: "7"), Shortcut(item: .sources, key: "8"),
    ]

    /// A page that can refresh is shown, under no Now Playing, and its Refresh is not running.
    private var canRefresh: Bool {
        guard let page = model.refresh.shownPage, !model.router.nowPlayingShown else { return false }
        return !model.refresh.isRefreshing(page.target)
    }

    var body: some View {
        ForEach(shortcuts) { shortcut in
            Button(shortcut.item.title) {
                openWindow(id: JellyfeshApp.mainWindowID)
                model.router.showNowPlaying(false, reduceMotion: true)
                model.router.select(shortcut.item)
            }
            .keyboardShortcut(shortcut.key.map { KeyboardShortcut($0) })
        }

        Divider()

        Button("Search") {
            openWindow(id: JellyfeshApp.mainWindowID)
            model.router.focusSearch()
        }
        .keyboardShortcut("f")

        // The page shown loads again from the library and the sources (ADR-0044).
        Button("Refresh") {
            model.refresh.refreshShownPage()
        }
        .keyboardShortcut("r")
        .disabled(!canRefresh)

        Button(model.router.nowPlayingShown ? LocalizedStringKey("Hide Now Playing") : LocalizedStringKey("Show Now Playing")) {
            model.router.showNowPlaying(!model.router.nowPlayingShown, reduceMotion: false)
        }
        .keyboardShortcut("l")
        .disabled(!model.playback.hasTrack && !model.router.nowPlayingShown)

        Button("Lyrics") {
            model.router.showNowPlaying(true, panel: .lyrics, reduceMotion: false)
        }
        .keyboardShortcut("l", modifiers: [.command, .option])
        .disabled(!model.playback.hasTrack)

        Button("Up Next") {
            model.router.showNowPlaying(true, panel: .queue, reduceMotion: false)
        }
        .keyboardShortcut("u", modifiers: [.command, .option])
        .disabled(!model.playback.hasTrack)

        // Show Translations, as Now Playing's button (ADR-0038 §2): the setting, while the lyrics
        // of the song playing have a translation.
        Toggle("Show Translations", isOn: Binding(
            get: { model.settings.current.showTranslation },
            set: { model.settings.setShowTranslation($0) }
        ))
        .keyboardShortcut("t", modifiers: [.command, .option])
        .disabled(model.playback.isRemote
                  || !NowPlayingLinks.hasTranslation(model.lyrics.document(for: model.playback.nowPlaying?.uid)))

        Divider()

        DesktopLyricsMenuItems(settings: model.settings, desktop: model.desktopLyrics)
            .disabled(model.startupError != nil)

        MiniPlayerMenuItem(miniPlayer: model.miniPlayer)
    }
}

private struct ControlsMenuItems: View {
    let model: AppModel

    private var playback: PlaybackStore { model.playback }

    var body: some View {
        Button(playback.isPlaying ? LocalizedStringKey("Pause") : LocalizedStringKey("Play")) {
            playback.togglePlayPause()
        }
        .disabled(!playback.hasTrack && playback.queue.length == 0)

        Button("Stop") {
            playback.stop()
        }
        .keyboardShortcut(".")
        .disabled(!playback.hasTrack)

        Divider()

        Button("Next") {
            playback.next()
        }
        .keyboardShortcut(.rightArrow)
        .disabled(!playback.hasTrack)

        Button("Previous") {
            playback.previous()
        }
        .keyboardShortcut(.leftArrow)
        .disabled(!playback.hasTrack)

        Button("Skip Forward 5 Seconds") {
            playback.seek(byUs: 5_000_000)
        }
        .keyboardShortcut(.rightArrow, modifiers: [.command, .option])
        .disabled(!playback.hasTrack)

        Button("Skip Back 5 Seconds") {
            playback.seek(byUs: -5_000_000)
        }
        .keyboardShortcut(.leftArrow, modifiers: [.command, .option])
        .disabled(!playback.hasTrack)

        Divider()

        Button("Increase Volume") {
            playback.nudgeVolume(by: 0.05)
        }
        .keyboardShortcut(.upArrow)
        .disabled(!playback.showsVolume)

        Button("Decrease Volume") {
            playback.nudgeVolume(by: -0.05)
        }
        .keyboardShortcut(.downArrow)
        .disabled(!playback.showsVolume)

        Button(playback.muted ? LocalizedStringKey("Unmute") : LocalizedStringKey("Mute")) {
            playback.toggleMute()
        }
        .keyboardShortcut(.downArrow, modifiers: [.command, .option])
        .disabled(!playback.canMute)

        Divider()

        // The remote session's shuffle and repeat while one runs (the core routes the commands).
        Toggle("Shuffle", isOn: Binding(
            get: { playback.shuffle },
            set: { playback.setShuffle($0) }
        ))

        Picker("Repeat", selection: Binding(
            get: { playback.repeatMode },
            set: { playback.setRepeat($0) }
        )) {
            Text("Off").tag(RepeatOption.off)
            Text("All").tag(RepeatOption.all)
            Text("One").tag(RepeatOption.one)
        }

        Divider()

        Button("Go to Current Song") {
            model.router.showNowPlaying(true, reduceMotion: false)
        }
        .keyboardShortcut("j")
        .disabled(!playback.hasTrack)
    }
}

/// Desktop Lyrics on or off, and while it shows, its lock (a locked window lets clicks through,
/// so it is unlocked from here). In the View menu and Now Playing's More menu.
struct DesktopLyricsMenuItems: View {
    let settings: SettingsStore
    let desktop: DesktopLyricsStore

    var body: some View {
        Toggle("Desktop Lyrics", isOn: Binding(
            get: { settings.current.desktopLyrics },
            set: { settings.setDesktopLyrics($0) }
        ))
        if desktop.shown {
            Button(desktop.locked ? LocalizedStringKey("Unlock Desktop Lyrics") : LocalizedStringKey("Lock Desktop Lyrics")) {
                desktop.setLocked(!desktop.locked)
            }
        }
    }
}
