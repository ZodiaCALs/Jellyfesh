// The menu bar: the app menu's About Jellyfesh and Settings… (pages of the main window, ADR-0023),
// File (playlists, folders, plugins), View (sections, search, Now Playing, Desktop Lyrics) and
// Controls (transport, volume, shuffle and repeat). An item of a command has the first of its keys with ⌘,
// as the look lists them (ADR-0052): the Mac's own (⌘1 to ⌘8 for the places, ⌘F, ⌘R, ⌘L…) or the person's;
// Space, Shift with the arrows and Esc have none, and go through KeyMonitor, so text fields keep them. File's
// keys and ⌘J are the app's own and stay. Items that show a page open the main window first, as it may be
// closed while music plays.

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
    let model: AppModel

    var body: some View {
        Button(model.miniPlayer.shown ? LocalizedStringKey("Close Mini Player") : LocalizedStringKey("Open Mini Player")) {
            model.perform(.miniPlayer)
        }
        .keyboardShortcut(model.menuKey(.miniPlayer))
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
        .keyboardShortcut(model.menuKey(.settings))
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

    /// The places in the sidebar's order (Search has an item of its own).
    private let places: [KeyCommand] = [.home, .forYou, .albums, .artists, .songs, .playlists, .favourites,
                                        .downloads, .sources]

    var body: some View {
        ForEach(places, id: \.self) { command in
            Button(command.place?.title ?? "") {
                openWindow(id: JellyfeshApp.mainWindowID)
                model.perform(command)
            }
            .keyboardShortcut(model.menuKey(command))
        }

        Divider()

        Button("Search") {
            openWindow(id: JellyfeshApp.mainWindowID)
            model.perform(.search)
        }
        .keyboardShortcut(model.menuKey(.search))

        // The page shown loads again from the library and the sources (ADR-0044).
        Button("Refresh") {
            model.perform(.refresh)
        }
        .keyboardShortcut(model.menuKey(.refresh))
        .disabled(!model.canRefresh)

        Button(model.router.nowPlayingShown ? LocalizedStringKey("Hide Now Playing") : LocalizedStringKey("Show Now Playing")) {
            model.perform(.nowPlaying)
        }
        .keyboardShortcut(model.menuKey(.nowPlaying))
        .disabled(!model.playback.hasTrack && !model.router.nowPlayingShown)

        Button("Lyrics") {
            model.perform(.lyrics)
        }
        .keyboardShortcut(model.menuKey(.lyrics))
        .disabled(!model.playback.hasTrack)

        Button("Up Next") {
            model.perform(.queue)
        }
        .keyboardShortcut(model.menuKey(.queue))
        .disabled(!model.playback.hasTrack)

        Toggle("Show Translations", isOn: Binding(
            get: { model.settings.current.showTranslation },
            set: { model.settings.setShowTranslation($0) }
        ))
        .keyboardShortcut(model.menuKey(.translations))
        .disabled(!model.canTranslate)

        Divider()

        DesktopLyricsMenuItems(settings: model.settings, desktop: model.desktopLyrics,
                               key: model.menuKey(.desktopLyrics))
            .disabled(model.startupError != nil)

        MiniPlayerMenuItem(model: model)
    }
}

private struct ControlsMenuItems: View {
    let model: AppModel

    private var playback: PlaybackStore { model.playback }

    var body: some View {
        Button(playback.isPlaying ? LocalizedStringKey("Pause") : LocalizedStringKey("Play")) {
            model.perform(.playPause)
        }
        .keyboardShortcut(model.menuKey(.playPause))
        .disabled(!playback.hasTrack && playback.queue.length == 0)

        Button("Stop") {
            model.perform(.stop)
        }
        .keyboardShortcut(model.menuKey(.stop))
        .disabled(!playback.hasTrack)

        Divider()

        Button("Next") {
            model.perform(.next)
        }
        .keyboardShortcut(model.menuKey(.next))
        .disabled(!playback.hasTrack)

        Button("Previous") {
            model.perform(.previous)
        }
        .keyboardShortcut(model.menuKey(.previous))
        .disabled(!playback.hasTrack)

        Button("Skip Forward 5 Seconds") {
            model.perform(.skipForward)
        }
        .keyboardShortcut(model.menuKey(.skipForward))
        .disabled(!playback.hasTrack)

        Button("Skip Back 5 Seconds") {
            model.perform(.skipBack)
        }
        .keyboardShortcut(model.menuKey(.skipBack))
        .disabled(!playback.hasTrack)

        Divider()

        Button("Increase Volume") {
            model.perform(.volumeUp)
        }
        .keyboardShortcut(model.menuKey(.volumeUp))
        .disabled(!playback.showsVolume)

        Button("Decrease Volume") {
            model.perform(.volumeDown)
        }
        .keyboardShortcut(model.menuKey(.volumeDown))
        .disabled(!playback.showsVolume)

        Button(playback.muted ? LocalizedStringKey("Unmute") : LocalizedStringKey("Mute")) {
            model.perform(.mute)
        }
        .keyboardShortcut(model.menuKey(.mute))
        .disabled(!playback.canMute)

        Divider()

        // The remote session's shuffle and repeat while one runs (the core routes the commands).
        Toggle("Shuffle", isOn: Binding(
            get: { playback.shuffle },
            set: { playback.setShuffle($0) }
        ))
        .keyboardShortcut(model.menuKey(.shuffle))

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
    /// Its shortcut key, in the menu bar.
    var key: KeyboardShortcut? = nil

    var body: some View {
        Toggle("Desktop Lyrics", isOn: Binding(
            get: { settings.current.desktopLyrics },
            set: { settings.setDesktopLyrics($0) }
        ))
        .keyboardShortcut(key)
        if desktop.shown {
            Button(desktop.locked ? LocalizedStringKey("Unlock Desktop Lyrics") : LocalizedStringKey("Lock Desktop Lyrics")) {
                desktop.setLocked(!desktop.locked)
            }
        }
    }
}
