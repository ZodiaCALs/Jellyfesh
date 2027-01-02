// The only way the app reaches the core (ADR-0001): commands in, events and a snapshot out,
// library queries off the main thread. FFICoreClient is the real one; tests use a fake.

import Foundation

/// Why a query failed (`CoreFfiError`).
enum CoreClientError: Error, Equatable, LocalizedError {
    /// A library, session, audio or file error; the message says which.
    case core(String)
    /// Not in this build yet: parts of the core arrive during v0.0.3 (source commands).
    case notAvailable(String)
    /// The core was shut down.
    case shutDown
    /// An argument the core could not use.
    case invalidArgument(String)

    var errorDescription: String? {
        switch self {
        case .core(let message), .notAvailable(let message), .invalidArgument(let message):
            return message
        case .shutDown:
            return String(localized: "The player has stopped.")
        }
    }

    var isNotAvailable: Bool {
        if case .notAvailable = self { return true }
        return false
    }
}

/// The core says a feature arrives later in this release by ending its message with this text
/// (jf-ffi `error.rs`); command failures carry only the message.
let notAvailableSuffix = "not available in this build yet"

func isNotAvailableMessage(_ message: String) -> Bool {
    message.hasSuffix(notAvailableSuffix)
}

protocol CoreClient: AnyObject {
    /// Starts delivering events, in order and in batches, on the main thread, and returns the state
    /// so far. Call once.
    func start(onEvents: @escaping @MainActor ([CoreEvent]) -> Void) -> CoreState

    /// Queues a command; a failure comes back as `.commandFailed` with the returned id (0 when the
    /// core has shut down).
    @discardableResult
    func send(_ command: CoreCommand) -> CommandID

    /// The language the person reads (`en`, `zh-Hans`, `zh-Hant`, `ja`): what sources tell them comes in it
    /// (`set_language`, ADR-0055). At the start; choosing another starts the app again.
    func setLanguage(_ tag: String)

    /// Nanoseconds on the clock playback anchors are stamped with. Cheap: no core call.
    func monotonicNowNs() -> UInt64

    /// Whether the Proxy setting can use `address` (`proxy_address_ok`). Cheap: no query of the running core.
    func isProxyAddress(_ address: String) -> Bool

    /// The equalizer presets, in the order every app lists them (`eq_presets()`). Cheap: a fixed
    /// list from the core's library, not a query of the running core.
    func equalizerPresets() -> [EqualizerPreset]

    /// One song's path under the File Names template (`download_preview`), for Settings ›
    /// Downloads' live preview. Cheap: no query of the running core.
    func downloadPreview(template: String) -> String

    /// File Names as the name picker shows it (`download_template`, ADR-0034 §1): its parts, what
    /// is wrong with it, whether it can be saved, and the preview. Cheap: no query of the running
    /// core.
    func downloadTemplate(_ template: String) -> NameTemplate

    /// `template` with one part added at the end, removed or moved (`edit_download_template`).
    func editDownloadTemplate(_ template: String, edit: NameEdit) -> String

    /// The command a key press is for, or nil when it is for none (`shortcut_for`, ADR-0052). `typing`: a
    /// text field has the focus, where only the keys that work there too count. Cheap: asked for every
    /// press.
    func command(for press: ReportedKey, typing: Bool) -> KeyCommand?

    /// The shortcut settings of a plugin's form with its settings as they are in the form
    /// (`plugin_shortcuts`): a shortcut setting is shown only when it is here. Cheap.
    func keySettings(plugin: String, settingsJSON: String) -> [KeySetting]

    /// What comes of a key pressed in one of those rows, or of Use Default (`choose_shortcut`). Nothing is
    /// stored. Cheap.
    func chooseKey(plugin: String, settingsJSON: String, command: KeyCommand, choice: KeyChoice) -> KeyAnswer

    /// Saves the session and stops the core. Afterwards queries throw `.shutDown`.
    func shutdown()

    /// Registers a player the app provides under the source id `id` (no dots, such as
    /// `apple-music`), shown as `name` (ADR-0018 item 5). Playing tracks whose source is `id`
    /// then starts a remote session on it. Registering an id again replaces its player.
    func registerExternalPlayer(id: String, name: String, player: AppPlayer) throws

    /// Removes the player registered under `id`.
    func unregisterExternalPlayer(id: String)

    // Queries: synchronous in the core, run off the main thread here.
    func albums(order: AlbumOrder, descending: Bool, offset: Int, limit: Int) async throws -> [AlbumSummary]
    func artists(offset: Int, limit: Int) async throws -> [ArtistSummary]
    func songs(_ query: SongQuery) async throws -> [Song]
    func song(id: Int64) async throws -> Song?
    /// Several library tracks in one trip to the query thread (queue rows name only track ids);
    /// ids that are gone are left out.
    func songs(ids: [Int64]) async throws -> [Int64: Song]
    func albumSongs(albumID: Int64) async throws -> [Song]
    func artistAlbums(artistID: Int64) async throws -> [AlbumSummary]
    func searchLibrary(_ text: String, limit: Int) async throws -> LibrarySearch
    func recentlyAdded(limit: Int) async throws -> [Song]
    func recentlyPlayed(limit: Int) async throws -> [SongRow]
    func mostPlayed(limit: Int) async throws -> [SongRow]
    func playlists() async throws -> [PlaylistInfo]
    func playlist(id: Int64) async throws -> PlaylistInfo?
    func playlistEntries(id: Int64, offset: Int, limit: Int) async throws -> [PlaylistRow]
    func exportPlaylist(id: Int64, to path: String) async throws
    func favorites(offset: Int, limit: Int) async throws -> [SongRow]
    func isFavorite(_ track: TrackReference) async throws -> Bool
    /// Which of `tracks` are favourites, in one question for a whole page (library rows do not
    /// carry the flag; playlist and favourite rows do).
    func favoriteTracks(among tracks: [TrackReference]) async throws -> Set<TrackReference>
    /// When each part of the library changed last; answered at once. Nil where that is not known.
    func libraryRevisions() -> LibraryRevisions?
    /// A cached JPEG of the artwork with this content hash at about `sizePx` (64 to 1024).
    func artworkThumbnail(hash: String, sizePx: Int) async throws -> String?
    func queueWindow(offset: Int, limit: Int) async throws -> [QueueEntry]
    func roots() async throws -> [String]
    func stats() async throws -> LibraryStatistics
    func outputDevices() async throws -> [OutputDevice]
    /// Whether output is muted. The playback slice does not carry it: `SetMuted` republishes the
    /// slice, and the state is read from the snapshot then (as the Linux app does).
    func isMuted() async -> Bool

    /// A source picture (an `ArtworkRef::Url`) as a cached file fitted to about `sizePx`: its path
    /// when the core has it, else nil while the core fetches it through the plugin host, and an
    /// `.artwork` event follows (docs/core-api.md, "Covers").
    func sourceArtwork(url: String, sizePx: Int) async throws -> String?
    /// Takes that back while it waits its turn, for a picture nothing that shows waits for any more: no `.artwork` event
    /// comes for it then, and it has to be asked for again. One that is being fetched comes all the same.
    func forgetSourceArtwork(url: String, sizePx: Int) async
    /// A plugin's settings schema in a language (a BCP 47 tag), English where it has no word; nil
    /// when the plugin is not installed.
    func localizedSettingsSchema(plugin: String, language: String) async throws -> String?
    /// What the App Store says about Jellyfesh Pro, after the app verified it with StoreKit.
    func setStoreEntitlement(_ entitlement: ProEntitlement) async throws
}
