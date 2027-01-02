// AI Sorting (ADR-0030, docs/ui.md "AI Sorting"): the `AiSorting` slice and the person's choices.
// Sort… on a Jellyfesh or source playlist opens the "Sort “{name}”" sheet; it groups the playlist
// by language, singer, style or mood on this device (downloading the text model once where a facet
// needs it), then sorts the playlist by the groups or makes a playlist for each group. The core
// and the plugin do the work; this keeps what they report and words it (AiSortingText).

import Foundation
import Observation

/// The playlist the sort sheet is for.
struct SortRequest: Identifiable, Hashable {
    var collection: CollectionReference
    var name: String

    var id: CollectionReference { collection }
}

@MainActor
@Observable
final class AiSortingStore {
    let client: CoreClient
    private let tracker: CommandTracker
    private let toasts: ToastCenter

    private(set) var state: AiSortingState = .empty
    /// The playlist whose sort sheet is open.
    private(set) var request: SortRequest?

    init(client: CoreClient, tracker: CommandTracker, toasts: ToastCenter) {
        self.client = client
        self.tracker = tracker
        self.toasts = toasts
    }

    func apply(_ state: AiSortingState) {
        self.state = state
    }

    /// Sort… is offered for a Jellyfesh playlist and a source playlist while AI Sorting is on.
    func offers(_ collection: CollectionReference) -> Bool {
        guard state.available else { return false }
        switch collection {
        case .playlist: return true
        case .source(_, _, let kind): return kind == .playlist
        default: return false
        }
    }

    /// What grouping by `by` needs first.
    func need(_ by: SortingGroupBy) -> SortingNeed {
        state.needs[by] ?? .nothing
    }

    /// The grouping of the sheet's playlist, when the core has one for it.
    var grouping: SongGrouping? {
        guard let grouping = state.grouping, let request, grouping.collection == request.collection else { return nil }
        return grouping
    }

    // MARK: The person's choices

    func open(_ collection: CollectionReference, name: String) {
        request = SortRequest(collection: collection, name: name)
    }

    /// Done, or the sheet closed: a grouping still running stops.
    func close() {
        if case .running? = grouping?.phase {
            send(.cancelGrouping)
        }
        request = nil
    }

    /// Group By: groups the sheet's playlist.
    func group(by: SortingGroupBy) {
        guard let request else { return }
        send(.groupSongs(request.collection, by: by))
    }

    func cancelGrouping() {
        send(.cancelGrouping)
    }

    /// Sort Playlist: a Jellyfesh playlist's songs in group order.
    func sortPlaylist() {
        guard let grouping, grouping.canSortPlaylist, case .playlist(let id)? = grouping.collection else { return }
        send(.sortPlaylistByGroups(id: id))
    }

    /// Make a Playlist for Each Group: "{name} – {group}" each; the playlist stays as it was.
    func makePlaylists() {
        guard let grouping, grouping.canMakePlaylists, let request else { return }
        let names = grouping.groups.map { group in
            GroupPlaylistName(group: group.key,
                              name: AiSortingText.playlistName(request.name, group: AiSortingText.name(of: group, by: grouping.by)))
        }
        guard !names.isEmpty else { return }
        send(.makeGroupPlaylists(names))
    }

    /// The model that songs are sorted with: at once when it is here, else as soon as the core has downloaded it.
    func choose(model id: String) {
        send(.chooseTextModel(id: id))
    }

    func download(model id: String) {
        send(.downloadTextModel(id: id))
    }

    func cancelDownload(model id: String) {
        send(.cancelTextModelDownload(id: id))
    }

    func delete(model id: String) {
        send(.deleteTextModel(id: id))
    }

    /// Clear Sorting Results (Settings › Extensions › AI Sorting).
    func clearResults() {
        send(.clearSortingResults)
    }

    private func send(_ command: CoreCommand) {
        let id = client.send(command)
        tracker.watch(id) { [weak self] message in
            self?.toasts.show(message)
        }
    }
}

/// AI Sorting's words (pure, for tests).
enum AiSortingText {
    static func title(_ name: String) -> String {
        String(localized: "Sort “\(name)”")
    }

