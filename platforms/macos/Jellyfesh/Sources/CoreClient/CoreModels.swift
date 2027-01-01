// The app's own copies of the core's types (docs/core-api.md, core/jf-ffi/src/types.rs).
//
// Views and stores use only these; FFIConversions.swift maps the generated JellyfeshFFI types onto
// them, so a renamed generated type or field is fixed in this folder alone. They carry data, never
// behaviour: sorting, filtering, matching and persistence stay in the core (ADR-0001).

import Foundation

typealias CommandID = UInt64

// MARK: - References

/// What a queue entry plays (`TrackRef`).
enum TrackReference: Hashable, Sendable {
    case library(id: Int64)
    case file(path: String)
    case source(SourceSong)
}

/// A track from an online source, with the display data the source gave (`SourceTrack`).
struct SourceSong: Hashable, Sendable {
    var plugin: String
    var id: String
    var title: String
    var artist: String?
    var album: String?
    var durationMs: UInt64?
    var artworkURL: String?
    var isrc: String?
    /// The source's ids of its artist and album (Go to Artist, Go to Album), kept with it in the
    /// queue, history, favourites and playlists (ADR-0027 §2); nil when the source gave none, and in
    /// entries stored before.
    var artistID: String? = nil
    var albumID: String? = nil
}

/// A group of tracks that plays as a unit (`Collection`).
enum CollectionReference: Hashable, Sendable {
    case album(id: Int64)
    case artist(id: Int64)
    case playlist(id: Int64)
    case favorites
    /// Every song in the library, in the Songs page's order (`Collection::Songs`).
    case songs(sort: SongSort, descending: Bool)
    case tracks([TrackReference])
    /// A source's album, playlist or other container: its `SourceItem`'s source, id and kind.
    case source(plugin: String, id: String, kind: ResultKind)
    /// A source's liked songs, as Favourites lists them: every page (v0.1.1, ADR-0044).
    case likedSongs(plugin: String)
}

/// A song to make lyrics for (`SongRef`).
enum SongReference: Hashable, Sendable {
    /// The song playing now.
    case current
    case library(id: Int64)
}

/// An item to show details or comments for (`ItemRef`).
enum ItemReference: Hashable, Sendable {
    case track(id: Int64)
    case album(id: Int64)
    case artist(id: Int64)
    /// An audio file that is not in the library.
    case file(path: String)
    /// An item a source listed: its `SourceItem.source`, kind and id.
    case source(plugin: String, kind: ResultKind, id: String)
}

/// Artwork a view can load: a local file or a URL (`ArtworkRef`).
enum ArtworkLocation: Hashable, Sendable {
    case file(path: String)
    case url(String)
}

// MARK: - Library

/// One audio file in the library (`Track`).
struct Song: Identifiable, Hashable, Sendable {
    var id: Int64
    var path: String
    var title: String
    var artist: String?
    var album: String?
    var albumArtist: String?
    var albumID: Int64?
    var trackNumber: UInt32?
    var discNumber: UInt32?
    var year: Int32?
    var genre: String?
    var durationMs: UInt64?
    var sampleRate: UInt32?
    var channels: UInt8?
    var bitDepth: UInt8?
    var codec: String?
    var isrc: String?
    var artworkHash: String?

    var reference: TrackReference { .library(id: id) }
}

/// Tracks grouped by album title and album artist (`Album`).
struct AlbumSummary: Identifiable, Hashable, Sendable {
    var id: Int64
    var title: String
    var albumArtist: String?
    var year: Int32?
    var trackCount: UInt32
    var artworkHash: String?
}

/// One artist (`Artist`).
struct ArtistSummary: Identifiable, Hashable, Sendable {
    var id: Int64
    var name: String
    var trackCount: UInt32
}

/// A row of a track list: playlists, favourites, history (`TrackRow`).
struct SongRow: Hashable, Sendable {
    var track: TrackReference
    var title: String
    var artist: String?
    var album: String?
    var durationMs: UInt64?
    var artwork: ArtworkLocation?
    var artworkHash: String?
    var favorite: Bool
    var missing: Bool
    /// A source song with a finished download (it plays the file): the Downloaded mark.
    var downloaded = false
    /// A source song: the source's ids of its artist and album (Go to Artist, Go to Album) and the
    /// link that opens it in its service (Open in {Service}), wherever the row shows (ADR-0027 §2).
    var artistID: String? = nil
    var albumID: String? = nil
    var link: String? = nil
}

/// A playlist in the library (`PlaylistSummary`).
struct PlaylistInfo: Identifiable, Hashable, Sendable {
    var id: Int64
    var name: String
    var entryCount: UInt32
    var durationMs: UInt64
    var updatedAtMs: Int64
    var artworkHash: String?
}

/// When each part of the library changed last (`LibraryRevisions`), as the library's revision that the change made: a
/// list is read again when a part that it shows has moved, and not for a song that was played.
struct LibraryRevisions: Hashable, Sendable {
    /// The newest of them.
    var all: UInt64
    /// Songs, albums, artists, covers and the folders.
    var songs: UInt64
    var playlists: UInt64
    var favorites: UInt64
    /// Play and skip counts.
    var plays: UInt64

    init(all: UInt64, songs: UInt64, playlists: UInt64, favorites: UInt64, plays: UInt64) {
        self.all = all
        self.songs = songs
        self.playlists = playlists
        self.favorites = favorites
        self.plays = plays
    }

    /// Everything at once, where nobody says which part it was.
    init(all revision: UInt64) {
        self.init(all: revision, songs: revision, playlists: revision, favorites: revision, plays: revision)
    }
}

/// One entry of a playlist (`PlaylistEntry`).
struct PlaylistRow: Identifiable, Hashable, Sendable {
    var entryID: Int64
    var position: UInt32
    var row: SongRow

    var id: Int64 { entryID }
}

/// Order of `songs` (`TrackSort`).
enum SongSort: Hashable, Sendable, CaseIterable {
    case artist, title, album, year, duration, path, added
}

/// Order of `albums` (`AlbumSort`).
enum AlbumOrder: Hashable, Sendable, CaseIterable {
    case title, artist, year, added
}

/// A page of songs (`TrackQuery`).
struct SongQuery: Hashable, Sendable {
    var offset: Int = 0
    var limit: Int = 100
    var sort: SongSort = .artist
    var descending: Bool = false
    var albumID: Int64?
    var artistID: Int64?
}

/// Library search results, best first (`SearchResults`).
struct LibrarySearch: Hashable, Sendable {
    var songs: [Song]
    var albums: [AlbumSummary]
    var artists: [ArtistSummary]

    static let empty = LibrarySearch(songs: [], albums: [], artists: [])
    var isEmpty: Bool { songs.isEmpty && albums.isEmpty && artists.isEmpty }
}

/// Counts for a status line (`LibraryStats`).
struct LibraryStatistics: Hashable, Sendable {
    var roots: UInt64
    var tracks: UInt64
    var albums: UInt64
    var artists: UInt64
    var artwork: UInt64
    var totalDurationMs: UInt64
    var totalBytes: UInt64
}

/// A library scan (`ScanStatus`).
enum ScanState: Hashable, Sendable {
    case progress(filesSeen: UInt64, filesChanged: UInt64, current: String)
    case finished(ScanSummary)
    case failed(String)
}

/// What a scan did (`ScanReport`).
struct ScanSummary: Hashable, Sendable {
    var added: UInt64
    var updated: UInt64
    var removed: UInt64
    var unchanged: UInt64
    var errors: [ScanIssue]
}

/// A file a scan could not read (`ScanError`).
struct ScanIssue: Hashable, Sendable {
    var path: String
    var message: String
}

// MARK: - Playback

/// Transport state (`Status`).
enum PlaybackStatus: Hashable, Sendable {
    case stopped, playing, paused, ended
}

/// The point on the timeline views extrapolate from (`PlaybackAnchor`). Feed it to a
/// `PlaybackClock`; never compute positions from it by hand.
struct Anchor: Hashable, Sendable {
    var trackGeneration: UInt64
    var positionUs: Int64
    var anchorMonoNs: UInt64
    var rate: Float
    var durationUs: Int64?

    static let zero = Anchor(trackGeneration: 0, positionUs: 0, anchorMonoNs: 0, rate: 0, durationUs: nil)
}

/// Equalizer: a preamp and up to ten bands (`EqSettings`).
struct EqualizerConfig: Hashable, Sendable {
    var enabled: Bool
    var preampDb: Float
    var bands: [EqualizerBand]
}

/// One EQ band (`EqBand`).
struct EqualizerBand: Hashable, Sendable {
    var kind: EqualizerBandKind
    var freqHz: Float
    var gainDb: Float
    var q: Float
    var enabled: Bool
}

enum EqualizerBandKind: Hashable, Sendable {
    case peaking, lowShelf, highShelf
}

/// An equalizer preset (`EqPreset`): every app offers the same ones, in the core's order.
/// Applying one sets `AppSettings.eq` to its settings.
struct EqualizerPreset: Identifiable, Hashable, Sendable {
    /// Stable name: `flat`, `bass_boost`, `vocal`, `treble`.
    var id: String
    /// Its bands, switched on, with a 0 dB preamp.
    var settings: EqualizerConfig
}

enum ReplayGainOption: Hashable, Sendable, CaseIterable {
    case off, track, album
}

/// The `Playback` slice.
struct PlaybackState: Hashable, Sendable {
    var version: UInt64
    var status: PlaybackStatus
    var anchor: Anchor
    var volume: Float
    var eq: EqualizerConfig
    var replayGain: ReplayGainOption
    var preampDb: Float
}

enum RepeatOption: Hashable, Sendable, CaseIterable {
    case off, all, one

    /// The next mode when the repeat button is pressed: off, all, one, off.
    var next: RepeatOption {
        switch self {
        case .off: return .all
        case .all: return .one
        case .one: return .off
        }
    }
}

/// One queue entry; `uid` is unique for the queue's life (`QueueItem`).
struct QueueEntry: Identifiable, Hashable, Sendable {
    var uid: UInt64
    var track: TrackReference
    /// Open in {Service}: a source song's page, from its plugin's link templates; nil for library
    /// songs and files, and when the plugin has no template.
    var link: String? = nil

    var id: UInt64 { uid }
}

/// The `Queue` slice.
struct QueueState: Hashable, Sendable {
    var version: UInt64
    var length: UInt32
    var position: UInt32?
    var current: QueueEntry?
    var shuffle: Bool
    var repeatMode: RepeatOption
    /// The next entries in playback order, at most 50; `queueWindow` pages the rest.
    var upNext: [QueueEntry]

    static let empty = QueueState(version: 0, length: 0, position: nil, current: nil, shuffle: false,
                                  repeatMode: .off, upNext: [])
}

/// Facts about the opened stream (`TrackInfo`).
struct StreamFormat: Hashable, Sendable {
    var codec: String
    var sampleRate: UInt32
    var channels: UInt16
    var durationUs: Int64?
    var gapless: Bool
    var bitrate: UInt32?
    /// Bits per sample of the source (PCM, FLAC, ALAC); none for lossy codecs.
    var bitsPerSample: UInt32? = nil
}

/// How good what plays is, as the core judges it (`QualityLabel`): the apps word it, never
/// compute it.
enum AudioQualityLabel: Hashable, Sendable {
    /// Lossless above 16-bit or above 48 kHz.
    case hiResLossless
    case lossless
    /// Lossy at 256 kbit/s or more.
    case high
    case standard
}

/// The format of what plays or of a file (`AudioFormat`).
struct AudioQuality: Hashable, Sendable {
    var codec: String?
    var sampleRateHz: UInt32?
    var bitDepth: UInt32?
    var channels: UInt32?
    var bitrateKbps: UInt32?
    var lossless: Bool?
    var label: AudioQualityLabel?
}

/// What is playing (`NowPlaying`).
struct NowPlayingInfo: Hashable, Sendable {
    var uid: UInt64
    var track: TrackReference
    var path: String?
    var title: String
    var artist: String?
    var album: String?
    var durationMs: UInt64?
    var artwork: ArtworkLocation?
    var format: StreamFormat?
    /// Opens a source track in its service (Open in {Service}).
    var link: String? = nil
    /// What plays as decoded, with the core's quality label, once the engine has opened it.
    var quality: AudioQuality? = nil
    /// The levels the quality menu offers, Auto first (ADR-0026 §2); empty when there is no
    /// choice, and `qualityNote` says why.
    var qualities: [StreamingQualityOption] = []
    var qualityNote: QualityNoteOption? = nil
    /// `artist` in pieces, each artist's name with the page it opens (ADR-0038 §3).
    var artists: [ArtistLink] = []
    /// The page `album` opens: `.album(id:)` (the library's) or `.source(…, kind: .album, …)`.
    var albumPage: ItemReference? = nil
}

