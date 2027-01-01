// The invented library of the screenshots (ScreenshotTests.swift) and what each state they show needs
// of it: a song at one position, its lyrics with and without word times, a search's results.

import AppKit
import XCTest
@testable import Jellyfesh

/// The invented library the screenshots show: names, covers (gradients drawn here), lyrics and a
/// backdrop and Blurred Cover made from the cover's colours in place of the core's bake.
@MainActor
final class SampleLibrary {
    struct Album {
        var id: Int64
        var title: String
        var artist: String
        var year: Int32
        var from: (CGFloat, CGFloat, CGFloat)
        var to: (CGFloat, CGFloat, CGFloat)
        var tracks: [String]
    }

    static let albums: [Album] = [
        Album(id: 1, title: "Slow Tide", artist: "Glass Harbour", year: 2025, from: (38, 132, 160), to: (22, 40, 92),
              tracks: ["Morning Harbour", "Rope and Mast", "Lanterns", "Still Water"]),
        Album(id: 2, title: "Paper Lanterns", artist: "Tidal Choir", year: 2024, from: (236, 132, 104),
              to: (104, 60, 152), tracks: ["Night Ferry", "海の灯", "Salt Road"]),
        Album(id: 3, title: "Harbour Lights", artist: "Glass Harbour", year: 2023, from: (120, 190, 140),
              to: (24, 70, 80), tracks: ["Every Rope and Mast", "Low Water"]),
        Album(id: 4, title: "Weathervane", artist: "Tidal Choir", year: 2022, from: (230, 200, 120),
              to: (150, 70, 60), tracks: ["North Quay", "Gull Circles"]),
        Album(id: 5, title: "Blue Hours", artist: "Glass Harbour", year: 2021, from: (110, 140, 230),
              to: (40, 30, 110), tracks: ["Sounding", "Abyssal Plain"]),
        Album(id: 6, title: "Cedar and Salt", artist: "Tidal Choir", year: 2020, from: (200, 120, 170),
              to: (60, 40, 90), tracks: ["Paper Boats", "Lighthouse Keeper"]),
    ]

    /// Timed line by line.
    static let lyrics = [
        "Morning folds the harbour into light",
        "Every rope and mast remembers night",
        "Slow tide, carry me",
        "Lanterns drift where the water ends",
        "Gulls write circles over the pier",
        "Hold the evening a little longer",
        "Slow tide, carry me home",
        "The ferry hums its one low note",
    ]

    let albumSummaries: [AlbumSummary]
    let songs: [Song]
    private let covers: [Int64: String]
    private let backdrops: (light: String, dark: String, blurredLight: String, blurredDark: String)

