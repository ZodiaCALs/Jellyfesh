// Downloads (ADR-0025, docs/ui.md "Downloads"): the core's queue and the songs it has downloaded,
// for the Downloads page, Settings › Downloads and the Download menu items. The core downloads,
// resumes, retries with backoff, waits while offline and keeps the files; this keeps what it
// reports, words it, and sends the person's choices. Download opens the Download sheet first while
// Ask Each Time is on (ADR-0041): its choices go with that download only unless the person keeps
// them.

import Foundation
import Observation

/// The Download sheet's request (ADR-0041): what Download downloads, the name in its title ("Download
/// “{name}”"), and the sheet's first choices (Settings › Downloads).
struct DownloadSheetRequest: Identifiable, Hashable {
    let id = UUID()
    var requests: [DownloadRequest]
    var name: String
    var choices: DownloadChoiceSet
}

/// Finished downloads of one album, as the Downloads page lists them.
struct DownloadedAlbum: Identifiable, Hashable {
    var title: String?
    var artist: String?
    var entries: [DownloadEntry]

    var id: String { entries.first.map { String($0.id) } ?? "" }
}

@MainActor
@Observable
final class DownloadsStore {
    let client: CoreClient
    private let tracker: CommandTracker
    private let toasts: ToastCenter

    private(set) var state: DownloadsState = .empty
    /// The Download sheet while it is open (ADR-0041).
    var sheet: DownloadSheetRequest?
    /// Sandboxed builds' hold on the folder the person chose (FolderAccess, its downloads key).
    @ObservationIgnored var folderAccess: FolderAccess?
    /// Sandboxed builds' hold on the music folders (FolderAccess, its default key): a folder chosen in
    /// the Download sheet becomes one (the core makes it a library folder), so it is kept there.
    @ObservationIgnored var musicFolderAccess: FolderAccess?
    /// Settings › Downloads as they are now (SettingsStore's): whether Download asks first, and the
    /// sheet's first choices.
    @ObservationIgnored var currentOptions: @MainActor () -> DownloadOptions = { .defaults }

    init(client: CoreClient, tracker: CommandTracker, toasts: ToastCenter) {
        self.client = client
        self.tracker = tracker
        self.toasts = toasts
    }

    func apply(_ state: DownloadsState) {
        self.state = state
    }

    // MARK: What the pages show

    /// Downloads in progress (waiting, downloading or failed), in the queue's order.
    var inProgress: [DownloadEntry] {
        state.items.filter { $0.phase != .done }
    }

    /// The finished downloads by album, in the core's order.
    var albums: [DownloadedAlbum] {
        var albums: [DownloadedAlbum] = []
        for entry in state.items where entry.phase == .done {
            if let last = albums.indices.last, albums[last].title == entry.track.album {
                albums[last].entries.append(entry)
            } else {
                albums.append(DownloadedAlbum(title: entry.track.album, artist: entry.track.artist, entries: [entry]))
            }
        }
        return albums
    }

    /// "1.2 GB": the space the finished downloads take.
    var spaceUsed: String {
        ByteCountFormatter.string(fromByteCount: Int64(clamping: state.bytesUsed), countStyle: .file)
    }

    /// How far a download is, 0–1, when its size is known.
    nonisolated static func progress(_ entry: DownloadEntry) -> Double? {
        guard let total = entry.bytesTotal, total > 0 else { return nil }
        return min(max(Double(entry.bytesDone) / Double(total), 0), 1)
    }

    /// What a finished download plays: its library track once the library has it, else the
    /// source's song, which plays the file too (ADR-0025 §4).
    nonisolated static func track(_ entry: DownloadEntry) -> TrackReference {
        if let id = entry.libraryID { return .library(id: id) }
        return .source(entry.track)
    }

    /// Why a download failed, in the app's words.
    nonisolated static func problem(_ problem: DownloadProblem) -> String {
        switch problem {
        case .notAllowed(let service): return String(localized: "Your \(service) server doesn't allow downloads for this account.")
        case .notOffered(let service): return String(localized: "\(service) doesn't offer downloads.")
        case .preview(let service):
            return String(localized: "\(service) only lets your account play a preview of this song.")
        case .protected(let service):
            return String(localized: "\(service) sent a protected file, which Jellyfesh doesn't download.")
        case .network(let message), .storage(let message), .other(let message): return message
        }
    }