/// A piece of Now Playing's artist line (`ArtistLink`, ADR-0038 §3): an artist's name and the page
/// it opens (`.artist(id:)`, or `.source(…, kind: .artist, …)`), or plain text (`page` nil). The
/// pieces' texts, joined, are the artist line.
struct ArtistLink: Hashable, Sendable {
    var text: String
    var page: ItemReference?
}

/// Why the quality menu offers no levels (`QualityNote`); the app words it.
enum QualityNoteOption: Hashable, Sendable {
    /// "Files play as they are." (library songs, files, downloads)
    case filesPlayAsTheyAre
    /// "Quality is set in {service}." (remote playback, sources that offer no levels)
    case setInService(String)
}

/// A sound output (`DeviceInfo`).
struct OutputDevice: Identifiable, Hashable, Sendable {
    var id: String
    var name: String
    var isDefault: Bool
    var sampleRates: [UInt32]
}

/// The `Devices` slice.
struct DevicesState: Hashable, Sendable {
    var version: UInt64
    var devices: [OutputDevice]
    /// `nil` follows the system default.
    var selected: String?

    static let empty = DevicesState(version: 0, devices: [], selected: nil)
}

// MARK: - Lyrics

enum LyricsTiming: Hashable, Sendable {
    case unsynced, line, word
}

enum TextDirection: Hashable, Sendable {
    case leftToRight, rightToLeft, automatic
}

/// A timed word or syllable (`Word`).
struct LyricsWord: Hashable, Sendable {
    var startMs: UInt32
    var endMs: UInt32
    var text: String
    /// No space between this word and the next (CJK, syllables).
    var joinsNext: Bool
}

/// One lyric line (`Line`).
struct LyricsLine: Hashable, Sendable {
    var id: UInt32
    var startMs: UInt32?
    var endMs: UInt32?
    var agent: String?
    var text: String
    var words: [LyricsWord]
    var background: [LyricsWord]
    var direction: TextDirection
}

enum LyricsAuxKind: Hashable, Sendable {
    case translation, romanization
}

/// A translation or romanization track keyed by `LyricsLine.id` (`AuxTrack`).
struct LyricsAuxTrack: Hashable, Sendable {
    var kind: LyricsAuxKind
    var language: String?
    var lines: [UInt32: String]
}

/// One lyric document (`LyricDoc`).
struct LyricsDocument: Hashable, Sendable {
    var language: String?
    var timing: LyricsTiming
    var lines: [LyricsLine]
    var tracks: [LyricsAuxTrack]
    var format: String
    var origin: String?
}

/// Where lyrics came from (`LyricsSource`).
enum LyricsOrigin: Hashable, Sendable {
    case sidecar(path: String)
    case embedded
    /// Made by AI Lyrics: "Made by AI Lyrics · {engine}".
    case made(plugin: String, engine: String)
}

/// The `Lyrics` slice for the current track.
struct LyricsState: Equatable, Sendable {
    var uid: UInt64
    var document: LyricsDocument?
    var timeline: LyricsTimeline?
    var origin: LyricsOrigin?
    /// The words' times are a guess (Estimate the Words, ADR-0059): the lyrics have times for lines only.
    var estimated = false

    /// How the lyrics are timed as they were found.
    var timing: LyricsTiming? { estimated ? .line : document?.timing }
}

// MARK: - Theme

enum AppearanceOption: Hashable, Sendable, CaseIterable {
    case system, light, dark
}

/// Every theme colour for one appearance, as 0xRRGGBBAA by token name (`Theme`).
struct ThemePalette: Hashable, Sendable {
    var hue: Float
    var colors: [String: UInt32]
}

/// The `Theme` slice: Misty colours from the artwork hue and the baked backdrops.
struct ThemeState: Hashable, Sendable {
    var uid: UInt64?
    var hue: Float
    var fromArtwork: Bool
    var light: ThemePalette
    var dark: ThemePalette
    var backdropLight: String?
    var backdropDark: String?
    /// The Blurred Cover, baked for every cover (ADR-0029): drawn scaled up smoothly when the
    /// Now Playing Background is Blurred Cover.
    var blurredCoverLight: String? = nil
    var blurredCoverDark: String? = nil
    /// The Fluid backdrop's four colours (ADR-0039), 0xRRGGBBAA, the base first: from the
    /// artwork, or the field's colours at the hue. Empty from a core before v0.1.1.
    var fluidLight: [UInt32] = []
    var fluidDark: [UInt32] = []
}

// MARK: - Settings

/// Now Playing Background (`NowPlayingBackground`, ADR-0029): the baked artwork backdrop, the
/// Blurred Cover, the Misty field, or Fluid (ADR-0039, Jellyfesh Pro): the cover's colours in
/// soft glows that move slowly.
enum BackdropOption: Hashable, Sendable, CaseIterable {
    case artwork, blurredCover, misty, fluid
}

/// A glass style (`GlassStyle`, ADR-0039, Jellyfesh Pro): a recipe over Misty's grades, chosen in
/// Settings › Appearance › Transparency.
enum GlassStyleOption: Hashable, Sendable, CaseIterable {
    case standard, clear, frosted, smoked, milky, deep
}

/// How the Fluid backdrop moves (`FluidMotion`, ADR-0039): slow and close, the default, or quicker
/// and wider.
enum FluidMotionOption: Hashable, Sendable, CaseIterable {
    case calm, flowing, lively
}

/// How a glass style draws Misty's grades (`GlassRecipe`, ADR-0039).
struct GlassStyleRecipe: Hashable, Sendable {
    /// Each grade's tint alpha × this, at most opaque, before the Transparency setting.
    var alpha: Double
    /// Each grade's blur ×. System materials have their own blur: `thickness` stands for it here.
    var blur: Double
    /// The saturation behind the glass (system materials keep their own).
    var saturation: Double
    /// The theme colour (`glass-styles.smoke`, `.milk`, `.deep`) whose colour tints every grade, or
    /// nil for each grade's own tint.
    var tint: String?
    /// Steps thicker (+) or thinner (−) than each grade's material.
    var thickness: Int

    /// Misty's grades as they are.
    static let standard = GlassStyleRecipe(alpha: 1, blur: 1, saturation: 1.75, tint: nil, thickness: 0)
}

/// One glow of the Fluid backdrop (`FluidGlow`): a radial gradient of colour `color` (0 is the
/// base) resting at `x`, `y` (shares of the width and height) with `radius` (a share of the longer
/// side). At `t` ms its centre moves by `travelX · cos(2π·t/periodMs + phaseX)` across and
/// `travelY · sin(4π·t/periodMs + phaseY)` down (shares of the longer side), and it scales by
/// `1 + pulse · sin(2π·t/periodMs + phaseY)`.
struct FluidGlowSpec: Hashable, Sendable {
    var color: Int
    var x: Double
    var y: Double
    var radius: Double
    var periodMs: Int
    var travelX: Double
    var travelY: Double
    var pulse: Double
    var phaseX: Double
    var phaseY: Double
}

/// How the Fluid backdrop moves (`FluidSpec`): fill with colour 0, then draw each glow in order.
struct FluidBackdropSpec: Hashable, Sendable {
    var motion: FluidMotionOption
    var glows: [FluidGlowSpec]
}

enum HueSourceOption: Hashable, Sendable {
    case artwork
    case fixed(hue: Float)
}

/// How much the app moves (`Animations`, ADR-0056): Settings › Appearance › Animations. What a level comes
/// to, with what the system and Reduce Motion and Transparency ask for, is `Movement` (Design/Movement.swift).
enum AnimationsOption: String, Hashable, Sendable, CaseIterable {
    case lively, calm, off
}

/// Where the proxy comes from (`ProxyMode`): the system, address by address; none at all; or the address
/// the person gave.
enum ProxyModeOption: Hashable, Sendable, CaseIterable {
    case system, none, custom
}

/// Settings › Sources › Proxy (`ProxySettings`; docs/proxy.md).
struct ProxyOptions: Hashable, Sendable {
    var mode: ProxyModeOption = .system
    /// With `custom`: `http://…`, `https://…` or `socks5://…`. While it is blank the system's proxies count.
    var address = ""
    /// The name the proxy wants; blank when it wants none.
    var name = ""
    /// The keychain has a password for this address and name: the core's to say.
    var hasPassword = false
}

/// How lyrics lines line up on Now Playing (`LyricsAlign`).
enum LyricsAlignOption: Hashable, Sendable, CaseIterable {
    /// The start edge (left in left-to-right text).
    case start
    case center
}

/// Crossfade between tracks (`CrossfadeSettings`).
struct CrossfadeConfig: Hashable, Sendable {
    var enabled: Bool
    /// 1 000 to 12 000 ms.
    var durationMs: UInt32
    var albumContinuity: Bool
}

/// Everything the person sets (`Settings`). Send a modified copy back with `.setSettings`.
struct AppSettings: Hashable, Sendable {
    var appearance: AppearanceOption
    /// Now Playing Background (the core keeps its older `style` in step).
    var nowPlayingBackground: BackdropOption
    /// `automatic` or one of the ten icon ids (ADR-0017).
    var appIcon: String
    var hueSource: HueSourceOption
    var reduceEffects: Bool
    /// How see-through glass is, 0 (solid) to 1 (clearest); 0.5 keeps the tokens' alphas.
    /// The core keeps it within 0...1.
    var transparency: Float
    /// Lyrics Size (ADR-0059): Now Playing's line, translation and romanization sizes ×, 0.6 to 2.
    var lyricsScale: Float = 1
    var lyricsAlign: LyricsAlignOption
    var showTranslation: Bool
    var showRomanization: Bool
    var crossfade: CrossfadeConfig
    var replayGain: ReplayGainOption
    var preampDb: Float
    var eq: EqualizerConfig
    var outputDevice: String?
    var resumeOnLaunch: Bool
    var watchFolders: Bool
    var allowCommunityPlugins: Bool
    /// Check for Updates Automatically (direct downloads only): at most once a day.
    var checkForUpdates: Bool = true
    /// Show Lyrics Bar: the current line under the player bar's title.
    var showLyricsBar: Bool = true
    /// Desktop Lyrics: the current and next line in a floating panel above other apps.
    var desktopLyrics: Bool = false
    /// Streaming Quality (ADR-0026 §1), the same setting as the bar's quality menu.
    var streamingQuality: StreamingQualityOption = .auto
    /// Settings › Downloads (ADR-0025 §2).
    var downloads: DownloadOptions = .defaults
    /// Settings › Appearance › Mini Player (ADR-0026 §4).
    var miniPlayer: MiniPlayerOptions = .defaults
    /// Settings › Appearance › Panel Material (Misty 1.2 MAT-05).
    var panelMaterial: PanelMaterial = .solid
    /// Settings › Playback › Radio › Explore (ADR-0040): how far Radio reaches.
    var radioExplore: RadioExploreOption = .balanced
    /// Settings › Appearance › Transparency › Glass Style (ADR-0039, Jellyfesh Pro): the look says
    /// which recipe to draw (Standard while Pro is off).
    var glassStyle: GlassStyleOption = .standard
    /// Settings › Appearance › Fluid Motion, with the Fluid backdrop (ADR-0039).
    var fluidMotion: FluidMotionOption = .flowing
    /// Vinyl (Now Playing's vinyl button, ADR-0038 §4): shown only while `LookState.vinyl` says so
    /// (Pro active).
    var vinyl: Bool = false
    /// The welcome guide has been seen (ADR-0042); the core keeps it on once it is.
    var welcomeSeen: Bool = false
    /// The plugin guide has been seen (ADR-0048); the core keeps it on once it is.
    var pluginGuideSeen: Bool = false
    /// Settings › Appearance › Opening Animation (ADR-0047). The window is up before the core, so
    /// the next start reads a copy (Platform/OpeningCopy.swift).
    var openingAnimation: Bool = true
    /// Settings › Appearance › Layout › Navigation (ADR-0050).
    var navigation: NavigationOption = .sidebar
    /// Settings › Appearance › Layout › Home (ADR-0050).
    var homeLayout: HomeLayoutOption = .shelves
    /// Settings › Appearance › Lyrics › Gradual Change (ADR-0051).
    var lyricsGradual: Bool = true
    /// The lyrics' font (ADR-0059): `system`, `rounded`, `serif`, `mono` or a family on this Mac; nil is the
    /// app's own. The look says what to draw with (`LookState.lyricsTypeface`, `lyricsFontFamily`).
    var lyricsFont: String? = nil
    /// How heavy the lyrics are and the colour of the words already sung (Jellyfesh Pro); nil leaves it to
    /// the look, which says what to draw.
    var lyricsWeight: LookLyricsWeight? = nil
    var lyricsColour: LookHighlight? = nil
    /// Word by Word, with Words Rise and Long Notes Grow: how a line is drawn while its words are sung.
    var wordByWord: Bool = true
    var wordRise: Bool = true
    var wordGrow: Bool = true
    /// Estimate the Words: the core gives words to lyrics that have times for lines only.
    var wordEstimate: Bool = false
    /// Settings › Appearance › Animations (ADR-0056).
    var animations: AnimationsOption = .lively
    /// Settings › Sources › Proxy.
    var proxy = ProxyOptions()
}