    init(media: URL) throws {
        try FileManager.default.createDirectory(at: media, withIntermediateDirectories: true)
        var covers: [Int64: String] = [:]
        var summaries: [AlbumSummary] = []
        var songs: [Song] = []
        var nextSong: Int64 = 1
        for album in Self.albums {
            let cover = media.appendingPathComponent("cover-\(album.id).png")
            try WindowPicture.png(Self.gradient(size: 600, from: album.from, to: album.to, disc: true)).write(to: cover)
            covers[album.id] = cover.path
            summaries.append(AlbumSummary(id: album.id, title: album.title, albumArtist: album.artist, year: album.year,
                                          trackCount: UInt32(album.tracks.count), artworkHash: "cover-\(album.id)"))
            for (index, title) in album.tracks.enumerated() {
                songs.append(Song(id: nextSong, path: "/Music/\(album.artist)/\(album.title)/\(index + 1) \(title).flac",
                                  title: title, artist: album.artist, album: album.title, albumArtist: album.artist,
                                  albumID: album.id, trackNumber: UInt32(index + 1), year: album.year,
                                  durationMs: UInt64(180_000 + 17_000 * index), sampleRate: 44_100, channels: 2,
                                  bitDepth: 16, codec: "FLAC", artworkHash: "cover-\(album.id)"))
                nextSong += 1
            }
        }
        // In place of the core's bake (docs/design-tokens.md): the first cover's colours, toned into
        // the light and dark bands, without detail.
        let first = Self.albums[0]
        func toned(_ c: (CGFloat, CGFloat, CGFloat), toward t: CGFloat, amount: CGFloat) -> (CGFloat, CGFloat, CGFloat) {
            (c.0 + (t - c.0) * amount, c.1 + (t - c.1) * amount, c.2 + (t - c.2) * amount)
        }
        let paths = ["backdrop-light", "backdrop-dark", "blurred-light", "blurred-dark"].map {
            media.appendingPathComponent("\($0).png")
        }
        try WindowPicture.png(Self.gradient(size: 256, from: toned(first.from, toward: 240, amount: 0.78),
                                            to: toned(first.to, toward: 232, amount: 0.72), disc: false)).write(to: paths[0])
        try WindowPicture.png(Self.gradient(size: 256, from: toned(first.from, toward: 14, amount: 0.62),
                                            to: toned(first.to, toward: 10, amount: 0.5), disc: false)).write(to: paths[1])
        try WindowPicture.png(Self.gradient(size: 96, from: toned(first.from, toward: 245, amount: 0.55),
                                            to: toned(first.to, toward: 235, amount: 0.5), disc: true)).write(to: paths[2])
        try WindowPicture.png(Self.gradient(size: 96, from: toned(first.from, toward: 12, amount: 0.45),
                                            to: toned(first.to, toward: 8, amount: 0.35), disc: true)).write(to: paths[3])
        backdrops = (paths[0].path, paths[1].path, paths[2].path, paths[3].path)
        self.covers = covers
        albumSummaries = summaries
        self.songs = songs
    }

    /// The song on Now Playing: the first album's first song, a minute in, playing.
    private var current: Song { songs[0] }
    private let uid: UInt64 = 7

    func client(backdrop: BackdropOption) -> FakeCoreClient {
        let client = FakeCoreClient()
        client.state = state(backdrop: backdrop)
        client.albumsResult = albumSummaries
        client.artistsResult = [
            ArtistSummary(id: 1, name: "Glass Harbour", trackCount: UInt32(songs.filter { $0.artist == "Glass Harbour" }.count)),
            ArtistSummary(id: 2, name: "Tidal Choir", trackCount: UInt32(songs.filter { $0.artist == "Tidal Choir" }.count)),
        ]
        client.songsResult = songs
        client.songsByID = Dictionary(uniqueKeysWithValues: songs.map { ($0.id, $0) })
        client.favoriteSet = [songs[0].reference, songs[5].reference]
        client.rootsResult = ["/Music"]
        client.statsResult = LibraryStatistics(roots: 1, tracks: UInt64(songs.count), albums: UInt64(albumSummaries.count),
                                               artists: 2, artwork: UInt64(albumSummaries.count),
                                               totalDurationMs: songs.reduce(0) { $0 + ($1.durationMs ?? 0) },
                                               totalBytes: 412_000_000)
        client.keySettingsResult = CustomizeSample.rows()
        client.playlistsResult = [
            PlaylistInfo(id: 1, name: "Evening Walk", entryCount: 3, durationMs: 624_000, updatedAtMs: 1_764_000_000_000,
                         artworkHash: "cover-2"),
            PlaylistInfo(id: 2, name: "Harbour Mornings", entryCount: 2, durationMs: 401_000,
                         updatedAtMs: 1_763_000_000_000, artworkHash: "cover-1"),
        ]
        client.thumbnailPaths = Dictionary(uniqueKeysWithValues: covers.map { ("cover-\($0.key)", $0.value) })
        let rows = songs.prefix(6).map { song in
            SongRow(track: song.reference, title: song.title, artist: song.artist, album: song.album,
                    durationMs: song.durationMs, artworkHash: song.artworkHash,
                    favorite: client.favoriteSet.contains(song.reference), missing: false)
        }
        client.recentlyPlayedResult = Array(rows)
        client.mostPlayedResult = Array(rows.reversed())
        client.playlistEntriesResult = [1: rows.prefix(4).enumerated().map { index, row in
            PlaylistRow(entryID: Int64(index + 1), position: UInt32(index), row: row)
        }]
        client.favoritesResult = rows.filter(\.favorite)
        client.queueWindowResult = upNext
        return client
    }

