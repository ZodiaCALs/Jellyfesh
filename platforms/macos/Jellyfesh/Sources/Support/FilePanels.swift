// Open and save panels for audio files, folders, playlists and plugin packages, usable from menus as
// well as views. The app is not sandboxed (ADR-0016), so the chosen paths go to the core as they are.

import AppKit
import UniformTypeIdentifiers

@MainActor
enum FilePanels {
    /// The `.jfpkg` plugin package type (Info.plist exports `org.jellyfesh.plugin`).
    static var pluginType: UTType {
        UTType("org.jellyfesh.plugin") ?? UTType(filenameExtension: "jfpkg") ?? .zip
    }

    static var playlistTypes: [UTType] {
        [UTType.m3uPlaylist, UTType(filenameExtension: "m3u8")].compactMap { $0 }
    }

    /// What Import Playlist… opens: M3U, M3U8 and CSV (docs/ui.md "CSV playlists").
    static var importablePlaylistTypes: [UTType] {
        playlistTypes + [.commaSeparatedText]
    }

    /// Audio files to play now (Open Files…): they play without joining the library.
    static func chooseAudioFiles(_ done: @escaping ([URL]) -> Void) {
        let panel = NSOpenPanel()
        panel.title = String(localized: "Open Files")
        panel.prompt = String(localized: "Play")
        panel.allowedContentTypes = [.audio]
        panel.canChooseDirectories = false
        panel.canChooseFiles = true
        panel.allowsMultipleSelection = true
        panel.begin { response in
            guard response == .OK else { return }
            done(panel.urls)
        }
    }

    /// Folders with music to add to the library.
    static func chooseMusicFolders(_ done: @escaping ([URL]) -> Void) {
        let panel = NSOpenPanel()
        panel.title = String(localized: "Add Music Folder")
        panel.prompt = String(localized: "Add")
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = true
        panel.begin { response in
            guard response == .OK else { return }
            done(panel.urls)
        }
    }

    /// The folder downloads go to (Settings › Downloads › Change…), opening at the current one.
    static func chooseDownloadFolder(from current: String?, _ done: @escaping (URL) -> Void) {
        let panel = NSOpenPanel()
        panel.title = String(localized: "Choose a Folder for Downloads")
        panel.prompt = String(localized: "Choose")
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        panel.allowsMultipleSelection = false
        if let current, !current.isEmpty {
            panel.directoryURL = URL(fileURLWithPath: current, isDirectory: true)
        }
        panel.begin { response in
            guard response == .OK, let url = panel.url else { return }
            done(url)
        }
    }

    /// An M3U, M3U8 or CSV playlist to import.
    static func choosePlaylist(_ done: @escaping (URL) -> Void) {
        let panel = NSOpenPanel()
        panel.title = String(localized: "Import Playlist")
        panel.prompt = String(localized: "Import")
        panel.allowedContentTypes = importablePlaylistTypes
        panel.allowsMultipleSelection = false
        panel.begin { response in
            guard response == .OK, let url = panel.url else { return }
            done(url)
        }
    }

    /// A plugin package to install.
    static func choosePlugin(_ done: @escaping (URL) -> Void) {
        let panel = NSOpenPanel()
        panel.title = String(localized: "Install from File")
        panel.prompt = String(localized: "Install")
        panel.allowedContentTypes = [pluginType]
        panel.allowsMultipleSelection = false
        panel.begin { response in
            guard response == .OK, let url = panel.url else { return }
            done(url)
        }
    }

    /// Where to export a playlist: M3U8 or CSV, as the panel's Format picks (the core writes CSV
    /// for a `.csv` path; docs/ui.md "CSV playlists").
    static func savePlaylist(named name: String, _ done: @escaping (URL) -> Void) {
        let panel = NSSavePanel()
        panel.title = String(localized: "Export Playlist")
        panel.nameFieldStringValue = name + ".m3u8"
        panel.allowedContentTypes = playlistTypes
        panel.canCreateDirectories = true
        let format = PlaylistFormatChooser(panel: panel)
        panel.accessoryView = format.view
        panel.begin { response in
            withExtendedLifetime(format) {}
            guard response == .OK, let url = panel.url else { return }
            done(url)
        }
    }
}

/// The export panel's Format: M3U8 or CSV, which sets the file type and the name's extension.
@MainActor
private final class PlaylistFormatChooser: NSObject {
    let view: NSView
    private weak var panel: NSSavePanel?

    init(panel: NSSavePanel) {
        self.panel = panel
        let popUp = NSPopUpButton(frame: .zero, pullsDown: false)
        popUp.addItems(withTitles: ["M3U8", "CSV"])
        let label = NSTextField(labelWithString: String(localized: "Format:"))
        let stack = NSStackView(views: [label, popUp])
        stack.orientation = .horizontal
        stack.spacing = 8
        stack.edgeInsets = NSEdgeInsets(top: 10, left: 16, bottom: 10, right: 16)
        view = stack
        super.init()
        popUp.target = self
        popUp.action = #selector(formatChanged(_:))
    }

    @objc private func formatChanged(_ sender: NSPopUpButton) {
        guard let panel else { return }
        let csv = sender.indexOfSelectedItem == 1
        panel.allowedContentTypes = csv ? [.commaSeparatedText] : FilePanels.playlistTypes
        let base = (panel.nameFieldStringValue as NSString).deletingPathExtension
        panel.nameFieldStringValue = base + (csv ? ".csv" : ".m3u8")
    }
}