/// Where the places are in a wide window (`Navigation`, ADR-0050): the panel at its side, the bar at
/// its top or the narrow rail at its side. A narrow window has its tab bar in each.
enum NavigationOption: Hashable, Sendable, CaseIterable {
    case sidebar, topBar, rail
}

/// How Home shows its rows of music (`HomeLayout`, ADR-0050): shelves of covers, or columns of small
/// rows.
enum HomeLayoutOption: Hashable, Sendable, CaseIterable {
    case shelves, compact
}

/// How far Radio reaches from the liked songs (`RadioExplore`, ADR-0040), from Familiar to
/// Adventurous. The core picks the songs; a change applies from Radio's next refill.
enum RadioExploreOption: Hashable, Sendable, CaseIterable {
    case familiar, balanced, adventurous
}

/// The quality downloads are asked for (`DownloadQuality`): the server's original file, or its
/// conversion.
enum DownloadQualityOption: Hashable, Sendable, CaseIterable {
    case original, high, normal, low
}

/// The tags Jellyfesh writes into downloads (`DownloadTags`, ADR-0034 §3): converted files get the
/// checked ones, originals with Add Missing Tags the checked ones they lack. All on by default.
struct DownloadTagOptions: Hashable, Sendable {
    var title = true
    var artist = true
    var album = true
    var albumArtist = true
    var track = true
    var disc = true
    var year = true
    var genre = true
    var cover = true
    var lyrics = true
}

/// Settings › Downloads (`DownloadSettings`).
struct DownloadOptions: Hashable, Sendable {
    /// The folder the person chose; nil keeps the default (`~/Music/Jellyfesh`).
    var folder: String?
    var quality: DownloadQualityOption
    /// File Names: `{artist}`, `{album_artist}`, `{album}`, `{title}`, `{track}`, `{disc}`,
    /// `{year}`, `{source}`, with `/` between folders.
    var nameTemplate: String
    /// Add Missing Tags (off: original files stay byte for byte; on: they gain the checked tags
    /// they lack).
    var addMissingTags: Bool
    /// The tags written: converted files always, originals with Add Missing Tags.
    var tags: DownloadTagOptions
    /// Save .lrc Files beside the songs.
    var saveLrcFiles: Bool
    /// Save Cover Image: `cover.jpg` in each album's folder, or an image named after the song.
    var saveCoverImage: Bool
    /// Pause on Metered Connections (`wifi_only`): downloads wait while the connection is metered.
    var wifiOnly: Bool
    /// Downloads at Once, 1–4.
    var atOnce: UInt32
    /// Ask Each Time (ADR-0041): Download opens the Download sheet first. On by default.
    var askEachTime: Bool = true

    /// Whether the tags' checkboxes change anything (ADR-0034 §3): converted files always take the
    /// checked tags, originals only with Add Missing Tags on. At Original quality with it off no file
    /// gets a tag, so Settings greys the checkboxes, as Jellyfesh Web does.
    var tagsApply: Bool { quality != .original || addMissingTags }

    /// The core's defaults (ADR-0025 §2, ADR-0034, ADR-0041).
    static let defaults = DownloadOptions(folder: nil, quality: .original,
                                          nameTemplate: "{album_artist}/{album}/{track} {title}",
                                          addMissingTags: false, tags: DownloadTagOptions(), saveLrcFiles: false,
                                          saveCoverImage: false, wifiOnly: true, atOnce: 2, askEachTime: true)
}

/// What the Download sheet chose for one download (`DownloadChoices`, ADR-0041): the folder (nil keeps
/// the settings'), the quality and what to include. They apply to that download only, unless Use These
/// Settings Next Time or Don't Ask Again (which also turns Ask Each Time off) keeps them as Settings ›
/// Downloads. Don't Ask Again ticks and holds Use These Settings Next Time: without the sheet, later
/// downloads use the settings, so they must be these.
struct DownloadChoiceSet: Hashable, Sendable {
    var folder: String?
    var quality: DownloadQualityOption
    var addMissingTags: Bool
    var tags: DownloadTagOptions
    var saveLrcFiles: Bool
    var saveCoverImage: Bool
    /// Use These Settings Next Time, as the person ticked it.
    var useNextTime = false
    /// Don't Ask Again.
    var dontAskAgain = false

    /// The sheet's first choices: Settings › Downloads as they are, the folder left to them.
    init(_ options: DownloadOptions) {
        folder = nil
        quality = options.quality
        addMissingTags = options.addMissingTags
        tags = options.tags
        saveLrcFiles = options.saveLrcFiles
        saveCoverImage = options.saveCoverImage
    }

    /// Whether the tags' checkboxes change anything, by Settings' rule (ADR-0034 §3).
    var tagsApply: Bool { quality != .original || addMissingTags }

    /// Use These Settings Next Time as shown: ticked while the person ticked it or Don't Ask Again holds it.
    var keepsForNextTime: Bool { useNextTime || dontAskAgain }

    /// Whether the person can change Use These Settings Next Time.
    var nextTimeIsFree: Bool { !dontAskAgain }

    /// What Download sends: these choices, with Use These Settings Next Time as shown.
    var sent: DownloadChoiceSet {
        var sent = self
        sent.useNextTime = keepsForNextTime
        return sent
    }
}

// MARK: - File Names' name picker (ADR-0034 §1)

/// A field of a File Names template (`TemplateField`).
enum NameField: Hashable, Sendable, CaseIterable {
    case artist, albumArtist, album, title, track, disc, year, source
}

/// What the name picker puts between parts (`TemplateSeparator`): a space, " - " or ".".
enum NameSeparator: Hashable, Sendable, CaseIterable {
    case space, dash, dot
}

/// One part of a File Names template, as the name picker shows it (`TemplatePart`).
enum NamePart: Hashable, Sendable {
    case field(NameField)
    /// `/`: what follows goes in a folder named by what comes before.
    case folder
    case separator(NameSeparator)
    /// Text typed in the template's text field.
    case text(String)
}

/// What is wrong with a template (`TemplateIssue`): all but `.noTitle` keep it from being saved.
enum NameIssue: Hashable, Sendable {
    case empty
    case unknownField(String)
    case unclosed
    case emptyFolder
    case endsWithFolder
    case noTitle
}

/// One change the name picker makes (`TemplateEdit`).
enum NameEdit: Hashable, Sendable {
    /// Adds a part at the end.
    case add(NamePart)
    case remove(index: Int)
    /// Move Left: `to` is `from - 1`; Move Right: `from + 1`.
    case move(from: Int, to: Int)
}

/// File Names as the name picker shows it (`DownloadTemplate`): the parts, what is wrong (errors
/// first, then the warning), whether it can be saved, and the live preview (empty without parts).
struct NameTemplate: Hashable, Sendable {
    var parts: [NamePart]
    var issues: [NameIssue]
    var valid: Bool
    var preview: String

    static let empty = NameTemplate(parts: [], issues: [.empty], valid: false, preview: "")
}

// MARK: - Downloads (ADR-0025)

/// What `download` downloads (`DownloadTarget`).
enum DownloadRequest: Hashable, Sendable {
    /// One song from a source.
    case track(SourceSong)
    /// Every song of a source's album or playlist.
    case collection(plugin: String, id: String, kind: ResultKind)

    /// The source it downloads from.
    var plugin: String {
        switch self {
        case .track(let song): return song.plugin
        case .collection(let plugin, _, _): return plugin
        }
    }
}

/// Why downloads wait (`DownloadsPaused`).
enum DownloadsPause: Hashable, Sendable {
    /// No network.
    case offline
    /// A metered network with Pause on Metered Connections on.
    case metered
}

/// Why a download failed (`DownloadError`); the app words it.
enum DownloadProblem: Hashable, Sendable {
    case notAllowed(service: String)
    case notOffered(service: String)
    /// A community source sent only a preview of the song (ADR-0029 §3).
    case preview(service: String)
    /// A community source sent a protected file, which Jellyfesh never decrypts.
    case protected(service: String)
    case network(String)
    case storage(String)
    case other(String)
}

/// Where a download is (`DownloadState`).
enum DownloadPhase: Hashable, Sendable {
    /// Waiting for its turn, or for the network.
    case queued
    case downloading
    case done
    case failed(DownloadProblem)
}

/// One download (`DownloadItem`).
struct DownloadEntry: Identifiable, Hashable, Sendable {
    var id: UInt64
    var track: SourceSong
    var phase: DownloadPhase
    var bytesDone: UInt64
    var bytesTotal: UInt64?
    /// The file, once finished.
    var path: String?
    /// Its library track, once finished.
    var libraryID: Int64?
    /// The server's original rather than a conversion.
    var original: Bool
    /// The source it came from, by name (ADR-0029); empty when the core does not say.
    var source: String = ""
}

/// The `Downloads` slice.
struct DownloadsState: Hashable, Sendable {
    var version: UInt64
    /// Where downloads go: the person's folder, or the default one.
    var folder: String
    /// In progress (queue order), then finished by album.
    var items: [DownloadEntry]
    /// Space the finished downloads take, in bytes.
    var bytesUsed: UInt64
    var paused: DownloadsPause?

    static let empty = DownloadsState(version: 0, folder: "", items: [], bytesUsed: 0, paused: nil)
}

// MARK: - The sources' likes and playlists (ADR-0024)

/// One of a source's lists (`SourceLibraryPart`).
enum SourceListPart: Hashable, Sendable {
    case likedSongs, likedAlbums, likedArtists, playlists
}

/// An entry of a source's list (`SourceLibraryEntry`).
struct SourceListEntry: Hashable, Sendable, Identifiable {
    var item: SourceResult
    /// Playlists: the person's own (or collaborative), not followed.
    var owned: Bool
    /// Playlists: the source lists its songs here; otherwise only Play by context and Open in
    /// {Service}.
    var songsListed: Bool

    var id: String { item.id }
}

/// One list of a source (`SourceLibraryList`): its first page, kept with its age.
struct SourceList: Hashable, Sendable {
    var part: SourceListPart
    var entries: [SourceListEntry]
    var total: UInt32?
    /// `SourceLibraryMore`'s cursor; nil when there is no more.
    var next: String?
    /// When it was last loaded, in ms since the Unix epoch ("Updated 5 minutes ago").
    var refreshedAtMs: Int64?
    var loading: Bool
    var error: String?
}

/// A source's likes and playlists (`SourceLibrary`).
struct SourceLibraryInfo: Hashable, Sendable, Identifiable {
    var plugin: String
    var name: String
    var attribution: String?
    /// Liked Songs, Liked Albums, Liked Artists, Playlists, in that order; lists it does not keep
    /// are left out.
    var lists: [SourceList]

    var id: String { plugin }
}

/// The `SourceLibrary` slice.
struct SourceLibraryState: Hashable, Sendable {
    var version: UInt64
    var sources: [SourceLibraryInfo]

    static let empty = SourceLibraryState(version: 0, sources: [])
}

/// More of a source's list (`SourceLibraryPage`).
struct SourceLibraryPageBatch: Hashable, Sendable {
    var request: CommandID
    var plugin: String
    var part: SourceListPart
    var entries: [SourceListEntry]
    var next: String?
    var error: String?
}

/// More of one kind of a source's search results (`SearchPage`).
struct SearchPageBatch: Hashable, Sendable {
    var request: CommandID
    var query: String
    var source: String
    var kind: ResultKind
    var items: [SourceResult]
    var next: String?
    var error: String?
}

/// Settings › Appearance › Mini Player (`MiniPlayerSettings`).
struct MiniPlayerOptions: Hashable, Sendable {
    var keepOnTop: Bool
    var openWhenWindowClosed: Bool
    var showLyricsLine: Bool
    /// Android's Mini Player in Picture-in-Picture; kept as the core has it.
    var androidPip: Bool
    var layout: MiniPlayerLayoutOption = .card
    var shape: MiniPlayerShapeOption = .rounded
    var size: MiniPlayerSizeOption = .medium
    /// The size the person dragged the window to, read with `size` Custom.
    var width: UInt32 = 340
    var height: UInt32 = 122
    /// Hide at the Screen's Edge (Jellyfesh Pro): the window follows `MiniWindowSpec.hideAtEdge`,
    /// which is off without Pro.
    var hideAtEdge: Bool = true