    /// The Now Playing Backdrop setting, as the core would report it.
    func use(backdrop: BackdropOption, in model: AppModel) {
        model.handle([.settings(settings(backdrop: backdrop))])
    }

    /// Settings as the core would report them, with a change.
    func settings(_ change: (inout AppSettings) -> Void) -> CoreEvent {
        var settings = settings(backdrop: .artwork)
        change(&settings)
        return .settings(settings)
    }

    /// A look as the core would report it, with a change.
    func look(_ change: (inout LookState) -> Void) -> CoreEvent {
        var look = LookState.luminous
        look.version = 1
        look.shortcuts = MacKeys.own
        change(&look)
        return .look(look)
    }

    // MARK: Lyrics

    /// The words of a line sung one after another between two times.
    private static func sung(_ text: String, from start: UInt32, to end: UInt32, joined: Bool = false,
                             id: UInt32) -> LyricsLine {
        let words = joined ? text.map(String.init) : text.split(separator: " ").map(String.init)
        return Fixture.line(text, start, end,
                            words: Fixture.words(words, from: start, each: (end - start) / UInt32(max(words.count, 1)),
                                                 joined: joined),
                            id: id)
    }

    /// Lyrics sung word by word: a line long enough to wrap at 5 s, a pause of a second and a half after
    /// it (it stays the current line), and a marked pause from 12 s to 18 s, where the dots stand. Each
    /// line has a translation.
    static let sungLyrics: TimedLyrics = {
        let words: [(String, UInt32, UInt32)] = [
            ("Morning folds the harbour into light", 1_000, 4_600),
            ("Every rope and mast along the quay remembers what the night had to say", 5_000, 8_600),
            ("Slow tide, carry me", 10_100, 12_000),
            ("", 12_000, 18_000),
            ("Lanterns drift where the water ends", 18_000, 21_000),
            ("Gulls write circles over the pier", 21_000, 24_000),
            ("Hold the evening a little longer", 24_000, 27_000),
            ("Slow tide, carry me home", 27_000, 30_000),
        ]
        let lines = words.enumerated().map { index, line in
            line.0.isEmpty ? Fixture.line("", line.1, line.2, id: UInt32(index))
                : sung(line.0, from: line.1, to: line.2, id: UInt32(index))
        }
        let translation = ["清晨把港湾折进光里", "码头上的每根绳索和桅杆都记得夜晚说过的话", "缓缓的潮水，载我走", "",
                           "灯笼漂向水的尽头", "海鸥在栈桥上空写下圆圈", "让傍晚再停留片刻", "缓缓的潮水，载我回家"]
        let track = LyricsAuxTrack(kind: .translation, language: "zh-Hans",
                                   lines: Dictionary(uniqueKeysWithValues: translation.enumerated()
                                       .filter { !$0.element.isEmpty }.map { (UInt32($0.offset), $0.element) }))
        return TimedLyrics(lines, tracks: [track], endMs: 180_000)
    }()

    /// Japanese lyrics sung a letter at a time, each line with how it reads.
    static let sungInJapanese: TimedLyrics = {
        let words: [(String, String, UInt32, UInt32)] = [
            ("港に朝がおりてくる", "minato ni asa ga orite kuru", 1_000, 4_600),
            ("静かな波が遠い船の灯りをゆっくりと岸まで運んでくる", "shizuka na nami ga tōi fune no akari o yukkuri to kishi made hakonde kuru",
             5_000, 9_000),
            ("海の灯がゆれている", "umi no hi ga yurete iru", 9_400, 12_000),
            ("塩の道をあるいていく", "shio no michi o aruite iku", 12_400, 15_000),
        ]
        let lines = words.enumerated().map { index, line in
            sung(line.0, from: line.2, to: line.3, joined: true, id: UInt32(index))
        }
        let track = LyricsAuxTrack(kind: .romanization, language: "ja-Latn",
                                   lines: Dictionary(uniqueKeysWithValues: words.enumerated().map { (UInt32($0.offset), $0.element.1) }))
        return TimedLyrics(lines, language: "ja", tracks: [track], endMs: 180_000)
    }()