    static func facet(_ by: SortingGroupBy) -> String {
        switch by {
        case .language: return String(localized: "Language")
        case .singer: return String(localized: "Singer")
        case .style: return String(localized: "Style")
        case .mood: return String(localized: "Mood")
        }
    }

    /// "Download the {Model} text model ({size}) to sort on this device."
    static func downloadModel(name: String, bytes: UInt64) -> String {
        let size = ByteCountFormatter.string(fromByteCount: Int64(clamping: bytes), countStyle: .file)
        return String(localized: "Download the \(name) text model (\(size)) to sort on this device.")
    }

    /// "Sorting… 42%".
    static func sorting(_ progress: Float) -> String {
        String(localized: "Sorting… \(AiLyricsText.percent(progress))")
    }

    /// "Couldn't sort: {message}".
    static func failed(_ message: String) -> String {
        String(localized: "Couldn't sort: \(message)")
    }

    /// "{playlist} – {group}", a playlist made for one group.
    static func playlistName(_ playlist: String, group: String) -> String {
        "\(playlist) – \(group)"
    }

    /// A group's name: a language as the system names it (Cantonese apart from Mandarin), a
    /// singer as the plugin gives it, a style or a mood in the app's words; songs a grouping can't
    /// place get Unknown Language, Unknown Singer, Unknown Style, Unclear, No Lyrics or
    /// Instrumental.
    static func name(of group: SortedGroup, by: SortingGroupBy, locale: Locale = .current) -> String {
        let key = group.key
        // Songs whose source keeps them out of AI, for any grouping (ADR-0035).
        if key == notSorted { return String(localized: "Not Sorted") }
        switch by {
        case .language:
            if key == "zxx" { return String(localized: "Instrumental") }
            if key == "und" || key.isEmpty { return String(localized: "Unknown Language") }
            return locale.localizedString(forIdentifier: key) ?? group.name ?? key
        case .singer:
            if key.isEmpty { return String(localized: "Unknown Singer") }
            return group.name?.nilIfEmpty ?? key
        case .style:
            if key.hasPrefix("tag:") { return group.name?.nilIfEmpty ?? String(key.dropFirst(4)) }
            return style(key) ?? group.name?.nilIfEmpty ?? key
        case .mood:
            return mood(key) ?? group.name?.nilIfEmpty ?? key
        }
    }

    /// The group of songs whose source keeps them out of AI.
    static let notSorted = "not-sorted"

    /// Why a group's songs were not sorted ("{name} doesn't allow its songs to be used with AI.");
    /// nil for any other group.
    static func reason(of group: SortedGroup) -> String? {
        guard group.key == notSorted else { return nil }
        let sources = group.name ?? ""
        return String(localized: "\(sources) doesn't allow its songs to be used with AI.")
    }

    private static func style(_ key: String) -> String? {
        switch key {
        case "pop": return String(localized: "Pop")
        case "rock": return String(localized: "Rock")
        case "metal": return String(localized: "Metal")
        case "hip-hop": return String(localized: "Hip-Hop")
        case "rnb": return String(localized: "R&B & Soul")
        case "electronic": return String(localized: "Electronic")
        case "jazz": return String(localized: "Jazz")
        case "blues": return String(localized: "Blues")
        case "classical": return String(localized: "Classical")
        case "folk": return String(localized: "Folk")
        case "country": return String(localized: "Country")
        case "latin": return String(localized: "Latin")
        case "reggae": return String(localized: "Reggae")
        case "soundtrack": return String(localized: "Soundtrack")
        case "world": return String(localized: "World")
        case "easy-listening": return String(localized: "Easy Listening")
        case "und", "": return String(localized: "Unknown Style")
        default: return nil
        }
    }

    private static func mood(_ key: String) -> String? {
        switch key {
        case "calm": return String(localized: "Calm")
        case "upbeat": return String(localized: "Upbeat")
        case "sad": return String(localized: "Sad")
        case "romantic": return String(localized: "Romantic")
        case "unclear": return String(localized: "Unclear")
        case "zxx": return String(localized: "Instrumental")
        case "no-lyrics": return String(localized: "No Lyrics")
        default: return nil
        }
    }
}