    /// The core's defaults (ADR-0026 §4, ADR-0049).
    static let defaults = MiniPlayerOptions(keepOnTop: true, openWhenWindowClosed: false, showLyricsLine: true,
                                            androidPip: false)
}

/// What the mini player shows (`MiniPlayerLayout`, ADR-0049).
enum MiniPlayerLayoutOption: Hashable, Sendable, CaseIterable {
    /// The cover, with the lines and the buttons beside it.
    case card
    /// The cover alone; the lines and the buttons show over it while the window is pointed at or has
    /// the keyboard's focus.
    case cover
    /// One thin row.
    case bar
}

/// The mini player's outline (`MiniPlayerShape`): a capsule's cover alone is a circle.
enum MiniPlayerShapeOption: Hashable, Sendable, CaseIterable {
    case rounded, square, capsule
}

/// How large the mini player is (`MiniPlayerSize`): Custom once the person dragged its edge.
enum MiniPlayerSizeOption: Hashable, Sendable, CaseIterable {
    case small, medium, large, custom
}

/// The mini player's window with every length resolved, in points (`MiniWindow`, ADR-0049;
/// docs/core-api.md, "The mini player's window"). The app has no number of its own for this window.
struct MiniWindowSpec: Hashable, Sendable {
    /// How small and large the window can be dragged.
    struct Limits: Hashable, Sendable {
        var minWidth: CGFloat
        var minHeight: CGFloat
        var maxWidth: CGFloat
        var maxHeight: CGFloat
        /// Its width and height stay equal.
        var square: Bool
    }

    /// How many lines of text have room beside the cover.
    enum Lines: Hashable, Sendable {
        /// "Title · Artist".
        case one
        /// The title over the artist; the line being sung takes the artist's place while there is one.
        case two
        /// The line being sung has its own.
        case three
    }

    /// Where Close Mini Player is: the top corner at the end, the end of the row, or the top in the
    /// middle.
    enum ClosePlace: Hashable, Sendable {
        case corner, end, top
    }

    /// A line along the bottom edge, or a ring along the circle's.
    enum Progress: Hashable, Sendable {
        case line, ring
    }

    var layout: MiniPlayerLayoutOption
    var shape: MiniPlayerShapeOption
    var width: CGFloat
    var height: CGFloat
    var limits: Limits
    var corner: CGFloat
    /// From the window's edges to the cover.
    var padding: CGFloat
    /// From the end edge to the lines and the buttons: Close has its room there.
    var endPadding: CGFloat
    /// From the cover's edges to what lies over it (the Cover layout).
    var inset: CGFloat
    var cover: CGFloat
    var coverCorner: CGFloat
    /// Between the cover and the lines, and the lines and the buttons.
    var gap: CGFloat
    var lines: Lines
    /// The line being sung has a place; `lyricsLine` is Show Lyrics Line itself.
    var lyrics: Bool
    var lyricsLine: Bool
    /// Text sizes, before the look's text scale.
    var title: CGFloat
    var second: CGFloat
    var lyric: CGFloat
    /// Diameters of play, of previous and next, and of Close; `glyph` is the drawing in the first three.
    var play: CGFloat
    var skip: CGFloat
    var glyph: CGFloat
    var close: CGFloat
    var closeAt: ClosePlace
    var progress: Progress
    var progressWidth: CGFloat
    /// From the window's sides to the line's ends.
    var progressInset: CGFloat
    /// It hides at the screen's edge: the setting, with Pro active.
    var hideAtEdge: Bool
    /// What it was made with, for `MiniWindowGeometry.sized`.
    var cornerScale: CGFloat
    var textScale: CGFloat

    var size: CGSize { CGSize(width: width, height: height) }

    /// The core's default, a rounded Card of the middle size, for the frames before its snapshot
    /// (tests hold it against the core's own).
    static let standard = MiniWindowSpec(
        layout: .card, shape: .rounded, width: 340, height: 122,
        limits: Limits(minWidth: 260, minHeight: 92, maxWidth: 720, maxHeight: 220, square: false),
        corner: 16, padding: 14, endPadding: 14, inset: 0, cover: 84, coverCorner: 12, gap: 12, lines: .three,
        lyrics: true, lyricsLine: true, title: 14, second: 12, lyric: 13, play: 31, skip: 29, glyph: 12, close: 22,
        closeAt: .corner, progress: .line, progressWidth: 2, progressInset: 16, hideAtEdge: false, cornerScale: 1,
        textScale: 1
    )
}

/// Where the mini player is while it is kept at an edge of its screen (`WindowDock`), in AppKit's
/// coordinates: where it shows, where it is hidden, and the tab that brings it back.
struct MiniWindowDock: Equatable, Sendable {
    enum Edge: Hashable, Sendable {
        case left, right, top
    }

    var edge: Edge
    var shown: CGRect
    var hidden: CGRect
    var tab: CGRect
}

// MARK: - Sources

enum PluginBadgeKind: Hashable, Sendable {
    case official, community
}

/// How a source signs in (`AuthMethod`).
enum SignInMethod: Hashable, Sendable, CaseIterable {
    case qr, oauth, cookieImport, passwordExchange, apiKey
}

/// One installed source (`PluginSummary`).
struct SourcePlugin: Identifiable, Hashable, Sendable {
    var id: String
    var name: String
    var version: String
    var author: String
    var badge: PluginBadgeKind
    var vendorPlayback: Bool
    var capabilities: [String]
    var signInMethods: [SignInMethod]
    var enabled: Bool
    var account: String?
    var settingsSchemaJSON: String
    var settingsJSON: String
    var iconPath: String?
    /// The service plays on the person's own devices; Jellyfesh is its remote control (ADR-0018).
    /// Its songs never join the queue.
    var remotePlayback = false
    /// What its views must credit ("Content from {Service}"), when it asks for that.
    var attribution: String? = nil
    /// An extension (`PluginKind::Extension`: AI Lyrics, Customize; Settings › Extensions) rather
    /// than a music source (Settings › Sources).
    var isExtension = false
    /// It has a Jellyfesh Pro capability (AI Lyrics, Customize).
    var requiresPro = false
    /// The host imports the manifest declares (`audio`, `speech`).
    var permissions: [String] = []
    /// It has a Discover page of its own.
    var hasDiscover = false
    /// It describes items (biography, notes, facts).
    var hasDetails = false
    /// It shows comments: Now Playing offers a Comments pane.
    var hasComments = false
    /// One line from its manifest.
    var summary: String? = nil
    /// It lists the person's likes and playlists (ADR-0024).
    var hasLibrary = false
    /// It offers downloads from the person's server (ADR-0025): Download in its menus.
    var offersDownloads = false
    /// The streaming levels it offers, best first; empty when its service sets the quality.
    var qualities: [StreamingQualityOption] = []
    /// Every signed-in account, in the order they were added; one is active and `account` is its
    /// name (ADR-0029 §1).
    var accounts: [SourceAccount] = []
    /// What it gives Jellyfesh, in the core's order: "What {Service} Gives Jellyfesh" (ADR-0029).
    var offers: [SourceOffer] = []
    /// A community plugin older than this release's copy: the newer version.
    var update: String? = nil

    /// The account the source's calls use.
    var activeAccount: SourceAccount? { accounts.first(where: \.active) }

    var canBrowse: Bool { capabilities.contains("browse") }
    var canSearch: Bool { capabilities.contains("search") }
}


/// One thing a source gives Jellyfesh (`SourceOffer`, ADR-0029): a line of "What {Service} Gives
/// Jellyfesh".
enum SourceOffer: Hashable, Sendable {
    case search, likedSongs, likedAlbums, likedArtists, playlists, recommendations, discover, lyrics,
         comments, details, downloads, qualityLevels, remotePlayback
}

/// One of a source's signed-in accounts (`SourceAccount`, ADR-0029 §1). The id is the core's
/// (`a1`, `a2`, …), for switching and signing out; only the name is ever shown.
struct SourceAccount: Identifiable, Hashable, Sendable {
    var id: String
    var name: String
    var active: Bool
}

/// A music service offered in Add a Source while its official plugin is installed
/// (`SourcePreset`). `.connectSource` connects to it.
struct SourcePreset: Identifiable, Hashable, Sendable {
    /// Stable name: `jellyfin`, `navidrome`, `subsonic`.
    var id: String
    /// The service's own name.
    var name: String
    /// The plugin that connects to it; sign-in steps arrive under this id.
    var plugin: String
    /// The plugin's sign-in methods, in its order.
    var signInMethods: [SignInMethod]
    /// The person types the server's address (a self-hosted server).
    var needsAddress: Bool
    /// The address set now, to fill the field with.
    var address: String?
    /// An address to show as an example in that field.
    var addressExample: String?
    /// The plugin's signed-in account.
    var account: String?
}

/// The `Sources` slice.
struct SourcesState: Hashable, Sendable {
    var version: UInt64
    var plugins: [SourcePlugin]
    /// The services Add a Source offers, in their order. Empty by default, so a state built from
    /// plugins alone (tests, the frames before the core's snapshot) needs no services.
    var presets: [SourcePreset] = []
    /// Allow Unofficial Plugins is on: community plugins may run (ADR-0033).
    var allowCommunity: Bool
    /// Plugins may be installed from files and community plugins allowed: false in store builds,
    /// which hide Install from File… and Allow Unofficial Plugins (ADR-0021 §4).
    var canInstallPlugins = true
    /// This release's Community Plugins download, for a community plugin's update notice.
    var communityPluginsURL: String? = nil
    /// Turning on Allow Unofficial Plugins shows its one warning first: until the person accepts it
    /// once (the core's `community_warning`, ADR-0033).
    var communityWarning = false

    static let empty = SourcesState(version: 0, plugins: [], allowCommunity: false)

    /// The music sources (Settings › Sources, the Sources page).
    var sourcePlugins: [SourcePlugin] { plugins.filter { !$0.isExtension } }
    /// The extensions (Settings › Extensions).
    var extensionPlugins: [SourcePlugin] { plugins.filter(\.isExtension) }
}

/// What a sign-in field holds (`AuthFieldKind`): it picks the field and what the system offers to
/// fill it with.
enum SignInFieldKind: Hashable, Sendable {
    case text, email, url
    /// Digits only, such as a one-time code.
    case number
    /// A `Cookie:` header copied from a browser (Paste Cookies).
    case cookieHeader
}

/// A field to ask for during sign-in (`AuthField`).
struct SignInField: Hashable, Sendable {
    var name: String
    var label: String
    var kind: SignInFieldKind = .text
    /// Masks the input (passwords, keys).
    var secret: Bool
    /// The person must fill it in: Sign In waits for it.
    var required: Bool = true
    var placeholder: String?
    /// A sentence of help under the field.
    var help: String? = nil
}

/// One step of a sign-in flow (`AuthStep`).
enum SignInStep: Hashable, Sendable {
    /// A QR code for the service's app to scan, with the plugin's sentence about it.
    case showQR(data: String, hint: String? = nil, expiresAtMs: Int64?)
    /// A code to enter on another device (Jellyfin's Quick Connect), shown large; `hint` says where.
    /// `qr` (plugin API 1.5, ADR-0036): the page where the code goes, drawn as a QR code beside it.
    case showCode(code: String, hint: String, expiresAtMs: Int64?, qr: String? = nil)
    case openURL(String)
    case askFields([SignInField])
    case waiting(String)
    case done(account: String)
    case failed(String)
}

/// A sign-in flow moved on (`AuthUpdate`).
struct SignInUpdate: Hashable, Sendable {
    var plugin: String
    var flow: UInt64
    var step: SignInStep
}

enum ResultKind: Hashable, Sendable {
    case track, album, artist, playlist, folder
}

/// A search or browse result from the library or a source (`SourceItem`).
struct SourceResult: Identifiable, Hashable, Sendable {
    var source: String
    var kind: ResultKind
    var itemID: String
    var title: String
    var subtitle: String?
    var album: String?
    var durationMs: UInt64?
    var artwork: ArtworkLocation?
    var playable: Bool
    var unplayableReason: String?
    var track: TrackReference?
    var alsoIn: [String]
    /// An `https` link that opens the item in its service (Open in {Service}); the main action
    /// of an item that cannot play here.
    var link: String? = nil
    /// Go to Artist for a source's track or album: the source's id of its artist.
    var artistID: String? = nil
    /// Go to Album for a source's track: the source's id of its album.
    var albumID: String? = nil
    /// A source track with a finished download (it plays the file): the Downloaded mark.
    var downloaded = false
    /// A library item's artwork, by its content hash (the library's Discover page, Because You
    /// Played, library search results): drawn from the library's thumbnails.
    var artworkHash: String? = nil