    /// The sample song with these lyrics, standing at a moment of them.
    func playing(_ lyrics: TimedLyrics, atMs: Int64) -> [CoreEvent] {
        var playback = state(backdrop: .artwork).playback
        // It stands still by its anchor, so the picture shows this moment whatever the clock.
        playback.anchor.positionUs = atMs * 1_000
        playback.anchor.rate = 0
        playback.anchor.trackGeneration += UInt64(atMs)
        playback.version += UInt64(atMs)
        return [.playback(playback),
                .lyrics(LyricsState(uid: uid, document: lyrics.document, timeline: lyrics.timeline,
                                    origin: .sidecar(path: "/Music/sample.lrc")))]
    }

    // MARK: Search

    /// What the library answers a search with: the songs, albums and artists named like it.
    func results(of query: String, request: CommandID) -> [CoreEvent] {
        let found = songs.filter { "\($0.title) \($0.album ?? "")".localizedCaseInsensitiveContains(query) }.map { song in
            SourceResult(source: SearchStore.library, kind: .track, itemID: "\(song.id)", title: song.title,
                         subtitle: song.artist, album: song.album, durationMs: song.durationMs, artwork: nil,
                         playable: true, unplayableReason: nil, track: song.reference, alsoIn: [],
                         artworkHash: song.artworkHash)
        }
        let albums = albumSummaries.filter { $0.title.localizedCaseInsensitiveContains(query) }.map { album in
            SourceResult(source: SearchStore.library, kind: .album, itemID: "\(album.id)", title: album.title,
                         subtitle: album.albumArtist, album: nil, durationMs: nil, artwork: nil, playable: true,
                         unplayableReason: nil, track: nil, alsoIn: [], artworkHash: album.artworkHash)
        }
        return [.searchResults(SearchBatch(request: request, query: query, source: SearchStore.library,
                                           items: found + albums, error: nil, done: true))]
    }

    /// The sample song's slices, for a model that already runs (the test host's own).
    func events(backdrop: BackdropOption) -> [CoreEvent] {
        let state = state(backdrop: backdrop)
        var events: [CoreEvent] = [.queue(state.queue), .playback(state.playback), .nowPlaying(state.nowPlaying)]
        if let lyrics = state.lyrics { events.append(.lyrics(lyrics)) }
        if let theme = state.theme { events.append(.theme(theme)) }
        return events
    }

    /// The next song of the queue, from another album.
    func nextSong() -> [CoreEvent] {
        let song = songs[5]
        let state = state(backdrop: .artwork)
        var queue = state.queue
        queue.version = 2
        queue.position = 1
        queue.current = QueueEntry(uid: uid + 40, track: song.reference)
        var info = state.nowPlaying
        info?.uid = uid + 40
        info?.track = song.reference
        info?.title = song.title
        info?.artist = song.artist
        info?.album = song.album
        info?.artwork = covers[song.albumID ?? 2].map { ArtworkLocation.file(path: $0) }
        return [.queue(queue), .nowPlaying(info)]
    }

    /// The song playing with a title and names long enough for two lines each (invented).
    var longNamesNowPlaying: NowPlayingInfo? {
        var info = state(backdrop: .artwork).nowPlaying
        info?.title = "Every Rope and Mast Remembers the Night the Harbour Lights Went Out"
        info?.artist = "Glass Harbour with the Tidal Choir and the Weathervane Strings"
        info?.album = "Slow Tide (Extended Harbour Edition, Remastered)"
        return info
    }

    private var upNext: [QueueEntry] {
        songs.dropFirst().prefix(8).enumerated().map { QueueEntry(uid: uid + 1 + UInt64($0.offset), track: $0.element.reference) }
    }

    private func settings(backdrop: BackdropOption) -> AppSettings {
        var settings = AppSettings.defaults
        settings.nowPlayingBackground = backdrop
        settings.welcomeSeen = true
        settings.pluginGuideSeen = true
        return settings
    }

