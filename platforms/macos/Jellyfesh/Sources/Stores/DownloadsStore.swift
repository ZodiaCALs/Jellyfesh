// Downloads (ADR-0025, docs/ui.md "Downloads"): the core's queue and the songs it has downloaded,
// for the Downloads page, Settings › Downloads and the Download menu items. The core downloads,
// resumes, retries with backoff, waits while offline and keeps the files; this keeps what it
// reports, words it, and sends the person's choices.

import Foundation
import Observation

/// Downloads waiting on their community plugin's one-time warning (ADR-0029 §3): "Download from
/// {Service}?"; Download accepts it and starts them, Cancel forgets them.
struct DownloadWarning: Identifiable, Equatable {
    var plugin: String
    var service: String
    var requests: [DownloadRequest]

    var id: String { plugin }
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
    /// Sandboxed builds' hold on the folder the person chose (FolderAccess, its downloads key).
    @ObservationIgnored var folderAccess: FolderAccess?
    /// The warning the window shows before a community plugin's first download.
    private(set) var pendingWarning: DownloadWarning?
    /// The service whose warning a plugin's downloads wait for, if any (the app asks Sources).
    @ObservationIgnored var warningService: (String) -> String? = { _ in nil }
    /// Plugins whose warning was accepted here, before the core's next snapshot says so.
    @ObservationIgnored private var acknowledged: Set<String> = []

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

    /// Download: a source's song, album or playlist. A community plugin's first download shows its
    /// one-time warning first (`pendingWarning`); downloads asked for meanwhile wait with it.
    func download(_ request: DownloadRequest) {
        let plugin = request.plugin
        if pendingWarning?.plugin == plugin {
            pendingWarning?.requests.append(request)
            return
        }
        if pendingWarning == nil, !acknowledged.contains(plugin), let service = warningService(plugin) {
            pendingWarning = DownloadWarning(plugin: plugin, service: service, requests: [request])
            return
        }
        watch(client.send(.download(request)))
    }

    /// Download, in the warning: the core notes the consent, then downloads.
    func acceptWarning() {
        guard let warning = pendingWarning else { return }
        pendingWarning = nil
        acknowledged.insert(warning.plugin)
        watch(client.send(.acknowledgeDownloads(plugin: warning.plugin)))
        for request in warning.requests {
            watch(client.send(.download(request)))
        }
    }

    /// Cancel, in the warning: nothing downloads.
    func dismissWarning() {
        pendingWarning = nil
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