    var id: String { "\(source)\u{1F}\(kind)\u{1F}\(itemID)" }

    /// The picture to draw: the library's by its hash first (a library song in merged search may
    /// also carry a source's picture), else the item's own.
    var artworkSource: ArtworkSource? {
        ArtworkSource(hash: artworkHash, location: artwork)
    }

    /// What `Details` and `Comments` name it by.
    var itemReference: ItemReference? {
        if source == "library", let id = Int64(itemID) {
            switch kind {
            case .track: return .track(id: id)
            case .album: return .album(id: id)
            case .artist: return .artist(id: id)
            case .playlist, .folder: return nil
            }
        }
        return .source(plugin: source, kind: kind, id: itemID)
    }
}

/// Results from one source for one search (`SearchUpdate`).
struct SearchBatch: Hashable, Sendable {
    var request: CommandID
    var query: String
    var source: String
    /// The All tab's rows.
    var items: [SourceResult]
    var error: String?
    var done: Bool
    /// Part of the merged results (the library, From Your Sources); false for a source whose terms
    /// forbid merging, whose results stay in a section of their own (ADR-0024 §4).
    var merged = true
    /// The source's own results kind by kind, for its tab.
    var groups: [SearchKindGroup] = []
}

/// One kind of a source's search results, for its tab (`SearchGroup`).
struct SearchKindGroup: Hashable, Sendable {
    var kind: ResultKind
    var items: [SourceResult]
    /// Show More's cursor; nil when there is no more.
    var next: String?
    var total: UInt32?
}

/// One page of a source's catalogue (`BrowseUpdate`).
struct BrowseBatch: Hashable, Sendable {
    var request: CommandID
    var plugin: String
    var node: String?
    var items: [SourceResult]
    var nextPage: UInt32?
    var error: String?
}

enum SearchArea: Hashable, Sendable {
    case all, library
    case plugin(String)
}

// MARK: - Remote sessions (ADR-0018)

/// What a device of a remote source is (`RemoteDeviceKind`).
enum ServiceDeviceKind: Hashable, Sendable, CaseIterable {
    case computer, smartphone, speaker, tv, car, other
}

/// A device a remote source plays on (`RemoteDevice`).
struct ServiceDevice: Identifiable, Hashable, Sendable {
    var id: String
    var name: String
    var kind: ServiceDeviceKind
    /// The device playing (or last playing) for the account.
    var active: Bool
    /// Its volume, 0–100, when Jellyfesh may change it.
    var volumePercent: UInt32?
}

/// The `Remote` slice: while `source` is set, Jellyfesh controls a service's own player and
/// shows its track instead of the engine's (`RemoteSnapshot`).
struct RemoteSession: Equatable, Sendable {
    var version: UInt64
    /// The source in control; nil without a session.
    var source: String?
    /// That source's name: Open in {Service}, "Up Next is in {Service}."
    var sourceName: String?
    var status: PlaybackStatus
    /// The track playing, as the service reports it.
    var item: SourceResult?
    /// The album or playlist it plays from, when the service says.
    var context: SourceResult?
    /// Time base for the progress bar, like the playback slice's.
    var anchor: Anchor
    var shuffle: Bool
    var repeatMode: RepeatOption
    /// The device playing.
    var device: ServiceDevice?
    /// Every device the service lists (the Devices picker).
    var devices: [ServiceDevice]
    /// What went wrong last talking to the service; on a slice without a source, why the session
    /// ended.
    var error: String?
    /// The quality menu's note while the session runs ("Quality is set in {service}.").
    var qualityNote: QualityNoteOption? = nil
    /// `item`'s artist line in pieces and its album page in the source (ADR-0038 §3).
    var artists: [ArtistLink] = []
    var albumPage: ItemReference? = nil

    static let idle = RemoteSession(version: 0, source: nil, sourceName: nil, status: .stopped, item: nil,
                                    context: nil, anchor: .zero, shuffle: false, repeatMode: .off, device: nil,
                                    devices: [], error: nil)
}

/// What `CoreCommand.remote` asks of the remote session (`RemoteAction`).
enum RemoteRequest: Hashable, Sendable {
    /// Asks the service for its devices and state now (the Devices picker opens).
    case refresh
    /// Moves playback to this device.
    case transfer(device: String)
    /// The playing device's volume, 0–100.
    case setVolume(percent: UInt32)
    /// Stops controlling the service; its player carries on.
    case end
}

// MARK: - Distribution and Pro (ADR-0021)

/// How this build reached the person (`Distribution`): the macOS app is a direct download, a Mac
/// App Store build or built from source.
enum AppDistribution: Hashable, Sendable {
    case direct, appStore, source
}

/// A store that sells Jellyfesh Pro (`Store`).
enum ProShop: Hashable, Sendable {
    case appStore, microsoftStore, googlePlay
}

/// What a store says about Jellyfesh Pro, as the app verified it with the platform
/// (`StoreEntitlement`).
struct ProEntitlement: Hashable, Sendable {
    var store: ProShop
    /// The store's product id (`org.jellyfesh.pro`).
    var product: String
    /// The person owns it now (false after a refund or revocation).
    var active: Bool
    /// The store's transaction id.
    var transaction: String?
}

/// Where Pro comes from (`ProSource`).
enum ProOrigin: Hashable, Sendable {
    case none
    /// A Pro Preview build: "Pro features are free in this preview build."
    case preview
    /// "Jellyfesh Pro · Purchased".
    case store(ProShop)
    /// A code whose last group is `suffix`; `ProState.code` has its status.
    case code(suffix: String)
    /// The account this Mac is signed in to; `ProState.account` has its status (ADR-0057).
    case account(name: String)
}

/// What the code's checks said (`CodeState`, ADR-0032 §5).
enum CodeCheckState: Hashable, Sendable {
    /// "Pro is on · code …-ABCDE · checked today".
    case on
    /// "Checking your code…".
    case checking
    /// "Couldn't check your code; Pro stays on until {date}."
    case unchecked
    /// Pro is paused, saying why.
    case paused
    /// "This code was removed, so Pro is off."
    case removed
    /// "This code expired on {date}, so Pro is off." (ADR-0043 §4).
    case expired
    /// "This device was signed out of this code, so Pro is off." (ADR-0043 §3).
    case signedOut
}

/// Why a check of the code could not answer (`CodeProblem`).
enum CodeCheckProblem: Hashable, Sendable {
    case offline, unavailable, invalid
}

/// Why Enter Code refused a code (`CodeError`); `limit` and `expired` come from the Pro server (ADR-0043).
enum CodeRefusal: Hashable, Sendable {
    case malformed, notListed, offline, unavailable, invalid, limit, expired
    /// This Mac is signed in to an account whose Pro works, and the code belongs to another account (ADR-0057).
    case taken
}

/// The code kept on this device (`ProCodeStatus`).
struct ProCodeInfo: Hashable, Sendable {
    /// The code's last group: "code …-ABCDE".
    var suffix: String
    var state: CodeCheckState
    /// The last successful check, ms since the epoch.
    var checkedAtMs: Int64
    /// While unchecked: when Pro pauses.
    var untilMs: Int64?
    /// While unchecked or paused: why.
    var problem: CodeCheckProblem?
    /// The controller's switch: codes are checked at every launch.
    var checkAtLaunch: Bool
    /// When the code stops working, if it has an expiry (ADR-0043 §4).
    var expiresMs: Int64? = nil
    /// This Mac is signed in with the Pro server (ADR-0043).
    var signedIn: Bool = false
}

/// The offer to sign this Mac in with the Jellyfesh Pro server (`ProSignIn`, ADR-0054): there is one, and
/// this Mac isn't signed in with it. Nothing is sent to it before `signInDevice`.
struct ProSignInInfo: Hashable, Sendable {
    /// When Pro pauses unless this Mac signs in, ms since the epoch.
    var untilMs: Int64
    /// Pro is paused until this Mac signs in.
    var needed: Bool
    /// The person hasn't seen the offer: show it now, by itself (Not Now is `putOffSignIn`).
    var prompt: Bool
    /// The sign-in is running: Sign In This Device reads "Signing In…".
    var signingIn: Bool = false
    /// Why the last try didn't sign this Mac in, worded as Enter Code's.
    var refusal: CodeRefusal? = nil
    /// With `refusal` `.limit`: how many devices the code is signed in on.
    var devicesInUse: UInt32? = nil
    /// The code isn't in the keychain any more: open Enter Code, which signs this Mac in.
    var codeNeeded: Bool = false
}

/// The account this Mac is signed in to (`ProAccount`, ADR-0057; docs/accounts.md), and what its checks said.
struct ProAccountInfo: Hashable, Sendable {
    var name: String
    var state: AccountStanding
    /// When the server last answered for it, ms since the epoch.
    var checkedAtMs: Int64
    /// While unchecked: when Pro pauses.
    var untilMs: Int64? = nil
    /// Why the last check failed, until one succeeds; nil while on or signed out.
    var problem: CodeCheckProblem? = nil
    /// When the account's Pro ends; while expired, when it ended. Nil: it has no end.
    var expiresMs: Int64? = nil
    /// How many devices are signed in, this one among them.
    var devices: UInt32 = 1
    /// How many may be; nil: any number.
    var limit: UInt32? = nil
    /// Its Pro comes from a code that is joined to it.
    var fromCode: Bool = false
    /// The seller made its password: ask the person to choose their own.
    var temporaryPassword: Bool = false
}

/// How the account this Mac is signed in to stands (`AccountState`).
enum AccountStanding: Hashable, Sendable {
    /// Signed in, and its Pro works.
    case on
    /// Signed in, and the account has no Pro.
    case noPro
    /// A check is running and the account is not on.
    case checking
    /// The last check failed; Pro stays on until `untilMs`.
    case unchecked
    /// Checks have failed for 14 days: Pro is paused, saying why (`problem`).
    case paused
    /// The account's Pro ended (`expiresMs`).
    case expired
    /// This Mac was signed out of the account, which may be gone: the person signs in again.
    case signedOut
}

/// A device that is signed in to the account, or with its code (`AccountDevice`).
struct AccountDeviceInfo: Identifiable, Hashable, Sendable {
    /// For `signOutAccountDevices` and `signInAccount`; never shown.
    var id: String
    /// `macos`, `windows`, `linux`, `android` or `web`.
    var platform: String
    /// "macOS 15.2"; may be empty.
    var os: String
    /// "Mac14,2", "Chrome 131"; may be empty.
    var model: String
    /// The Jellyfesh version it has; may be empty.
    var app: String
    /// When it first signed in, ms since the epoch.
    var firstMs: Int64
    /// When it was last used.
    var lastMs: Int64
    /// It is this Mac.
    var thisDevice: Bool
}

/// What is being done with accounts (`AccountTask`).
enum AccountActivity: Hashable, Sendable {
    case lookingUp, signingIn, making, changingPassword, loadingDevices
    /// Other devices are being signed out.
    case signingOut
    case deleting
}

/// Why it wasn't done (`AccountError`); the app words it.
enum AccountRefusal: Hashable, Sendable {
    /// This can't be a name: 3 to 64 letters, digits and . _ - @ +, without spaces.
    case name
    /// This can't be a password: it has fewer than 8 characters (or more than 128).
    case password
    /// The name or the password is wrong: never which.
    case wrong
    /// Another account has the name.
    case taken
    /// Only the seller makes accounts.
    case closed
    /// An account is made only with a code.
    case codeNeeded
    /// The code can't be used for an account.
    case codeInvalid
    /// The code belongs to another account.
    case codeTaken
    /// The account is signed in on as many devices as it allows (`ProState.accountDevices`).
    case limit
    /// The seller blocked the account.
    case blocked
    /// Too many tries (`ProState.accountWaitMs`).
    case tooManyTries
    /// The server takes no more accounts now.
    case full
    /// No Jellyfesh Pro server is known that has accounts: a code still works.
    case noServer
    /// The server could not be reached.
    case offline
    /// The server gave no answer.
    case unavailable
    /// The answer did not verify: an update may help.
    case invalid
}

/// Who makes accounts, as the seller chose (`SignUp`).
enum SignUpPolicy: Hashable, Sendable {
    /// Anyone: Make an Account, with a code or without.
    case open
    /// Whoever has a code: Make an Account asks for one, unless one is kept on this Mac.
    case withCode
    /// Only the seller: no Make an Account.
    case closed
}