    private func state(backdrop: BackdropOption) -> CoreState {
        let song = current
        var state = CoreState.offline
        let entry = QueueEntry(uid: uid, track: song.reference)
        state.queue = QueueState(version: 1, length: UInt32(1 + upNext.count), position: 0, current: entry, shuffle: false,
                                 repeatMode: .all, upNext: upNext)
        state.nowPlaying = NowPlayingInfo(
            uid: uid, track: song.reference, path: song.path, title: song.title, artist: song.artist, album: song.album,
            durationMs: song.durationMs, artwork: covers[song.albumID ?? 1].map { ArtworkLocation.file(path: $0) },
            format: StreamFormat(codec: "FLAC", sampleRate: 44_100, channels: 2,
                                 durationUs: Int64(song.durationMs ?? 0) * 1_000, gapless: true, bitsPerSample: 16),
            quality: AudioQuality(codec: "FLAC", sampleRateHz: 44_100, bitDepth: 16, channels: 2, lossless: true,
                                  label: .lossless),
            qualityNote: .filesPlayAsTheyAre
        )
        state.playback = PlaybackState(
            version: 1, status: .playing,
            anchor: Anchor(trackGeneration: 1, positionUs: 9_400_000, anchorMonoNs: 10_000_000_000, rate: 1,
                           durationUs: Int64(song.durationMs ?? 0) * 1_000),
            volume: 0.7, eq: EqualizerConfig(enabled: false, preampDb: 0, bands: []), replayGain: .off, preampDb: 0
        )
        let starts: [UInt32] = Self.lyrics.indices.map { UInt32($0) * 3_200 + 400 }
        let lines = Self.lyrics.enumerated().map { index, text in
            Fixture.line(text, starts[index], index + 1 < starts.count ? starts[index + 1] : nil, id: UInt32(index))
        }
        let lyrics = TimedLyrics(lines, endMs: song.durationMs.map { UInt32($0) })
        state.lyrics = LyricsState(uid: uid, document: lyrics.document, timeline: lyrics.timeline,
                                   origin: .sidecar(path: "/Music/sample.lrc"))
        state.theme = ThemeState(
            uid: uid, hue: FallbackTheme.hue, fromArtwork: false,
            light: ThemePalette(hue: FallbackTheme.hue, colors: FallbackTheme.light),
            dark: ThemePalette(hue: FallbackTheme.hue, colors: FallbackTheme.dark),
            backdropLight: backdrops.light, backdropDark: backdrops.dark,
            blurredCoverLight: backdrops.blurredLight, blurredCoverDark: backdrops.blurredDark
        )
        state.settings = settings(backdrop: backdrop)
        state.libraryRevision = 1
        return state
    }

    /// A square diagonal gradient between two colours (0–255), with a soft light disc when `disc`.
    static func gradient(size: Int, from: (CGFloat, CGFloat, CGFloat), to: (CGFloat, CGFloat, CGFloat),
                         disc: Bool) throws -> CGImage {
        let space = CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB()
        guard let context = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                                      space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw CocoaError(.fileWriteUnknown)
        }
        func color(_ c: (CGFloat, CGFloat, CGFloat), alpha: CGFloat = 1) -> CGColor {
            CGColor(colorSpace: space, components: [c.0 / 255, c.1 / 255, c.2 / 255, alpha]) ?? CGColor(gray: 0.5, alpha: 1)
        }
        let side = CGFloat(size)
        if let gradient = CGGradient(colorsSpace: space, colors: [color(from), color(to)] as CFArray, locations: [0, 1]) {
            context.drawLinearGradient(gradient, start: CGPoint(x: 0, y: side), end: CGPoint(x: side, y: 0), options: [])
        }
        if disc, let glow = CGGradient(colorsSpace: space,
                                       colors: [color((255, 255, 255), alpha: 0.35), color((255, 255, 255), alpha: 0)] as CFArray,
                                       locations: [0, 1]) {
            let center = CGPoint(x: side * 0.62, y: side * 0.62)
            context.drawRadialGradient(glow, startCenter: center, startRadius: 0, endCenter: center,
                                       endRadius: side * 0.3, options: [])
        }
        guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
        return image
    }
}