    /// A folder as the person knows it: "~/Music/Jellyfesh" under their home.
    nonisolated static func displayPath(_ path: String, home: String?) -> String {
        guard let home, !home.isEmpty, path == home || path.hasPrefix(home + "/") else { return path }
        return "~" + String(path.dropFirst(home.count))
    }

    /// The person's home folder: in the sandbox `NSHomeDirectory()` is the app's container.
    nonisolated static let realHome: String? = {
        guard let entry = getpwuid(getuid()), let dir = entry.pointee.pw_dir else { return nil }
        return String(cString: dir)
    }()

    /// File Names' live preview: one song's path under `template` (cheap, from the core's rules).
    func preview(_ template: String) -> String {
        client.downloadPreview(template: template)
    }

    /// File Names as the name picker shows it (ADR-0034 §1; cheap, from the core's rules).
    func template(_ template: String) -> NameTemplate {
        client.downloadTemplate(template)
    }

    /// `template` with one of the picker's edits.
    func edit(_ template: String, _ edit: NameEdit) -> String {
        client.editDownloadTemplate(template, edit: edit)
    }

    /// Why downloads wait.
    nonisolated static func paused(_ pause: DownloadsPause) -> String {
        switch pause {
        case .offline: return String(localized: "Downloads resume when you're back online.")
        case .metered: return String(localized: "Downloads resume when you're off a metered connection.")
        }
    }

    // MARK: The person's choices

    /// Download on a source's songs, album or playlist, named `name` in the sheet's title: the
    /// Download sheet while Ask Each Time is on, else at once with Settings › Downloads (ADR-0041).
    func start(_ requests: [DownloadRequest], name: String) {
        guard !requests.isEmpty else { return }
        let options = currentOptions()
        if options.askEachTime {
            sheet = DownloadSheetRequest(requests: requests, name: name, choices: DownloadChoiceSet(options))
        } else {
            requests.forEach(download)
        }
    }

    /// The sheet's Download: each request with the choices. A folder chosen in the sheet (`folder`)
    /// stays reachable in the sandboxed build: as the downloads folder when the choices are kept,
    /// else among the music folders it joins.
    func confirm(_ choices: DownloadChoiceSet, folder: URL?) {
        guard let request = sheet else { return }
        sheet = nil
        let sent = choices.sent
        if let folder {
            if sent.keepsForNextTime {
                keepAccess(to: folder)
            } else {
                musicFolderAccess?.remember(folder)
            }
        }
        for target in request.requests {
            watch(client.send(.download(target, choices: sent)))
        }
    }

    /// The sheet's Cancel, or closing it.
    func closeSheet() {
        sheet = nil
    }

    /// Download at once with Settings › Downloads: a source's song, album or playlist. A community
    /// plugin asks nothing first: Allow Unofficial Plugins' one warning covered its downloads
    /// (ADR-0033).
    func download(_ request: DownloadRequest) {
        watch(client.send(.download(request)))
    }

    /// Cancel: stops an unfinished download and forgets it.
    func cancel(_ id: UInt64) {
        watch(client.send(.cancelDownload(id: id)))
    }

    /// Try Again, for a failed download.
    func retry(_ id: UInt64) {
        watch(client.send(.retryDownload(id: id)))
    }

    /// Remove Download… (asked first): the files of a song, or of an album's songs, are deleted.
    func remove(_ ids: [UInt64]) {
        for id in ids {
            watch(client.send(.removeDownload(id: id)))
        }
    }

    /// Remove All Downloads… (asked first).
    func removeAll() {
        watch(client.send(.removeAllDownloads))
    }

    /// Change…: in sandboxed builds, keeps the chosen folder reachable on later launches and lets
    /// the one before it go. Called before the settings name the folder, so the core can write.
    func keepAccess(to url: URL) {
        guard let folderAccess else { return }
        for path in folderAccess.folders where path != url.path {
            folderAccess.forget(path)
        }
        folderAccess.remember(url)
    }

    private func watch(_ id: CommandID) {
        tracker.watch(id) { [weak self] message in
            self?.toasts.show(isNotAvailableMessage(message)
                ? String(localized: "Downloads aren't available in this build yet.") : message)
        }
    }
}

extension DownloadQualityOption {
    /// Its name in Settings › Downloads › Quality.
    var title: String {
        switch self {
        case .original: return String(localized: "Original")
        case .high: return String(localized: "High")
        case .normal: return String(localized: "Normal")
        case .low: return String(localized: "Low")
        }
    }
}