/// The `Pro` slice.
struct ProState: Hashable, Sendable {
    var version: UInt64
    var active: Bool
    var origin: ProOrigin
    var preview: Bool
    /// The stores this build can sell Pro in: Buy and Restore Purchases only for these.
    var stores: [ProShop]
    /// Enter Code… works in this build (false in App Store builds).
    var codes: Bool
    /// The code kept on this device, if one was entered.
    var code: ProCodeInfo?
    /// Enter Code is reading the list: Activate reads "Checking…".
    var entering: Bool
    /// Why the last code entered was refused.
    var codeRefusal: CodeRefusal?
    /// With `codeRefusal` `.limit`: how many devices the code is signed in on.
    var devicesInUse: UInt32? = nil
    /// Entering a code signs this Mac in with the Jellyfesh Pro server: Settings says what is sent.
    var signsIn: Bool = false
    /// The offer to sign this Mac in with it (ADR-0054), while there is one.
    var signIn: ProSignInInfo? = nil
    /// This build can sign in to accounts (ADR-0057): Sign In… comes before Enter Code….
    var accounts: Bool = false
    /// The account this Mac is signed in to, or was until the server said otherwise. A code may be kept beside
    /// it: `origin` says which one gives Pro.
    var account: ProAccountInfo? = nil
    /// What is being done with accounts now.
    var accountActivity: AccountActivity? = nil
    /// Why the last thing done with accounts failed, until the next try or `forgetAccountRefusal`.
    var accountRefusal: AccountRefusal? = nil
    /// With `accountRefusal` `.tooManyTries`: how long to wait, in ms.
    var accountWaitMs: Int64? = nil
    /// The devices the account is signed in on, the last used first: after `loadAccountDevices`, and with
    /// `accountRefusal` `.limit`, when one of them has to go for this Mac.
    var accountDevices: [AccountDeviceInfo]? = nil
    /// Who makes accounts, once the server said it (`lookForAccounts`).
    var signUp: SignUpPolicy? = nil

    static let inactive = ProState(version: 0, active: false, origin: .none, preview: false, stores: [], codes: true,
                                   code: nil, entering: false, codeRefusal: nil)
}

// MARK: - Updates (ADR-0021 §5)

/// A newer release (`UpdateInfo`).
struct ReleaseInfo: Hashable, Sendable {
    var version: String
    /// Its release page.
    var url: String
}

/// The `Update` slice.
struct UpdateState: Hashable, Sendable {
    var version: UInt64
    /// Direct downloads: show Check for Updates and its setting.
    var supported: Bool
    var checking: Bool
    var available: ReleaseInfo?
    var lastCheckedMs: Int64?
    var auto: Bool
    var error: String?

    static let unsupported = UpdateState(version: 0, supported: false, checking: false, available: nil,
                                         lastCheckedMs: nil, auto: false, error: nil)
}

// MARK: - AI Lyrics (ADR-0019)

/// Where AI Lyrics recognises the words (`AiLyricsMode`).
enum LyricsMakingMode: Hashable, Sendable {
    case onDevice, online
}

/// What making lyrics would do now (`AiLyricsPlan`).
struct LyricsMakingPlan: Hashable, Sendable {
    var mode: LyricsMakingMode
    /// In the plugin's words: "Whisper Base on this device".
    var engine: String
    /// The origin the online mode sends audio to.
    var uploadTo: String?
    var automatic: Bool
}

/// What must happen before lyrics can be made (`AiLyricsNeed`).
enum LyricsMakingNeed: Hashable, Sendable {
    case nothing
    /// Jellyfesh Pro is inactive: the Pro sheet.
    case pro
    /// The online mode needs the person's API key.
    case signIn
    /// "Send This Song to {origin}?", answered with `AllowAudioUpload`.
    case consent(origin: String)
    /// Download this model first.
    case model(id: String, name: String, bytes: UInt64)
    case unavailable(reason: String)
}

/// Where a lyrics job is (`LyricsJobStage`).
enum LyricsJobStep: Hashable, Sendable {
    case waiting
    case readingAudio
    case sending(origin: String)
    /// 0–1.
    case recognising(fraction: Float)
    case timingWords
    case done
    case failed(message: String)
    case cancelled

    /// Still to finish: waiting or running.
    var isActive: Bool {
        switch self {
        case .done, .failed, .cancelled: return false
        default: return true
        }
    }
}

/// A lyrics job (`LyricsJob`).
struct LyricsMakingJob: Identifiable, Hashable, Sendable {
    var id: UInt64
    var title: String
    var artist: String?
    /// The queue entry it is for, when it was made for the song playing.
    var uid: UInt64?
    /// The library track it is for.
    var libraryID: Int64?
    var step: LyricsJobStep
}

/// Where an on-device speech model is (`SpeechModelStatus`).
enum SpeechModelProgress: Hashable, Sendable {
    case notDownloaded
    /// 0–1.
    case downloading(fraction: Float)
    case ready
    case failed(message: String)
}

/// What an on-device model is good at (`ModelNote`): each has its line in On-Device Models
/// (docs/models.md).
enum ModelStrength: Hashable, Sendable, CaseIterable {
    case quickest, quick, quickEnglish, light, balanced, exact, exactQuick, exactFull
    case mostExactLight, mostExact, texts
}

/// What On-Device Models says of a model beside its name, its size and its download
/// (docs/models.md): of a speech model and a text model alike.
struct ModelFacts: Hashable, Sendable {
    /// What an interrupted download left: the next one goes on from there, Delete… removes it.
    var keptBytes: UInt64 = 0
    var strength: ModelStrength?
    /// The memory it takes while it works, at its most.
    var memoryBytes: UInt64 = 0
    /// How many languages it understands.
    var languages: UInt32 = 0
    /// The language it understands (a BCP 47 tag), when it is one alone.
    var language: String?
    /// Recommended for this device.
    var recommended = false
    /// The round mark: the plugin works with it. One of them has it, here or not.
    var inUse = false
    /// Chosen, and used as soon as its download is done.
    var next = false
}

/// An on-device speech model (`SpeechModelState`).
struct SpeechModelInfo: Identifiable, Hashable, Sendable {
    var id: String
    var name: String
    var bytes: UInt64
    var progress: SpeechModelProgress
    var facts = ModelFacts()
}

/// An origin the person allowed a plugin to send audio to (`AudioConsent`).
struct AudioUploadConsent: Hashable, Sendable {
    var plugin: String
    var origin: String
}

/// The `AiLyrics` slice.
struct AiLyricsState: Hashable, Sendable {
    var version: UInt64
    /// Offer Create Synced Lyrics (Pro may still be needed: see `need`).
    var available: Bool
    var plugin: String?
    var plan: LyricsMakingPlan?
    var need: LyricsMakingNeed
    var jobs: [LyricsMakingJob]
    var models: [SpeechModelInfo]
    var consents: [AudioUploadConsent]

    static let idle = AiLyricsState(version: 0, available: false, plugin: nil, plan: nil,
                                    need: .unavailable(reason: ""), jobs: [], models: [], consents: [])
}

// MARK: - The look (ADR-0020)

enum LookTypeface: Hashable, Sendable {
    case system, rounded, serif, mono
}

enum LookDensity: Hashable, Sendable {
    case compact, standard, roomy
}

enum LookLyricsWeight: Hashable, Sendable {
    case regular, medium, semibold, bold, heavy
}

/// The colour of the sung part of lyrics (`LyricsHighlight`).
enum LookHighlight: Hashable, Sendable {
    case artwork, accent
    /// `0xRRGGBB`.
    case custom(rgb: UInt32)
}

/// A place of the sidebar (`Place`).
enum LookPlace: Hashable, Sendable, CaseIterable {
    case home, albums, artists, songs, playlists, favourites, search, sources
}

/// A section of Home (`HomeSection`).
enum LookHomeSection: Hashable, Sendable, CaseIterable {
    case summary, recentlyAdded, recentlyPlayed, mostPlayed, favourites
}

/// How Now Playing is laid out (`NowPlayingLayout`).
enum LookNowPlayingLayout: Hashable, Sendable {
    /// The v0.0.6 stage.
    case stage
    /// A large cover with the line being sung below it.
    case artwork
    /// Lyrics full width, a small cover in the corner.
    case lyrics
}

/// The player at the bottom of the window (`MiniPlayerStyle`).
enum LookMiniPlayerStyle: Hashable, Sendable {
    case bar, compact, floating
}

/// The `Look` slice: every value resolved, so the app applies one thing (ADR-0020). Lyrics have no
/// glow (ADR-0038 §1).
struct LookState: Hashable, Sendable {
    var version: UInt64
    /// Radii ×, 0–2.
    var cornerScale: Float
    /// Glass alpha and blur ×, 0–1.
    var glass: Float
    /// The field's strength, 0–1.
    var aurora: Float
    var typeface: LookTypeface
    /// Every type size ×, 0.85–1.30.
    var textScale: Float
    var density: LookDensity
    var lyricsWeight: LookLyricsWeight
    var lyricsHighlight: LookHighlight
    /// The places shown, in order; Settings is never listed and always shown.
    var sidebar: [LookPlace]
    var home: [LookHomeSection]
    var nowPlaying: LookNowPlayingLayout
    var miniPlayer: LookMiniPlayerStyle
    /// An appearance plugin sets the look; false: every value is the Luminous default but those the settings
    /// give (the glass style, the backdrop, `vinyl`, the mini player's window and the lyrics' own).
    var customized: Bool
    var plugin: String?
    /// The font for the whole interface (ADR-0039): a family Customize's Typeface names, or nil
    /// for `typeface`. The system's font stands in where it is missing.
    var fontFamily: String? = nil
    /// The glass style to draw (Standard while Pro is off) and its recipe: settings, not the
    /// plugin's, so they apply whether or not the look is customized.
    var glassStyle: GlassStyleOption = .standard
    var glassRecipe: GlassStyleRecipe = .standard
    /// The Now Playing backdrop the core resolves: the setting, with Fluid read as Artwork while
    /// Pro is off.
    var backdrop: BackdropOption = .artwork
    /// While `backdrop` is Fluid: how its glows move.
    var fluid: FluidBackdropSpec? = nil
    /// Now Playing's artwork as a turning record (ADR-0038 §4): the Vinyl setting while Pro is
    /// active, with or without an appearance plugin.
    var vinyl: Bool = false
    /// The mini player's window (ADR-0049): the settings, the look's corners and text size.
    var miniWindow: MiniWindowSpec = .standard
    /// The app's shortcut keys (ADR-0052): every command, in the order to list them, with the keys it has
    /// now. None before the core has answered.
    var shortcuts: [CommandKeys] = []
    /// What lyrics are set in (ADR-0059): the family, or without one the typeface. The person's choice in the
    /// lyrics' menu, else the interface's.
    var lyricsTypeface: LookTypeface = .system
    var lyricsFontFamily: String? = nil

    /// The Luminous look (`LookSnapshot::defaults`).
    static let luminous = LookState(
        version: 0, cornerScale: 1, glass: 1, aurora: 0.75, typeface: .system, textScale: 1,
        density: .standard, lyricsWeight: .bold, lyricsHighlight: .artwork,
        sidebar: LookPlace.allCases, home: [.summary, .recentlyAdded, .recentlyPlayed, .mostPlayed],
        nowPlaying: .stage, miniPlayer: .bar, customized: false, plugin: nil
    )
}

// MARK: - Discover, details, comments, covers (ADR-0022)

/// How a shelf lays out its items (`ShelfStyle`).
enum ShelfLayout: Hashable, Sendable {
    /// One row of covers that scrolls sideways.
    case row
    /// Covers that wrap.
    case grid
    /// A numbered list.
    case chart
}

/// One shelf of a Discover page (`Shelf`).
struct DiscoverShelf: Identifiable, Hashable, Sendable {
    var id: String
    var title: String
    var layout: ShelfLayout
    var items: [SourceResult]
    /// A node to browse for See All.
    var more: String?
}

/// A Discover page (`DiscoverPage`).
struct DiscoverAnswer: Hashable, Sendable {
    var request: CommandID
    var source: String
    var shelves: [DiscoverShelf]
    var error: String?
}

/// What a fact is (`FactKey`).
enum DetailFactKey: Hashable, Sendable {
    case version, genre, language, released, label, composer, lyricist, arranger, producer, popularity,
         quality, isrc, disc, track
    /// The service's own label.
    case other(label: String)
}

/// One fact about an item (`Fact`).
struct DetailFact: Hashable, Sendable {
    var key: DetailFactKey
    var value: String
}

/// ReplayGain values (`ReplayGainValues`): gains in dB, peaks as linear amplitude.
struct ReplayGainInfo: Hashable, Sendable {
    var trackGainDb: Float?
    var trackPeak: Float?
    var albumGainDb: Float?
    var albumPeak: Float?
}

/// Technical information about a file or a stream (`TechnicalInfo`).
struct TechnicalFacts: Hashable, Sendable {
    var format: AudioQuality
    var container: String?
    var fileSizeBytes: UInt64?
    var durationMs: UInt64?
    var replayGain: ReplayGainInfo?
    var path: String?
}

/// An item's details (`DetailsPage`).
struct DetailsAnswer: Hashable, Sendable {
    var request: CommandID
    var item: ItemReference
    var title: String
    var subtitle: String?
    /// Album notes, an artist's biography.
    var notes: String?
    var image: ArtworkLocation?
    var facts: [DetailFact]
    var technical: TechnicalFacts?
    var commentCount: UInt64?
    var attribution: String?
    var error: String?
}

/// A comment on a source item (`CommentEntry`).
struct SourceComment: Identifiable, Hashable, Sendable {
    var id: String
    var author: String
    var avatar: ArtworkLocation?
    var text: String
    var likes: UInt64?
    var timeMs: Int64?
    var replies: UInt64?
}

/// A page of comments (`CommentsPage`).
struct CommentsAnswer: Hashable, Sendable {
    var request: CommandID
    var item: ItemReference
    /// The hot comments, on the first page only.
    var hot: [SourceComment]
    var comments: [SourceComment]
    var total: UInt64?
    /// The page to ask for next.
    var next: String?
    var attribution: String?
    var error: String?
}

/// A source picture is in the artwork cache, or cannot be had (`ArtworkReady`).
struct ArtworkFetched: Hashable, Sendable {
    var url: String
    var sizePx: UInt32
    var path: String?
}

// MARK: - Players the app provides (ADR-0018 item 5)

/// An item a player the app provides plays or reports (`ExternalItem`).
struct ExternalMedia: Hashable, Sendable {
    var kind: ResultKind
    /// The player's own id for it.
    var id: String
    var title: String
    var artist: String?
    var album: String?
    var durationMs: UInt64?
    var artworkURL: String?
}

/// What a player the app provides is doing (`ExternalState`).
struct ExternalPlayerReport: Hashable, Sendable {
    var item: ExternalMedia?
    /// The album or playlist it plays from, when it knows.
    var context: ExternalMedia?
    var playing: Bool
    var positionMs: UInt64
    var shuffle: Bool
    var repeatMode: RepeatOption
    var device: ServiceDevice?
}

/// Why a call to a player the app provides failed: `reason` is shown to the person
/// (`ExternalPlayerError.Failed`).
struct AppPlayerError: Error, Equatable, LocalizedError {
    var reason: String

    var errorDescription: String? { reason }
}

/// A player the app provides to the core (`ExternalPlayer`), registered under a source id without
/// dots. The core calls it from a remote session's own thread, never the main thread, and each
/// call may block until the player answers (a few seconds at most). Never call back into the core
/// from inside a call. Throw `AppPlayerError` with a sentence the person can read.
protocol AppPlayer: AnyObject, Sendable {
    func devices() throws -> [ServiceDevice]
    /// Nil when nothing plays.
    func state() throws -> ExternalPlayerReport?
    /// Plays `tracks` from `start`, or the album or playlist `context` from its track `start`
    /// (then `tracks` is empty).
    func play(context: ExternalMedia?, tracks: [ExternalMedia], start: Int) throws
    func resume() throws
    func pause() throws
    func next() throws
    func previous() throws
    func seek(positionMs: UInt64) throws
    /// 0–100; a player without a volume throws.
    func setVolume(percent: UInt32) throws
    func setShuffle(_ on: Bool) throws
    func setRepeat(_ mode: RepeatOption) throws
    func transfer(device: String) throws
}

// MARK: - Snapshot, events, commands

/// Every slice at once (`Snapshot`).
struct CoreState: Equatable, Sendable {
    var playback: PlaybackState
    var queue: QueueState
    var nowPlaying: NowPlayingInfo?
    var lyrics: LyricsState?
    var theme: ThemeState?
    var libraryRevision: UInt64
    var scanning: Bool
    var settings: AppSettings
    var devices: DevicesState
    var sources: SourcesState
    var muted: Bool
    /// The remote session, if one runs.
    var remote: RemoteSession = .idle
    var aiLyrics: AiLyricsState = .idle
    var look: LookState = .luminous
    var pro: ProState = .inactive
    var update: UpdateState = .unsupported
    /// The sources' likes and playlists (ADR-0024).
    var sourceLibrary: SourceLibraryState = .empty
    /// Downloads (ADR-0025).
    var downloads: DownloadsState = .empty
    var aiSorting: AiSortingState = .empty
    /// Radio (v0.1.0, ADR-0035).
    var radio: RadioState = .off
    /// Looks being tried (ADR-0046).
    var trial: TrialState = .none
}

/// What the core reports (`Event`).
enum CoreEvent: Equatable, Sendable {
    case playback(PlaybackState)
    case queue(QueueState)
    case nowPlaying(NowPlayingInfo?)
    case lyrics(LyricsState)
    case theme(ThemeState)
    case scan(ScanState)
    case libraryChanged(revision: UInt64)
    case playlistCreated(request: CommandID, id: Int64)
    case settings(AppSettings)
    case devices(DevicesState)
    case sources(SourcesState)
    /// The remote session changed.
    case remote(RemoteSession)
    case signIn(SignInUpdate)
    case searchResults(SearchBatch)
    case browsePage(BrowseBatch)
    case buffering(uid: UInt64, buffering: Bool)
    case commandFailed(id: CommandID, message: String)
    case error(String)
    case aiLyrics(AiLyricsState)
    case look(LookState)
    case pro(ProState)
    case update(UpdateState)
    /// Answers to `.discover`, `.details` and `.comments`.
    case discover(DiscoverAnswer)
    case details(DetailsAnswer)
    case comments(CommentsAnswer)
    /// A source picture asked for with `sourceArtwork` is cached, or cannot be had.
    case artwork(ArtworkFetched)
    /// More of one kind of a source's search results (`SearchMore`).
    case searchPage(SearchPageBatch)
    case sourceLibrary(SourceLibraryState)
    /// More of a source's list (`SourceLibraryMore`).
    case sourceLibraryPage(SourceLibraryPageBatch)
    case downloads(DownloadsState)
    /// How a CSV playlist import goes, and how it ended.
    case playlistImport(PlaylistImportProgress)
    case forYou(ForYouState)
    case aiSorting(AiSortingState)
    /// The `Radio` slice changed (v0.1.0, ADR-0035).
    case radio(RadioState)
    /// A page's Refresh ended (v0.1.1, ADR-0044): `request` is its command; `error` says why a
    /// part of the page could not be reloaded (the page keeps what it showed).
    case refreshed(request: CommandID, error: String?)
    /// How a long list of a source's songs comes in (v0.1.1, ADR-0044; what it waits for, v0.1.2, ADR-0053).
    case collectionLoading(CollectionLoadingProgress)
    /// The `Trial` slice changed: looks being tried (ADR-0046).
    case trial(TrialState)
}

// MARK: - Trying looks (ADR-0046)

/// What a trial of looks changes (`TrialChange`), in the order the pages show them.
enum TrialChangeKind: String, CaseIterable, Hashable, Sendable {
    case theme, accent, transparency, glassStyle, panelMaterial, backdrop, fluidMotion
    case lyricsSize, lyricsAlign, translation, romanization, lyricsBar, lyricsGradual
    case lyricsFont, lyricsWeight, lyricsColour, wordByWord
    case navigation, homeLayout
    /// The appearance plugin's settings (Customize's page).
    case plugin
}

/// Looks being tried (`TrialSnapshot`): from Settings › Appearance or Customize's page, shown on
/// the whole app and saved only by Keep. While `active` the page shows the bar with Undo and Keep;
/// its controls show the tried values (the settings slice; `pluginSettingsJSON` for the plugin's
/// form). The core keeps it in memory only.
struct TrialState: Hashable, Sendable {
    var version: UInt64
    var active: Bool
    var changes: [TrialChangeKind]
    /// The appearance plugin whose settings are tried.
    var plugin: String?
    /// Those settings (JSON, defaults filled in).
    var pluginSettingsJSON: String?
    /// It tries a Pro look while Pro is off: Keep opens the Pro sheet.
    var needsPro: Bool
    /// Keep was chosen and waits for Pro: the core keeps the trial once Pro is active.
    var keeping: Bool

    static let none = TrialState(version: 0, active: false, changes: [], plugin: nil, pluginSettingsJSON: nil,
                                 needsPro: false, keeping: false)
}

// MARK: - Refresh and whole lists (v0.1.1, ADR-0044)

/// A page whose Refresh reloads what it shows (`RefreshPage`): the core asks the library and the
/// sources again, past its caches, and answers with the page's usual events, then `.refreshed`.
enum RefreshTarget: Hashable, Sendable {
    /// Home; with `forYou` (the phone layout, where Home shows For You) For You too.
    case home(forYou: Bool)
    /// For You: every shelf and Because You Played, however new.
    case forYou
    case songs
    /// The library's albums, then the sources' liked albums.
    case albums
    /// The library's artists, then the sources' followed artists.
    case artists
    /// Jellyfesh's playlists, then the sources' playlists.
    case playlists
    /// The hearts, then the sources' likes.
    case favourites
    case playlist(id: Int64)
    case album(id: Int64)
    case artist(id: Int64)
    /// Search results: every source asked afresh.
    case search(query: String, area: SearchArea)
    /// A source's Discover page (`library` for the library's), fetched afresh.
    case discover(source: String)
    /// A source's page: its top level (`node` nil) or an item it listed; its first page afresh.
    case source(plugin: String, node: String?, kind: ResultKind?)
}

/// How a long list of a source's songs comes in (`CollectionLoadingUpdate`): sent while more pages are to
/// come, and once more when the list is in or loading it stopped (`done`).
struct CollectionLoadingProgress: Hashable, Sendable {
    /// The command that loads the list.
    var request: CommandID
    /// Songs loaded so far.
    var loaded: UInt32
    /// How many items the list has, when the source says.
    var total: UInt32?
    /// The most songs it takes: 5,000 for a Shuffle, 10,000 for the others.
    var limit: UInt32
    var done: Bool
    /// The list has more than `limit` songs: its first `limit` are shuffled.
    var capped: Bool
    /// Why the list is not whole yet (ADR-0053); mostly nil.
    var notice: LoadingNotice? = nil
}

/// Why a source's list is not whole yet (`ListNotice`), with the source's name as the person knows it.
enum LoadingNotice: Hashable, Sendable {
    /// The service says that it is asked too often.
    case busy(service: String)
    /// The service cannot be reached.
    case unreachable(service: String)
    /// Something that waiting does not mend, in the source's own words.
    case failed(service: String, error: String)
}

// MARK: - Radio (v0.1.0, ADR-0035)

/// The `Radio` slice: songs like the person's liked songs, from the library and the sources, a few
/// queued at a time, until something else plays or Stop Radio. The core picks the songs.
struct RadioState: Hashable, Sendable {
    var version: UInt64
    /// Radio plays: the player and the queue say "Playing from Radio" and offer Stop Radio.
    var on: Bool
    /// The liked songs Radio can start from; with none, "Like a few songs, then start Radio."
    var seeds: UInt32
    /// Radio is finding the next songs (asking the sources).
    var finding: Bool

    static let off = RadioState(version: 0, on: false, seeds: 0, finding: false)
}

// MARK: - AI Sorting (ADR-0030)

/// What AI Sorting groups a playlist by (`GroupBy`).
enum SortingGroupBy: Hashable, Sendable, CaseIterable {
    case language, singer, style, mood
}

/// What grouping by one facet needs first (`AiSortingNeed`).
enum SortingNeed: Hashable, Sendable {
    case nothing
    case pro
    /// The on-device text model, downloaded once.
    case model(id: String, name: String, bytes: UInt64)
    case unavailable(reason: String)
}

/// Where a text model is (`TextModelStatus`).
enum TextModelProgress: Hashable, Sendable {
    case notDownloaded
    case downloading(fraction: Float)
    case ready
    case failed(String)
}

/// An on-device text model (`TextModelState`).
struct TextModelInfo: Identifiable, Hashable, Sendable {
    var id: String
    var name: String
    var bytes: UInt64
    var progress: TextModelProgress
    var facts = ModelFacts()
}

/// A song of a group (`GroupedSong`).
struct SortedSong: Hashable, Sendable {
    /// Its place in the playlist.
    var position: UInt32
    var track: TrackReference
    /// A Jellyfesh playlist's entry.
    var entry: Int64?
    /// The text model guessed its group (`GroupBasis::Model`).
    var guessed: Bool
}

/// A group (`SongGroup`): its key (a language code, a style, a mood, a singer), the name the plugin
/// gave it, and its songs.
struct SortedGroup: Identifiable, Hashable, Sendable {
    var key: String
    var name: String?
    var songs: [SortedSong]

    var id: String { key }
}

/// Where a grouping is (`GroupingState`).
enum GroupingPhase: Hashable, Sendable {
    case running(progress: Float)
    case done
    case failed(String)
    case cancelled
}

/// A playlist's grouping (`Grouping`); groups may arrive while it runs.
struct SongGrouping: Hashable, Sendable {
    var id: UInt64
    /// The playlist grouped; nil for a collection the app has no name for.
    var collection: CollectionReference?
    var by: SortingGroupBy
    var phase: GroupingPhase
    var canSortPlaylist: Bool
    var canMakePlaylists: Bool
    var groups: [SortedGroup]
}

/// The `AiSorting` slice.
struct AiSortingState: Hashable, Sendable {
    var version: UInt64
    /// The AI Sorting plugin is installed and on: Sort… is offered.
    var available: Bool
    var plugin: String?
    var engine: String?
    /// What each facet needs first.
    var needs: [SortingGroupBy: SortingNeed]
    var models: [TextModelInfo]
    var grouping: SongGrouping?

    static let empty = AiSortingState(version: 0, available: false, plugin: nil, engine: nil, needs: [:], models: [],
                                      grouping: nil)
}

/// A playlist made for one group (`GroupName`): the group's key and the playlist's name.
struct GroupPlaylistName: Hashable, Sendable {
    var group: String
    var name: String
}

/// How a CSV playlist import goes (`PlaylistImportUpdate`, ADR-0031): while it searches, "Finding
/// Songs… {done} of {total}" with Cancel; once finished, "{found} of {total} songs found" and the
/// songs not found.
struct PlaylistImportProgress: Identifiable, Hashable, Sendable {
    /// The `ImportPlaylist` command's id.
    var request: CommandID
    /// The new playlist's name: the file's.
    var name: String
    var total: UInt32
    var done: UInt32
    var found: UInt32
    var searching: Bool
    var finished: Bool
    /// The playlist made, once finished; nil when no song was found.
    var playlist: Int64?
    /// Once finished: the songs not found, in the file's order.
    var missing: [MissingImportSong]

    var id: CommandID { request }
}

/// A song a CSV import did not find, as the file names it (`MissingSong`).
struct MissingImportSong: Hashable, Sendable {
    var title: String
    var artist: String?
}

/// The `ForYou` slice (ADR-0031): each ready source's recommendations, then Because You Played.
struct ForYouState: Hashable, Sendable {
    var version: UInt64
    var sources: [ForYouSourceShelf]
    var because: [BecauseYouPlayedShelf]
    /// Being made (with no shelves yet: placeholder shelves).
    var becauseLoading: Bool
    var becauseRefreshedAtMs: Int64?

    static let empty = ForYouState(version: 0, sources: [], because: [], becauseLoading: false,
                                   becauseRefreshedAtMs: nil)
}

/// A source's shelf on For You (`ForYouSource`): its recommendations, titled with its name.
struct ForYouSourceShelf: Identifiable, Hashable, Sendable {
    var plugin: String
    var name: String
    var attribution: String?
    var items: [SourceResult]
    /// When they were loaded, in ms since the Unix epoch ("Updated {time} ago").
    var refreshedAtMs: Int64?
    var loading: Bool
    /// Why the last load failed, with Try Again.
    var error: String?

    var id: String { plugin }
}

/// A "Because You Played {artist}" shelf (`BecauseYouPlayed`).
struct BecauseYouPlayedShelf: Identifiable, Hashable, Sendable {
    var artist: String
    var items: [SourceResult]

    var id: String { artist }
}

/// What a view can ask the core to do (`Command`). Failures come back as `.commandFailed`.
enum CoreCommand: Equatable, Sendable {
    // Transport
    case play, pause, togglePlayPause, stop, next, previous
    case seek(positionMs: UInt64)
    case setVolume(Float)
    case setMuted(Bool)
    // Queue
    case playTracks([TrackReference], start: UInt32)
    case playCollection(CollectionReference, start: UInt32, shuffle: Bool)
    case enqueue([TrackReference], playNext: Bool)
    case enqueueCollection(CollectionReference, playNext: Bool)
    case removeFromQueue(uid: UInt64)
    case moveInQueue(uid: UInt64, to: UInt32)
    case jumpTo(uid: UInt64)
    case clearQueue
    case setShuffle(Bool)
    case setRepeat(RepeatOption)
    // Settings and output
    case setSettings(AppSettings)
    /// The password of the Proxy setting's name, for the address it has then; blank forgets it. It goes to
    /// the keychain, never into the settings.
    case setProxyPassword(String)
    case setEq(EqualizerConfig)
    case setReplayGain(ReplayGainOption, preampDb: Float)
    case setCrossfade(CrossfadeConfig)
    case setOutputDevice(String?)
    case refreshDevices
    // Library
    case addRoot(path: String)
    case removeRoot(path: String)
    case rescan
    case createPlaylist(name: String, tracks: [TrackReference])
    case renamePlaylist(id: Int64, name: String)
    case deletePlaylist(id: Int64)
    case addToPlaylist(id: Int64, tracks: [TrackReference])
    /// Add to Playlist… for a whole collection: the core reads its songs (a source's album or
    /// playlist through its plugin, every page) and appends the playable ones.
    case addCollectionToPlaylist(id: Int64, collection: CollectionReference)
    case removeFromPlaylist(id: Int64, entries: [Int64])
    case movePlaylistEntry(id: Int64, entry: Int64, to: UInt32)
    case importPlaylist(path: String)
    /// Stops a CSV import's search (`request`: its `importPlaylist` command's id); the songs found
    /// so far make the playlist.
    case cancelPlaylistImport(request: CommandID)
    case setFavorite(TrackReference, favorite: Bool)
    // Sources
    case installPlugin(path: String)
    case uninstallPlugin(id: String)
    case setPluginEnabled(id: String, enabled: Bool)
    case setPluginSettings(id: String, json: String)
    /// Allow Unofficial Plugins, its one warning accepted (now or before): every community plugin
    /// turns on with it (ADR-0033). Off is `setSettings` with it off.
    case allowCommunityPlugins
    case beginLogin(plugin: String, method: SignInMethod)
    /// Sets the service's server address (nil when it needs none), turns its plugin on and signs
    /// in as `.beginLogin` does; the steps arrive for the preset's plugin.
    case connectSource(preset: String, address: String?, method: SignInMethod)
    case submitLogin(plugin: String, flow: UInt64, fields: [String: String])
    case cancelLogin(plugin: String, flow: UInt64)
    case logout(plugin: String)
    /// Starts a sign-in that adds an account to a source (ADR-0029 §1): its steps arrive as for
    /// `.beginLogin`; once they are done, the new account is the active one.
    case addAccount(plugin: String, method: SignInMethod)
    /// Makes another of a source's accounts the active one; its lists show, then refresh.
    case switchAccount(plugin: String, account: String)
    /// Signs out of one of a source's accounts; the next one becomes active.
    case signOutAccount(plugin: String, account: String)
    case search(query: String, area: SearchArea)
    case browse(plugin: String, node: String?, page: UInt32)
    /// What the transport commands cannot say to a remote session (they reach it by themselves).
    case remote(RemoteRequest)
    /// Restores a plugin's settings to its schema's defaults (Reset to Defaults).
    case resetPluginSettings(plugin: String)
    // AI Lyrics
    case makeLyrics(SongReference)
    case cancelLyrics(job: UInt64)
    case deleteMadeLyrics(SongReference)
    case allowAudioUpload(plugin: String, origin: String)
    case revokeAudioUpload(plugin: String, origin: String)
    /// On-Device Models: lyrics are made with this model from now on. One that is not here is
    /// downloaded first (ask first), and the one in use is used until it is.
    case chooseSpeechModel(id: String)
    case downloadSpeechModel(id: String)
    case cancelSpeechModelDownload(id: String)
    case deleteSpeechModel(id: String)
    // Pro and updates
    /// Enter Code: the core reads the list and keeps the code when it is listed.
    case enterCode(code: String)
    case removeCode
    /// Check Again.
    case checkCode
    /// Sign In This Device (ADR-0054): with the code kept on this Mac; a refusal is `ProSignInInfo.refusal`.
    case signInDevice
    /// Not Now: the offer to sign this Mac in was seen, and isn't shown by itself again.
    case putOffSignIn
    // Jellyfesh Pro accounts (ADR-0057; docs/accounts.md): a refusal is `ProState.accountRefusal`
    /// Sign In… was opened: the core finds the Pro server and asks it who makes accounts (`ProState.signUp`).
    /// Nothing about the person is sent.
    case lookForAccounts
    /// Sign In. `insteadOf` is a device of `ProState.accountDevices` to sign out first, after `.limit`.
    case signInAccount(name: String, password: String, insteadOf: String?)
    /// Make an Account, and sign this Mac in to it, with the code that was typed or the one kept here. After
    /// `.limit` the account was made all the same: `signInAccount` with `insteadOf` goes on.
    case makeAccount(name: String, password: String, code: String?)
    /// Sign Out: this Mac leaves its Jellyfesh Pro account, at once and offline too (`signOutAccount` is for a
    /// source's accounts).
    case leaveAccount
    /// Change Password…; the account's other devices stay signed in.
    case changeAccountPassword(current: String, new: String)
    /// Loads `ProState.accountDevices`.
    case loadAccountDevices
    /// Signs another device out of the account (its `AccountDeviceInfo.id`), or all others (nil).
    case signOutAccountDevices(device: String?)
    /// Delete Account…: the account, its devices and its history, at once.
    case deleteAccount(password: String)
    /// `ProState.accountRefusal` was read, or its sheet closed.
    case forgetAccountRefusal
    case checkForUpdates
    // Discover, details, comments
    case discover(source: String)
    case details(ItemReference)
    /// `page` nil is the first page, else the previous page's `next`.
    case comments(ItemReference, page: String?)
    // v0.0.8: the network, search by source, the sources' likes and playlists, downloads
    /// Online, and metered (Auto quality and downloads follow it); at start and on every change.
    case setNetworkState(online: Bool, metered: Bool)
    /// Show More: more of one kind of a source's results for the newest search.
    case searchMore(plugin: String, kind: ResultKind, cursor: String)
    /// Reloads a source's likes and playlists (nil: every source's).
    case refreshSourceLibrary(plugin: String?)
    /// Loads For You: with nil, what is stale (as the page appears); with a source, its shelf now
    /// (Try Again).
    case refreshForYou(plugin: String?)
    /// Start Radio (v0.1.0, ADR-0035): the queue becomes one of the liked songs, and songs like
    /// them follow a few at a time. Fails without liked songs ("Like a few songs, then start Radio.").
    case startRadio
    /// Stop Radio: the songs Radio queued after the one playing go; the one playing plays on.
    case stopRadio
    // AI Sorting (ADR-0030)
    case groupSongs(CollectionReference, by: SortingGroupBy)
    case cancelGrouping
    case sortPlaylistByGroups(id: Int64)
    case makeGroupPlaylists([GroupPlaylistName])
    /// The same for the text model songs are sorted with.
    case chooseTextModel(id: String)
    case downloadTextModel(id: String)
    case cancelTextModelDownload(id: String)
    case deleteTextModel(id: String)
    case clearSortingResults
    case sourceLibraryMore(plugin: String, part: SourceListPart, cursor: String)
    /// Save as Playlist…: a Jellyfesh playlist of a source playlist's songs.
    case savePlaylistCopy(plugin: String, id: String, name: String)
    /// Download, with the Download sheet's choices, or nil for Settings › Downloads (ADR-0041).
    case download(DownloadRequest, choices: DownloadChoiceSet? = nil)
    case cancelDownload(id: UInt64)
    case retryDownload(id: UInt64)
    /// Remove Download… (asked first).
    case removeDownload(id: UInt64)
    /// Remove All Downloads… (asked first).
    case removeAllDownloads
    // Refresh and whole lists (v0.1.1, ADR-0044)
    /// A page's Refresh: it ends with `.refreshed` carrying this command's id.
    case refresh(RefreshTarget)
    /// Cancel on a Shuffle's "Loading Songs…" (`request`: its `playCollection`): the queue stays.
    case cancelCollectionLoading(request: CommandID)
    // Trying looks (ADR-0046)
    /// Tries the looks of a modified copy of the settings (Settings › Appearance): the whole app
    /// shows them, nothing is saved; its other fields are ignored.
    case trySettings(AppSettings)
    /// Tries an appearance plugin's settings (Customize): its look shows, Pro or not.
    case tryPluginSettings(id: String, json: String)
    /// Keep: saves the trial; one with a Pro look while Pro is off waits for Pro.
    case keepTrial
    /// Undo: the saved looks again. Sent when the page is left without Keep.
    case undoTrial
}
