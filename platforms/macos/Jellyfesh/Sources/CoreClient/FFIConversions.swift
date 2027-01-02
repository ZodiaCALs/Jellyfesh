// Generated JellyfeshFFI types to the app's types and back. Every generated name the app depends
// on appears in this folder; when the first build after a UniFFI change reports a renamed case or
// field, the fix belongs here (docs/macos.md lists the names assumed).

import JellyfeshFFI

// MARK: - References

extension TrackReference {
    init(_ ref: TrackRef) {
        switch ref {
        case .library(let id): self = .library(id: id)
        case .file(let path): self = .file(path: path)
        case .source(let track): self = .source(SourceSong(track))
        }
    }

    var ffi: TrackRef {
        switch self {
        case .library(let id): return .library(id: id)
        case .file(let path): return .file(path: path)
        case .source(let song): return .source(track: song.ffi)
        }
    }
}

extension SourceSong {
    init(_ track: SourceTrack) {
        self.init(plugin: track.plugin, id: track.id, title: track.title, artist: track.artist,
                  album: track.album, durationMs: track.durationMs, artworkURL: track.artworkUrl,
                  isrc: track.isrc, artistID: track.artistId, albumID: track.albumId)
    }

    var ffi: SourceTrack {
        SourceTrack(plugin: plugin, id: id, title: title, artist: artist, album: album,
                    durationMs: durationMs, artworkUrl: artworkURL, isrc: isrc, artistId: artistID, albumId: albumID)
    }
}

extension CollectionReference {
    var ffi: JellyfeshFFI.Collection {
        switch self {
        case .album(let id): return .album(id: id)
        case .artist(let id): return .artist(id: id)
        case .playlist(let id): return .playlist(id: id)
        case .favorites: return .favorites
        case .songs(let sort, let descending): return .songs(sort: sort.ffi, descending: descending)
        case .tracks(let tracks): return .tracks(tracks: tracks.map(\.ffi))
        case .source(let plugin, let id, let kind): return .source(plugin: plugin, id: id, itemKind: kind.ffi)
        case .likedSongs(let plugin): return .likedSongs(plugin: plugin)
        }
    }
}

extension RefreshTarget {
    var ffi: RefreshPage {
        switch self {
        case .home(let forYou): return .home(forYou: forYou)
        case .forYou: return .forYou
        case .songs: return .songs
        case .albums: return .albums
        case .artists: return .artists
        case .playlists: return .playlists
        case .favourites: return .favourites
        case .playlist(let id): return .playlist(id: id)
        case .album(let id): return .album(id: id)
        case .artist(let id): return .artist(id: id)
        case .search(let query, let area): return .search(query: query, scope: area.ffi)
        case .discover(let source): return .discover(source: source)
        case .source(let plugin, let node, let kind): return .source(plugin: plugin, node: node, itemKind: kind?.ffi)
        }
    }
}

extension CollectionLoadingProgress {
    init(_ u: CollectionLoadingUpdate) {
        self.init(request: u.request, loaded: u.loaded, total: u.total, limit: u.limit, done: u.done,
                  capped: u.capped, notice: u.notice.map { LoadingNotice($0) })
    }
}

extension LoadingNotice {
    init(_ notice: ListNotice) {
        switch notice {
        case .busy(let service): self = .busy(service: service)
        case .unreachable(let service): self = .unreachable(service: service)
        case .failed(let service, let error): self = .failed(service: service, error: error)
        }
    }
}

extension SongReference {
    var ffi: SongRef {
        switch self {
        case .current: return .current
        case .library(let id): return .library(id: id)
        }
    }
}

extension ItemReference {
    init(_ ref: ItemRef) {
        switch ref {
        case .track(let id): self = .track(id: id)
        case .album(let id): self = .album(id: id)
        case .artist(let id): self = .artist(id: id)
        case .file(let path): self = .file(path: path)
        case .source(let plugin, let itemKind, let id): self = .source(plugin: plugin, kind: ResultKind(itemKind), id: id)
        }
    }

    var ffi: ItemRef {
        switch self {
        case .track(let id): return .track(id: id)
        case .album(let id): return .album(id: id)
        case .artist(let id): return .artist(id: id)
        case .file(let path): return .file(path: path)
        case .source(let plugin, let kind, let id): return .source(plugin: plugin, itemKind: kind.ffi, id: id)
        }
    }
}

extension ArtworkLocation {
    init(_ ref: ArtworkRef) {
        switch ref {
        case .file(let path): self = .file(path: path)
        case .url(let url): self = .url(url)
        }
    }
}

// MARK: - Library

extension Song {
    init(_ t: Track) {
        self.init(id: t.id, path: t.path, title: t.title, artist: t.artist, album: t.album,
                  albumArtist: t.albumArtist, albumID: t.albumId, trackNumber: t.trackNo,
                  discNumber: t.discNo, year: t.year, genre: t.genre, durationMs: t.durationMs,
                  sampleRate: t.sampleRate, channels: t.channels, bitDepth: t.bitDepth, codec: t.codec,
                  isrc: t.isrc, artworkHash: t.artworkHash)
    }
}

extension AlbumSummary {
    init(_ a: Album) {
        self.init(id: a.id, title: a.title, albumArtist: a.albumArtist, year: a.year,
                  trackCount: a.trackCount, artworkHash: a.artworkHash)
    }
}

extension ArtistSummary {
    init(_ a: Artist) {
        self.init(id: a.id, name: a.name, trackCount: a.trackCount)
    }
}

extension SongRow {
    init(_ r: TrackRow) {
        self.init(track: TrackReference(r.track), title: r.title, artist: r.artist, album: r.album,
                  durationMs: r.durationMs, artwork: r.artwork.map(ArtworkLocation.init),
                  artworkHash: r.artworkHash, favorite: r.favorite, missing: r.missing, downloaded: r.downloaded,
                  artistID: r.artistId, albumID: r.albumId, link: r.link)
    }
}

extension PlaylistInfo {
    init(_ p: PlaylistSummary) {
        self.init(id: p.id, name: p.name, entryCount: p.entryCount, durationMs: p.durationMs,
                  updatedAtMs: p.updatedAtMs, artworkHash: p.artworkHash)
    }
}

extension PlaylistRow {
    init(_ e: PlaylistEntry) {
        self.init(entryID: e.entryId, position: e.position, row: SongRow(e.row))
    }
}

extension SongSort {
    var ffi: TrackSort {
        switch self {
        case .artist: return .artist
        case .title: return .title
        case .album: return .album
        case .year: return .year
        case .duration: return .duration
        case .path: return .path
        case .added: return .added
        }
    }
}

extension AlbumOrder {
    var ffi: AlbumSort {
        switch self {
        case .title: return .title
        case .artist: return .artist
        case .year: return .year
        case .added: return .added
        }
    }
}

extension SongQuery {
    var ffi: TrackQuery {
        TrackQuery(offset: UInt32(clamping: offset), limit: UInt32(clamping: limit), sort: sort.ffi,
                   descending: descending, albumId: albumID, artistId: artistID)
    }
}

extension LibrarySearch {
    init(_ r: SearchResults) {
        self.init(songs: r.tracks.map(Song.init), albums: r.albums.map(AlbumSummary.init),
                  artists: r.artists.map(ArtistSummary.init))
    }
}

extension LibraryStatistics {
    init(_ s: LibraryStats) {
        self.init(roots: s.roots, tracks: s.tracks, albums: s.albums, artists: s.artists,
                  artwork: s.artwork, totalDurationMs: s.totalDurationMs, totalBytes: s.totalBytes)
    }
}

extension ScanState {
    init(_ s: ScanStatus) {
        switch s {
        case .progress(let p):
            self = .progress(filesSeen: p.filesSeen, filesChanged: p.filesChanged, current: p.current)
        case .finished(let r):
            self = .finished(ScanSummary(
                added: r.added, updated: r.updated, removed: r.removed, unchanged: r.unchanged,
                errors: r.errors.map { ScanIssue(path: $0.path, message: $0.message) }
            ))
        case .failed(let message):
            self = .failed(message)
        }
    }
}

// MARK: - Playback

extension PlaybackStatus {
    init(_ s: Status) {
        switch s {
        case .stopped: self = .stopped
        case .playing: self = .playing
        case .paused: self = .paused
        case .ended: self = .ended
        }
    }
}

extension Anchor {
    init(_ a: PlaybackAnchor) {
        self.init(trackGeneration: a.trackGeneration, positionUs: a.positionUs,
                  anchorMonoNs: a.anchorMonoNs, rate: a.rate, durationUs: a.durationUs)
    }
}

extension EqualizerBandKind {
    init(_ k: BandKind) {
        switch k {
        case .peaking: self = .peaking
        case .lowShelf: self = .lowShelf
        case .highShelf: self = .highShelf
        }
    }

    var ffi: BandKind {
        switch self {
        case .peaking: return .peaking
        case .lowShelf: return .lowShelf
        case .highShelf: return .highShelf
        }
    }
}

extension EqualizerConfig {
    init(_ e: EqSettings) {
        self.init(enabled: e.enabled, preampDb: e.preampDb, bands: e.bands.map {
            EqualizerBand(kind: EqualizerBandKind($0.kind), freqHz: $0.freqHz, gainDb: $0.gainDb,
                          q: $0.q, enabled: $0.enabled)
        })
    }

    var ffi: EqSettings {
        EqSettings(enabled: enabled, preampDb: preampDb, bands: bands.map {
            EqBand(kind: $0.kind.ffi, freqHz: $0.freqHz, gainDb: $0.gainDb, q: $0.q, enabled: $0.enabled)
        })
    }
}

extension EqualizerPreset {
    init(_ p: EqPreset) {
        self.init(id: p.id, settings: EqualizerConfig(p.settings))
    }
}

extension ReplayGainOption {
    init(_ m: ReplayGainMode) {
        switch m {
        case .off: self = .off
        case .track: self = .track
        case .album: self = .album
        }
    }

    var ffi: ReplayGainMode {
        switch self {
        case .off: return .off
        case .track: return .track
        case .album: return .album
        }
    }
}

extension PlaybackState {
    init(_ p: PlaybackSnapshot) {
        self.init(version: p.version, status: PlaybackStatus(p.status), anchor: Anchor(p.anchor),
                  volume: p.volume, eq: EqualizerConfig(p.eq), replayGain: ReplayGainOption(p.replaygainMode),
                  preampDb: p.preampDb)
    }
}

extension RepeatOption {
    init(_ m: RepeatMode) {
        switch m {
        case .off: self = .off
        case .all: self = .all
        case .one: self = .one
        }
    }

    var ffi: RepeatMode {
        switch self {
        case .off: return .off
        case .all: return .all
        case .one: return .one
        }
    }
}

extension QueueEntry {
    init(_ q: QueueItem) {
        self.init(uid: q.uid, track: TrackReference(q.track), link: q.link)
    }
}

extension QueueState {
    init(_ q: QueueSnapshot) {
        self.init(version: q.version, length: q.len, position: q.position,
                  current: q.current.map(QueueEntry.init), shuffle: q.shuffle,
                  repeatMode: RepeatOption(q.`repeat`), upNext: q.upNext.map(QueueEntry.init))
    }
}

extension NowPlayingInfo {
    init(_ n: NowPlaying) {
        self.init(uid: n.uid, track: TrackReference(n.track), path: n.path, title: n.title,
                  artist: n.artist, album: n.album, durationMs: n.durationMs,
                  artwork: n.artwork.map(ArtworkLocation.init), format: n.format.map(StreamFormat.init),
                  link: n.link, quality: n.quality.map(AudioQuality.init),
                  qualities: n.qualities.map(StreamingQualityOption.init),
                  qualityNote: n.qualityNote.map(QualityNoteOption.init),
                  artists: n.artists.map(ArtistLink.init), albumPage: n.albumPage.map(ItemReference.init))
    }
}

extension ArtistLink {
    init(_ link: JellyfeshFFI.ArtistLink) {
        self.init(text: link.text, page: link.page.map(ItemReference.init))
    }
}

extension StreamingQualityOption {
    init(_ q: StreamingQuality) {
        switch q {
        case .auto: self = .auto
        case .master: self = .master
        case .hiRes: self = .hiRes
        case .lossless: self = .lossless
        case .high: self = .high
        case .normal: self = .normal
        case .low: self = .low
        }
    }

    var ffi: StreamingQuality {
        switch self {
        case .auto: return .auto
        case .master: return .master
        case .hiRes: return .hiRes
        case .lossless: return .lossless
        case .high: return .high
        case .normal: return .normal
        case .low: return .low
        }
    }
}

extension QualityNoteOption {
    init(_ n: QualityNote) {
        switch n {
        case .filesPlayAsTheyAre: self = .filesPlayAsTheyAre
        case .setInService(let service): self = .setInService(service)
        }
    }
}

extension StreamFormat {
    init(_ f: TrackInfo) {
        self.init(codec: f.codec, sampleRate: f.sampleRate, channels: f.channels,
                  durationUs: f.durationUs, gapless: f.gapless, bitrate: f.bitrate, bitsPerSample: f.bitsPerSample)
    }
}

extension AudioQualityLabel {
    init(_ q: QualityLabel) {
        switch q {
        case .hiResLossless: self = .hiResLossless
        case .lossless: self = .lossless
        case .high: self = .high
        case .standard: self = .standard
        }
    }
}

extension AudioQuality {
    init(_ f: AudioFormat) {
        self.init(codec: f.codec, sampleRateHz: f.sampleRateHz, bitDepth: f.bitDepth, channels: f.channels,
                  bitrateKbps: f.bitrateKbps, lossless: f.lossless, label: f.quality.map(AudioQualityLabel.init))
    }
}

extension OutputDevice {
    init(_ d: DeviceInfo) {
        self.init(id: d.id, name: d.name, isDefault: d.isDefault, sampleRates: d.sampleRates)
    }
}

extension DevicesState {
    init(_ d: DevicesSnapshot) {
        self.init(version: d.version, devices: d.devices.map(OutputDevice.init), selected: d.selected)
    }
}

// MARK: - Lyrics

extension LyricsWord {
    init(_ w: Word) {
        self.init(startMs: w.startMs, endMs: w.endMs, text: w.text, joinsNext: w.joinsNext)
    }
}

extension LyricsLine {
    init(_ l: Line) {
        let direction: TextDirection
        switch l.direction {
        case .ltr: direction = .leftToRight
        case .rtl: direction = .rightToLeft
        case .auto: direction = .automatic
        }
        self.init(id: l.id, startMs: l.startMs, endMs: l.endMs, agent: l.agent, text: l.text,
                  words: l.words.map(LyricsWord.init), background: l.background.map(LyricsWord.init),
                  direction: direction)
    }
}

extension LyricsDocument {
    init(_ d: LyricDoc) {
        let timing: LyricsTiming
        switch d.timing {
        case .unsynced: timing = .unsynced
        case .line: timing = .line
        case .word: timing = .word
        }
        let format: String
        switch d.source.format {
        case .lrc: format = "LRC"
        case .enhancedLrc: format = "Enhanced LRC"
        case .ttml: format = "TTML"
        case .webVtt: format = "WebVTT"
        case .plain: format = "Text"
        }
        self.init(
            language: d.language,
            timing: timing,
            lines: d.lines.map(LyricsLine.init),
            tracks: d.tracks.map { track in
                LyricsAuxTrack(
                    kind: track.kind == .translation ? .translation : .romanization,
                    language: track.language,
                    lines: track.lines.mapValues(\.text)
                )
            },
            format: format,
            origin: d.source.origin
        )
    }
}

extension LyricsState {
    init(_ l: LyricsSnapshot) {
        let origin: LyricsOrigin?
        switch l.source {
        case .sidecar(let path)?: origin = .sidecar(path: path)
        case .embedded?: origin = .embedded
        // Lyrics from a plugin: its attribution is in the document's origin.
        case .plugin?: origin = nil
        case .made(let plugin, let engine)?: origin = .made(plugin: plugin, engine: engine)
        case nil: origin = nil
        }
        self.init(uid: l.uid, document: l.doc.map(LyricsDocument.init),
                  timeline: l.timeline.map(LyricsTimeline.init), origin: origin, estimated: l.estimated)
    }
}

// MARK: - Theme

extension ThemePalette {
    init(_ t: Theme) {
        var colors: [String: UInt32] = [:]
        colors.reserveCapacity(t.colors.count)
        for color in t.colors {
            colors[color.name] = color.rgba
        }
        self.init(hue: t.hue, colors: colors)
    }
}

extension ThemeState {
    init(_ t: ThemeSnapshot) {
        self.init(uid: t.uid, hue: t.hue, fromArtwork: t.fromArtwork, light: ThemePalette(t.light),
                  dark: ThemePalette(t.dark), backdropLight: t.backdropLight, backdropDark: t.backdropDark,
                  blurredCoverLight: t.blurredCoverLight, blurredCoverDark: t.blurredCoverDark,
                  fluidLight: t.fluidLight, fluidDark: t.fluidDark)
    }
}

// MARK: - Settings

extension AppSettings {
    init(_ s: Settings) {
        let appearance: AppearanceOption
        switch s.appearance {
        case .system: appearance = .system
        case .light: appearance = .light
        case .dark: appearance = .dark
        }
        let hueSource: HueSourceOption
        switch s.hueSource {
        case .artwork: hueSource = .artwork
        case .fixed(let hue): hueSource = .fixed(hue: hue)
        }
        let lyricsAlign: LyricsAlignOption
        switch s.lyricsAlign {
        case .start: lyricsAlign = .start
        case .center: lyricsAlign = .center
        }
        self.init(
            appearance: appearance,
            nowPlayingBackground: BackdropOption(s.nowPlayingBackground),
            appIcon: s.appIcon,
            hueSource: hueSource,
            reduceEffects: s.reduceEffects,
            transparency: s.transparency,
            lyricsScale: s.lyricsScale,
            lyricsAlign: lyricsAlign,
            showTranslation: s.showTranslation,
            showRomanization: s.showRomanization,
            crossfade: CrossfadeConfig(enabled: s.crossfade.enabled, durationMs: s.crossfade.durationMs,
                                       albumContinuity: s.crossfade.albumContinuity),
            replayGain: ReplayGainOption(s.replaygainMode),
            preampDb: s.preampDb,
            eq: EqualizerConfig(s.eq),
            outputDevice: s.outputDevice,
            resumeOnLaunch: s.resumeOnLaunch,
            watchFolders: s.watchFolders,
            allowCommunityPlugins: s.allowCommunityPlugins,
            checkForUpdates: s.checkForUpdates,
            showLyricsBar: s.showLyricsBar,
            desktopLyrics: s.desktopLyrics,
            streamingQuality: StreamingQualityOption(s.streamingQuality),
            downloads: DownloadOptions(s.downloads),
            miniPlayer: MiniPlayerOptions(s.miniPlayer),
            panelMaterial: PanelMaterial(s.panelMaterial),
            radioExplore: RadioExploreOption(s.radioExplore),
            glassStyle: GlassStyleOption(s.glassStyle),
            fluidMotion: FluidMotionOption(s.fluidMotion),
            vinyl: s.vinyl,
            welcomeSeen: s.welcomeSeen,
            pluginGuideSeen: s.pluginGuideSeen,
            openingAnimation: s.openingAnimation,
            navigation: NavigationOption(s.navigation),
            homeLayout: HomeLayoutOption(s.homeLayout),
            lyricsGradual: s.lyricsGradual,
            lyricsFont: s.lyricsFont,
            lyricsWeight: s.lyricsWeight.map(LookLyricsWeight.init),
            lyricsColour: s.lyricsColour.map(LookHighlight.init),
            wordByWord: s.wordByWord,
            wordRise: s.wordRise,
            wordGrow: s.wordGrow,
            wordEstimate: s.wordEstimate,
            animations: AnimationsOption(s.animations),
            proxy: s.proxy.map(ProxyOptions.init) ?? ProxyOptions()
        )
    }

    var ffi: Settings {
        let appearancePref: AppearancePref
        switch appearance {
        case .system: appearancePref = .system
        case .light: appearancePref = .light
        case .dark: appearancePref = .dark
        }
        let hue: HueSource
        switch hueSource {
        case .artwork: hue = .artwork
        case .fixed(let value): hue = .fixed(hue: value)
        }
        let align: LyricsAlign
        switch lyricsAlign {
        case .start: align = .start
        case .center: align = .center
        }
        return Settings(
            appearance: appearancePref,
            // Kept in step for apps that still read it.
            style: nowPlayingBackground == .misty ? .misty : .artwork,
            appIcon: appIcon,
            hueSource: hue,
            reduceEffects: reduceEffects,
            transparency: transparency,
            lyricsScale: lyricsScale,
            lyricsAlign: align,
            showTranslation: showTranslation,
            showRomanization: showRomanization,
            crossfade: crossfade.ffi,
            replaygainMode: replayGain.ffi,
            preampDb: preampDb,
            eq: eq.ffi,
            outputDevice: outputDevice,
            resumeOnLaunch: resumeOnLaunch,
            watchFolders: watchFolders,
            allowCommunityPlugins: allowCommunityPlugins,
            checkForUpdates: checkForUpdates,
            showLyricsBar: showLyricsBar,
            desktopLyrics: desktopLyrics,
            streamingQuality: streamingQuality.ffi,
            downloads: downloads.ffi,
            miniPlayer: miniPlayer.ffi,
            nowPlayingBackground: nowPlayingBackground.ffi,
            panelMaterial: panelMaterial.ffi,
            radioExplore: radioExplore.ffi,
            glassStyle: glassStyle.ffi,
            fluidMotion: fluidMotion.ffi,
            vinyl: vinyl,
            welcomeSeen: welcomeSeen,
            pluginGuideSeen: pluginGuideSeen,
            openingAnimation: openingAnimation,
            navigation: navigation.ffi,
            homeLayout: homeLayout.ffi,
            lyricsGradual: lyricsGradual,
            lyricsFont: lyricsFont,
            lyricsWeight: lyricsWeight?.ffi,
            lyricsColour: lyricsColour?.ffi,
            wordByWord: wordByWord,
            wordRise: wordRise,
            wordGrow: wordGrow,
            wordEstimate: wordEstimate,
            animations: animations.ffi,
            proxy: proxy.ffi
        )
    }
}

extension AnimationsOption {
    init(_ a: Animations) {
        switch a {
        case .lively: self = .lively
        case .calm: self = .calm
        case .off: self = .off
        }
    }

    var ffi: Animations {
        switch self {
        case .lively: return .lively
        case .calm: return .calm
        case .off: return .off
        }
    }
}

extension ProxyModeOption {
    init(_ m: ProxyMode) {
        switch m {
        case .system: self = .system
        case .none: self = .none
        case .custom: self = .custom
        }
    }

    var ffi: ProxyMode {
        switch self {
        case .system: return .system
        case .none: return .none
        case .custom: return .custom
        }
    }
}

extension ProxyOptions {
    init(_ p: ProxySettings) {
        self.init(mode: ProxyModeOption(p.mode), address: p.address, name: p.name, hasPassword: p.hasPassword)
    }

    var ffi: ProxySettings {
        ProxySettings(mode: mode.ffi, address: address, name: name, hasPassword: hasPassword)
    }
}

extension NavigationOption {
    init(_ n: Navigation) {
        switch n {
        case .sidebar: self = .sidebar
        case .topBar: self = .topBar
        case .rail: self = .rail
        }
    }

    var ffi: Navigation {
        switch self {
        case .sidebar: return .sidebar
        case .topBar: return .topBar
        case .rail: return .rail
        }
    }
}

extension HomeLayoutOption {
    init(_ l: HomeLayout) {
        switch l {
        case .shelves: self = .shelves
        case .compact: self = .compact
        }
    }

    var ffi: HomeLayout {
        switch self {
        case .shelves: return .shelves
        case .compact: return .compact
        }
    }
}

extension RadioExploreOption {
    init(_ e: RadioExplore) {
        switch e {
        case .familiar: self = .familiar
        case .balanced: self = .balanced
        case .adventurous: self = .adventurous
        }
    }

    var ffi: RadioExplore {
        switch self {
        case .familiar: return .familiar
        case .balanced: return .balanced
        case .adventurous: return .adventurous
        }
    }
}

extension BackdropOption {
    init(_ b: NowPlayingBackground) {
        switch b {
        case .artwork: self = .artwork
        case .blurredCover: self = .blurredCover
        case .misty: self = .misty
        case .fluid: self = .fluid
        }
    }

    var ffi: NowPlayingBackground {
        switch self {
        case .artwork: return .artwork
        case .blurredCover: return .blurredCover
        case .misty: return .misty
        case .fluid: return .fluid
        }
    }
}

extension GlassStyleOption {
    init(_ s: GlassStyle) {
        switch s {
        case .standard: self = .standard
        case .clear: self = .clear
        case .frosted: self = .frosted
        case .smoked: self = .smoked
        case .milky: self = .milky
        case .deep: self = .deep
        }
    }

    var ffi: GlassStyle {
        switch self {
        case .standard: return .standard
        case .clear: return .clear
        case .frosted: return .frosted
        case .smoked: return .smoked
        case .milky: return .milky
        case .deep: return .deep
        }
    }
}

extension FluidMotionOption {
    init(_ m: FluidMotion) {
        switch m {
        case .calm: self = .calm
        case .flowing: self = .flowing
        case .lively: self = .lively
        }
    }

    var ffi: FluidMotion {
        switch self {
        case .calm: return .calm
        case .flowing: return .flowing
        case .lively: return .lively
        }
    }
}

extension GlassStyleRecipe {
    init(_ r: GlassRecipe) {
        self.init(alpha: Double(r.alpha), blur: Double(r.blur), saturation: Double(r.saturation), tint: r.tint,
                  thickness: Int(r.thickness))
    }
}

extension FluidBackdropSpec {
    init(_ s: FluidSpec) {
        self.init(motion: FluidMotionOption(s.motion), glows: s.glows.map { g in
            FluidGlowSpec(color: Int(g.color), x: Double(g.x), y: Double(g.y), radius: Double(g.radius),
                          periodMs: Int(g.periodMs), travelX: Double(g.travelX), travelY: Double(g.travelY),
                          pulse: Double(g.pulse), phaseX: Double(g.phaseX), phaseY: Double(g.phaseY))
        })
    }
}

extension PanelMaterial {
    // The generated enum has the same name: in this module `PanelMaterial` is the app's own.
    init(_ p: JellyfeshFFI.PanelMaterial) {
        switch p {
        case .solid: self = .solid
        case .frosted: self = .frosted
        }
    }

    var ffi: JellyfeshFFI.PanelMaterial {
        switch self {
        case .solid: return .solid
        case .frosted: return .frosted
        }
    }
}

extension DownloadQualityOption {
    init(_ q: DownloadQuality) {
        switch q {
        case .original: self = .original
        case .high: self = .high
        case .normal: self = .normal
        case .low: self = .low
        }
    }

    var ffi: DownloadQuality {
        switch self {
        case .original: return .original
        case .high: return .high
        case .normal: return .normal
        case .low: return .low
        }
    }
}

extension NameField {
    init(_ f: TemplateField) {
        switch f {
        case .artist: self = .artist
        case .albumArtist: self = .albumArtist
        case .album: self = .album
        case .title: self = .title
        case .track: self = .track
        case .disc: self = .disc
        case .year: self = .year
        case .source: self = .source
        }
    }

    var ffi: TemplateField {
        switch self {
        case .artist: return .artist
        case .albumArtist: return .albumArtist
        case .album: return .album
        case .title: return .title
        case .track: return .track
        case .disc: return .disc
        case .year: return .year
        case .source: return .source
        }
    }
}

extension NameSeparator {
    init(_ s: TemplateSeparator) {
        switch s {
        case .space: self = .space
        case .dash: self = .dash
        case .dot: self = .dot
        }
    }

    var ffi: TemplateSeparator {
        switch self {
        case .space: return .space
        case .dash: return .dash
        case .dot: return .dot
        }
    }
}

extension NamePart {
    init(_ p: TemplatePart) {
        switch p {
        case .field(let field): self = .field(NameField(field))
        case .folder: self = .folder
        case .separator(let separator): self = .separator(NameSeparator(separator))
        case .text(let text): self = .text(text)
        }
    }

    var ffi: TemplatePart {
        switch self {
        case .field(let field): return .field(field: field.ffi)
        case .folder: return .folder
        case .separator(let separator): return .separator(separator: separator.ffi)
        case .text(let text): return .text(text: text)
        }
    }
}

extension NameIssue {
    init(_ i: TemplateIssue) {
        switch i {
        case .empty: self = .empty
        case .unknownField(let name): self = .unknownField(name)
        case .unclosed: self = .unclosed
        case .emptyFolder: self = .emptyFolder
        case .endsWithFolder: self = .endsWithFolder
        case .noTitle: self = .noTitle
        }
    }
}

extension NameEdit {
    var ffi: TemplateEdit {
        switch self {
        case .add(let part): return .add(part: part.ffi)
        case .remove(let index): return .remove(index: UInt32(clamping: index))
        case .move(let from, let to): return .move(from: UInt32(clamping: from), to: UInt32(clamping: to))
        }
    }
}

extension NameTemplate {
    init(_ t: DownloadTemplate) {
        self.init(parts: t.parts.map { NamePart($0) }, issues: t.issues.map { NameIssue($0) }, valid: t.valid,
                  preview: t.preview)
    }
}

extension DownloadTagOptions {
    init(_ t: DownloadTags) {
        self.init(title: t.title, artist: t.artist, album: t.album, albumArtist: t.albumArtist, track: t.track,
                  disc: t.disc, year: t.year, genre: t.genre, cover: t.cover, lyrics: t.lyrics)
    }

    var ffi: DownloadTags {
        DownloadTags(title: title, artist: artist, album: album, albumArtist: albumArtist, track: track,
                     disc: disc, year: year, genre: genre, cover: cover, lyrics: lyrics)
    }
}

extension DownloadOptions {
    init(_ d: DownloadSettings) {
        self.init(folder: d.folder, quality: DownloadQualityOption(d.quality), nameTemplate: d.nameTemplate,
                  addMissingTags: d.addMissingTags, tags: DownloadTagOptions(d.tags),
                  saveLrcFiles: d.saveLrcFiles, saveCoverImage: d.saveCoverImage, wifiOnly: d.wifiOnly,
                  atOnce: d.atOnce, askEachTime: d.askEachTime)
    }

    var ffi: DownloadSettings {
        DownloadSettings(folder: folder, quality: quality.ffi, nameTemplate: nameTemplate,
                         addMissingTags: addMissingTags, tags: tags.ffi,
                         saveLrcFiles: saveLrcFiles, saveCoverImage: saveCoverImage, wifiOnly: wifiOnly,
                         atOnce: atOnce, askEachTime: askEachTime)
    }
}

extension DownloadChoiceSet {
    var ffi: DownloadChoices {
        DownloadChoices(folder: folder, quality: quality.ffi, addMissingTags: addMissingTags, tags: tags.ffi,
                        saveLrcFiles: saveLrcFiles, saveCoverImage: saveCoverImage, useNextTime: useNextTime,
                        dontAskAgain: dontAskAgain)
    }
}

extension MiniPlayerOptions {
    init(_ m: MiniPlayerSettings) {
        self.init(keepOnTop: m.keepOnTop, openWhenWindowClosed: m.openWhenWindowClosed,
                  showLyricsLine: m.showLyricsLine, androidPip: m.androidPip,
                  layout: MiniPlayerLayoutOption(m.layout), shape: MiniPlayerShapeOption(m.shape),
                  size: MiniPlayerSizeOption(m.size), width: m.width, height: m.height, hideAtEdge: m.hideAtEdge)
    }

    var ffi: MiniPlayerSettings {
        MiniPlayerSettings(keepOnTop: keepOnTop, openWhenWindowClosed: openWhenWindowClosed,
                           showLyricsLine: showLyricsLine, androidPip: androidPip, layout: layout.ffi,
                           shape: shape.ffi, size: size.ffi, width: width, height: height, hideAtEdge: hideAtEdge)
    }
}

extension MiniPlayerLayoutOption {
    init(_ l: MiniPlayerLayout) {
        switch l {
        case .card: self = .card
        case .cover: self = .cover
        case .bar: self = .bar
        }
    }

    var ffi: MiniPlayerLayout {
        switch self {
        case .card: return .card
        case .cover: return .cover
        case .bar: return .bar
        }
    }
}

extension MiniPlayerShapeOption {
    init(_ s: MiniPlayerShape) {
        switch s {
        case .rounded: self = .rounded
        case .square: self = .square
        case .capsule: self = .capsule
        }
    }

    var ffi: MiniPlayerShape {
        switch self {
        case .rounded: return .rounded
        case .square: return .square
        case .capsule: return .capsule
        }
    }
}

extension MiniPlayerSizeOption {
    init(_ s: MiniPlayerSize) {
        switch s {
        case .small: self = .small
        case .medium: self = .medium
        case .large: self = .large
        case .custom: self = .custom
        }
    }

    var ffi: MiniPlayerSize {
        switch self {
        case .small: return .small
        case .medium: return .medium
        case .large: return .large
        case .custom: return .custom
        }
    }
}

extension CrossfadeConfig {
    var ffi: CrossfadeSettings {
        CrossfadeSettings(enabled: enabled, durationMs: durationMs, albumContinuity: albumContinuity)
    }
}

// MARK: - Sources

extension SignInMethod {
    init(_ m: AuthMethod) {
        switch m {
        case .qr: self = .qr
        case .oauth: self = .oauth
        case .cookieImport: self = .cookieImport
        case .passwordExchange: self = .passwordExchange
        case .apiKey: self = .apiKey
        }
    }

    var ffi: AuthMethod {
        switch self {
        case .qr: return .qr
        case .oauth: return .oauth
        case .cookieImport: return .cookieImport
        case .passwordExchange: return .passwordExchange
        case .apiKey: return .apiKey
        }
    }
}

extension SourcePlugin {
    init(_ p: PluginSummary) {
        self.init(id: p.id, name: p.name, version: p.version, author: p.author,
                  badge: p.badge == .official ? .official : .community, vendorPlayback: p.vendorPlayback,
                  capabilities: p.capabilities, signInMethods: p.authMethods.map(SignInMethod.init),
                  enabled: p.enabled, account: p.account, settingsSchemaJSON: p.settingsSchemaJson,
                  settingsJSON: p.settingsJson, iconPath: p.icon,
                  remotePlayback: p.remotePlayback, attribution: p.attribution, isExtension: p.kind == .`extension`,
                  requiresPro: p.requiresPro, permissions: p.permissions, hasDiscover: p.discover,
                  hasDetails: p.details, hasComments: p.comments, summary: p.description, hasLibrary: p.library,
                  offersDownloads: p.download, qualities: p.qualities.map(StreamingQualityOption.init),
                  accounts: p.accounts.map(SourceAccount.init), offers: p.offers.map(SourceOffer.init),
                  update: p.update)
    }
}

extension SourceOffer {
    // The generated enum has the same name: in this module `SourceOffer` is the app's own.
    init(_ o: JellyfeshFFI.SourceOffer) {
        switch o {
        case .search: self = .search
        case .likedSongs: self = .likedSongs
        case .likedAlbums: self = .likedAlbums
        case .likedArtists: self = .likedArtists
        case .playlists: self = .playlists
        case .recommendations: self = .recommendations
        case .discover: self = .discover
        case .lyrics: self = .lyrics
        case .comments: self = .comments
        case .details: self = .details
        case .downloads: self = .downloads
        case .qualityLevels: self = .qualityLevels
        case .remotePlayback: self = .remotePlayback
        }
    }
}

extension SourceAccount {
    // The generated record has the same name: in this module `SourceAccount` is the app's own.
    init(_ a: JellyfeshFFI.SourceAccount) {
        self.init(id: a.id, name: a.name, active: a.active)
    }
}

extension SourcePreset {
    // The generated record has the same name: in this module `SourcePreset` is the app's own.
    init(_ p: JellyfeshFFI.SourcePreset) {
        self.init(id: p.id, name: p.name, plugin: p.plugin, signInMethods: p.authMethods.map(SignInMethod.init),
                  needsAddress: p.needsAddress, address: p.address, addressExample: p.addressExample,
                  account: p.account)
    }
}

extension SourcesState {
    init(_ s: SourcesSnapshot) {
        self.init(version: s.version, plugins: s.plugins.map(SourcePlugin.init),
                  presets: s.presets.map(SourcePreset.init), allowCommunity: s.allowCommunity,
                  canInstallPlugins: s.canInstallPlugins, communityPluginsURL: s.communityPluginsUrl,
                  communityWarning: s.communityWarning)
    }
}

extension SignInFieldKind {
    init(_ k: AuthFieldKind) {
        switch k {
        case .text: self = .text
        case .email: self = .email
        case .url: self = .url
        case .number: self = .number
        case .cookieHeader: self = .cookieHeader
        }
    }
}

extension SignInField {
    init(_ f: AuthField) {
        self.init(name: f.name, label: f.label, kind: SignInFieldKind(f.kind), secret: f.secret,
                  required: f.required, placeholder: f.placeholder, help: f.help)
    }
}

extension SignInUpdate {
    init(_ u: AuthUpdate) {
        let step: SignInStep
        switch u.step {
        case .showQr(let data, let hint, let expiresAtMs):
            step = .showQR(data: data, hint: hint, expiresAtMs: expiresAtMs)
        case .showCode(let code, let hint, let expiresAtMs, let qr):
            step = .showCode(code: code, hint: hint, expiresAtMs: expiresAtMs, qr: qr)
        case .openUrl(let url): step = .openURL(url)
        case .askFields(let fields): step = .askFields(fields.map { SignInField($0) })
        case .waiting(let message): step = .waiting(message)
        case .done(let account): step = .done(account: account)
        case .failed(let message): step = .failed(message)
        }
        self.init(plugin: u.plugin, flow: u.flow, step: step)
    }
}

extension ResultKind {
    init(_ k: ItemKind) {
        switch k {
        case .track: self = .track
        case .album: self = .album
        case .artist: self = .artist
        case .playlist: self = .playlist
        case .folder: self = .folder
        }
    }

    var ffi: ItemKind {
        switch self {
        case .track: return .track
        case .album: return .album
        case .artist: return .artist
        case .playlist: return .playlist
        case .folder: return .folder
        }
    }
}

extension SourceResult {
    init(_ i: SourceItem) {
        self.init(source: i.source, kind: ResultKind(i.kind), itemID: i.id, title: i.title,
                  subtitle: i.subtitle, album: i.album, durationMs: i.durationMs,
                  artwork: i.artwork.map(ArtworkLocation.init), playable: i.playable,
                  unplayableReason: i.unplayableReason, track: i.track.map(TrackReference.init),
                  alsoIn: i.alsoIn, link: i.link, artistID: i.artistId, albumID: i.albumId,
                  downloaded: i.downloaded, artworkHash: i.artworkHash)
    }
}

extension SearchPageBatch {
    init(_ p: SearchPage) {
        self.init(request: p.request, query: p.query, source: p.source, kind: ResultKind(p.kind),
                  items: p.items.map(SourceResult.init), next: p.next, error: p.error)
    }
}

// MARK: - The sources' likes and playlists, and downloads

extension SourceListPart {
    init(_ p: SourceLibraryPart) {
        switch p {
        case .likedSongs: self = .likedSongs
        case .likedAlbums: self = .likedAlbums
        case .likedArtists: self = .likedArtists
        case .playlists: self = .playlists
        }
    }

    var ffi: SourceLibraryPart {
        switch self {
        case .likedSongs: return .likedSongs
        case .likedAlbums: return .likedAlbums
        case .likedArtists: return .likedArtists
        case .playlists: return .playlists
        }
    }
}

extension SourceListEntry {
    init(_ e: SourceLibraryEntry) {
        self.init(item: SourceResult(e.item), owned: e.owned, songsListed: e.songsListed)
    }
}

extension SourceList {
    init(_ l: SourceLibraryList) {
        self.init(part: SourceListPart(l.part), entries: l.entries.map(SourceListEntry.init), total: l.total,
                  next: l.next, refreshedAtMs: l.refreshedAtMs, loading: l.loading, error: l.error)
    }
}

extension SourceLibraryState {
    init(_ s: SourceLibrarySnapshot) {
        self.init(version: s.version, sources: s.sources.map { library in
            SourceLibraryInfo(plugin: library.plugin, name: library.name, attribution: library.attribution,
                              lists: library.lists.map(SourceList.init))
        })
    }
}

extension SourceLibraryPageBatch {
    init(_ p: SourceLibraryPage) {
        self.init(request: p.request, plugin: p.plugin, part: SourceListPart(p.part),
                  entries: p.entries.map(SourceListEntry.init), next: p.next, error: p.error)
    }
}

extension DownloadRequest {
    var ffi: DownloadTarget {
        switch self {
        case .track(let song): return .track(track: .source(track: song.ffi))
        case .collection(let plugin, let id, let kind): return .collection(plugin: plugin, id: id, itemKind: kind.ffi)
        }
    }
}

extension DownloadProblem {
    init(_ e: DownloadError) {
        switch e {
        case .notAllowed(let service): self = .notAllowed(service: service)
        case .notOffered(let service): self = .notOffered(service: service)
        case .preview(let service): self = .preview(service: service)
        case .protected(let service): self = .protected(service: service)
        case .network(let message): self = .network(message)
        case .storage(let message): self = .storage(message)
        case .other(let message): self = .other(message)
        }
    }
}

extension DownloadPhase {
    init(_ s: DownloadState) {
        switch s {
        case .queued: self = .queued
        case .downloading: self = .downloading
        case .done: self = .done
        case .failed(let error): self = .failed(DownloadProblem(error))
        }
    }
}

extension DownloadsState {
    init(_ s: DownloadsSnapshot) {
        self.init(version: s.version, folder: s.folder, items: s.items.map { item in
            DownloadEntry(id: item.id, track: SourceSong(item.track), phase: DownloadPhase(item.state),
                          bytesDone: item.bytesDone, bytesTotal: item.bytesTotal, path: item.path,
                          libraryID: item.libraryId, original: item.original, source: item.source)
        }, bytesUsed: s.bytesUsed, paused: s.paused.map { paused in
            switch paused {
            case .offline: return DownloadsPause.offline
            case .metered: return DownloadsPause.metered
            }
        })
    }
}

extension SearchBatch {
    init(_ u: SearchUpdate) {
        self.init(request: u.request, query: u.query, source: u.source, items: u.items.map(SourceResult.init),
                  error: u.error, done: u.done, merged: u.merged,
                  groups: u.groups.map { group in
                      SearchKindGroup(kind: ResultKind(group.kind), items: group.items.map(SourceResult.init),
                                      next: group.next, total: group.total)
                  })
    }
}

extension BrowseBatch {
    init(_ u: BrowseUpdate) {
        self.init(request: u.request, plugin: u.plugin, node: u.node, items: u.items.map(SourceResult.init),
                  nextPage: u.nextPage, error: u.error)
    }
}

// MARK: - Remote sessions

extension ServiceDeviceKind {
    init(_ k: RemoteDeviceKind) {
        switch k {
        case .computer: self = .computer
        case .smartphone: self = .smartphone
        case .speaker: self = .speaker
        case .tv: self = .tv
        case .car: self = .car
        case .other: self = .other
        }
    }

    var ffi: RemoteDeviceKind {
        switch self {
        case .computer: return .computer
        case .smartphone: return .smartphone
        case .speaker: return .speaker
        case .tv: return .tv
        case .car: return .car
        case .other: return .other
        }
    }
}

extension ServiceDevice {
    init(_ d: RemoteDevice) {
        self.init(id: d.id, name: d.name, kind: ServiceDeviceKind(d.kind), active: d.active,
                  volumePercent: d.volumePercent)
    }

    var ffi: RemoteDevice {
        RemoteDevice(id: id, name: name, kind: kind.ffi, active: active, volumePercent: volumePercent)
    }
}

extension RemoteSession {
    init(_ r: RemoteSnapshot) {
        self.init(version: r.version, source: r.source, sourceName: r.sourceName, status: PlaybackStatus(r.status),
                  item: r.item.map(SourceResult.init), context: r.context.map(SourceResult.init),
                  anchor: Anchor(r.anchor), shuffle: r.shuffle, repeatMode: RepeatOption(r.`repeat`),
                  device: r.device.map(ServiceDevice.init), devices: r.devices.map(ServiceDevice.init),
                  error: r.error, qualityNote: r.qualityNote.map(QualityNoteOption.init),
                  artists: r.artists.map(ArtistLink.init), albumPage: r.albumPage.map(ItemReference.init))
    }
}

extension RemoteRequest {
    var ffi: RemoteAction {
        switch self {
        case .refresh: return .refresh
        case .transfer(let device): return .transfer(device: device)
        case .setVolume(let percent): return .setVolume(percent: percent)
        case .end: return .end
        }
    }
}

extension ExternalMedia {
    init(_ i: ExternalItem) {
        self.init(kind: ResultKind(i.kind), id: i.id, title: i.title, artist: i.artist, album: i.album,
                  durationMs: i.durationMs, artworkURL: i.artworkUrl)
    }

    var ffi: ExternalItem {
        ExternalItem(kind: kind.ffi, id: id, title: title, artist: artist, album: album, durationMs: durationMs,
                     artworkUrl: artworkURL)
    }
}

extension ExternalPlayerReport {
    var ffi: ExternalState {
        ExternalState(item: item?.ffi, context: context?.ffi, playing: playing, positionMs: positionMs,
                      shuffle: shuffle, `repeat`: repeatMode.ffi, device: device?.ffi)
    }
}

extension SearchArea {
    var ffi: SearchScope {
        switch self {
        case .all: return .all
        case .library: return .library
        case .plugin(let id): return .plugin(id: id)
        }
    }
}

// MARK: - Distribution and Pro

extension AppDistribution {
    var ffi: Distribution {
        switch self {
        case .direct: return .direct
        case .appStore: return .appStore
        case .source: return .source
        }
    }
}

extension ProShop {
    init(_ s: Store) {
        switch s {
        case .appStore: self = .appStore
        case .microsoftStore: self = .microsoftStore
        case .googlePlay: self = .googlePlay
        }
    }

    var ffi: Store {
        switch self {
        case .appStore: return .appStore
        case .microsoftStore: return .microsoftStore
        case .googlePlay: return .googlePlay
        }
    }
}

extension ProEntitlement {
    var ffi: StoreEntitlement {
        StoreEntitlement(store: store.ffi, product: product, active: active, transaction: transaction)
    }
}

extension ProState {
    init(_ p: ProSnapshot) {
        let origin: ProOrigin
        switch p.source {
        case .none: origin = .none
        case .preview: origin = .preview
        case .store(let store): origin = .store(ProShop(store))
        case .code(let suffix): origin = .code(suffix: suffix)
        case .account(let name): origin = .account(name: name)
        }
        self.init(version: p.version, active: p.active, origin: origin, preview: p.preview,
                  stores: p.stores.map(ProShop.init), codes: p.codes, code: p.code.map(ProCodeInfo.init),
                  entering: p.entering, codeRefusal: p.codeError.map(CodeRefusal.init),
                  devicesInUse: p.devicesInUse, signsIn: p.signsIn, signIn: p.signIn.map(ProSignInInfo.init),
                  accounts: p.accounts, account: p.account.map(ProAccountInfo.init),
                  accountActivity: p.accountTask.map(AccountActivity.init),
                  accountRefusal: p.accountError.map(AccountRefusal.init), accountWaitMs: p.accountWaitMs,
                  accountDevices: p.accountDevices.map { $0.map(AccountDeviceInfo.init) },
                  signUp: p.signUp.map(SignUpPolicy.init))
    }
}

extension ProAccountInfo {
    init(_ a: ProAccount) {
        self.init(name: a.name, state: AccountStanding(a.state), checkedAtMs: a.checkedAtMs, untilMs: a.untilMs,
                  problem: a.problem.map(CodeCheckProblem.init), expiresMs: a.expiresMs, devices: a.devices,
                  limit: a.limit, fromCode: a.fromCode, temporaryPassword: a.temporaryPassword)
    }
}

extension AccountStanding {
    init(_ s: AccountState) {
        switch s {
        case .on: self = .on
        case .noPro: self = .noPro
        case .checking: self = .checking
        case .unchecked: self = .unchecked
        case .paused: self = .paused
        case .expired: self = .expired
        case .signedOut: self = .signedOut
        }
    }
}

extension AccountDeviceInfo {
    init(_ d: AccountDevice) {
        self.init(id: d.id, platform: d.platform, os: d.os, model: d.model, app: d.app, firstMs: d.firstMs,
                  lastMs: d.lastMs, thisDevice: d.thisDevice)
    }
}

extension AccountActivity {
    init(_ t: AccountTask) {
        switch t {
        case .lookingUp: self = .lookingUp
        case .signingIn: self = .signingIn
        case .making: self = .making
        case .changingPassword: self = .changingPassword
        case .loadingDevices: self = .loadingDevices
        case .signingOut: self = .signingOut
        case .deleting: self = .deleting
        }
    }
}

extension AccountRefusal {
    init(_ e: AccountError) {
        switch e {
        case .name: self = .name
        case .password: self = .password
        case .wrong: self = .wrong
        case .taken: self = .taken
        case .closed: self = .closed
        case .codeNeeded: self = .codeNeeded
        case .codeInvalid: self = .codeInvalid
        case .codeTaken: self = .codeTaken
        case .limit: self = .limit
        case .blocked: self = .blocked
        case .tooManyTries: self = .tooManyTries
        case .full: self = .full
        case .noServer: self = .noServer
        case .offline: self = .offline
        case .unavailable: self = .unavailable
        case .invalid: self = .invalid
        }
    }
}

extension SignUpPolicy {
    init(_ s: SignUp) {
        switch s {
        case .open: self = .open
        case .withCode: self = .withCode
        case .closed: self = .closed
        }
    }
}

extension CodeCheckProblem {
    init(_ p: CodeProblem) {
        switch p {
        case .offline: self = .offline
        case .unavailable: self = .unavailable
        case .invalid: self = .invalid
        }
    }
}

extension CodeRefusal {
    init(_ e: CodeError) {
        switch e {
        case .malformed: self = .malformed
        case .notListed: self = .notListed
        case .offline: self = .offline
        case .unavailable: self = .unavailable
        case .invalid: self = .invalid
        case .limit: self = .limit
        case .expired: self = .expired
        case .taken: self = .taken
        }
    }
}

extension ProSignInInfo {
    init(_ s: ProSignIn) {
        self.init(untilMs: s.untilMs, needed: s.needed, prompt: s.prompt, signingIn: s.signingIn,
                  refusal: s.error.map(CodeRefusal.init), devicesInUse: s.devicesInUse, codeNeeded: s.codeNeeded)
    }
}

extension ProCodeInfo {
    init(_ c: ProCodeStatus) {
        let state: CodeCheckState
        switch c.state {
        case .on: state = .on
        case .checking: state = .checking
        case .unchecked: state = .unchecked
        case .paused: state = .paused
        case .removed: state = .removed
        case .expired: state = .expired
        case .signedOut: state = .signedOut
        }
        self.init(suffix: c.suffix, state: state, checkedAtMs: c.checkedAtMs, untilMs: c.untilMs,
                  problem: c.problem.map(CodeCheckProblem.init),
                  checkAtLaunch: c.checkAtLaunch, expiresMs: c.expiresMs, signedIn: c.signedIn)
    }
}

extension UpdateState {
    init(_ u: UpdateSnapshot) {
        self.init(version: u.version, supported: u.supported, checking: u.checking,
                  available: u.available.map { ReleaseInfo(version: $0.version, url: $0.url) },
                  lastCheckedMs: u.lastCheckedMs, auto: u.auto, error: u.error)
    }
}

// MARK: - AI Lyrics

extension AiLyricsState {
    init(_ a: AiLyricsSnapshot) {
        self.init(
            version: a.version,
            available: a.available,
            plugin: a.plugin,
            plan: a.plan.map { plan in
                LyricsMakingPlan(mode: plan.mode == .online ? .online : .onDevice, engine: plan.engine,
                                 uploadTo: plan.uploadTo, automatic: plan.automatic)
            },
            need: LyricsMakingNeed(a.need),
            jobs: a.jobs.map { job in
                LyricsMakingJob(id: job.id, title: job.title, artist: job.artist, uid: job.uid,
                                libraryID: job.libraryId, step: LyricsJobStep(job.stage))
            },
            models: a.models.map { model in
                SpeechModelInfo(id: model.id, name: model.name, bytes: model.bytes,
                                progress: SpeechModelProgress(model.state),
                                facts: ModelFacts(keptBytes: model.keptBytes,
                                                  strength: model.note.map(ModelStrength.init),
                                                  memoryBytes: model.memoryBytes, languages: model.languages,
                                                  language: model.language, recommended: model.recommended,
                                                  inUse: model.inUse, next: model.next))
            },
            consents: a.consents.map { AudioUploadConsent(plugin: $0.plugin, origin: $0.origin) }
        )
    }
}

extension LyricsMakingNeed {
    init(_ n: AiLyricsNeed) {
        switch n {
        case .nothing: self = .nothing
        case .pro: self = .pro
        case .signIn: self = .signIn
        case .consent(let origin): self = .consent(origin: origin)
        case .model(let id, let name, let bytes): self = .model(id: id, name: name, bytes: bytes)
        case .unavailable(let reason): self = .unavailable(reason: reason)
        }
    }
}

extension LyricsJobStep {
    init(_ s: LyricsJobStage) {
        switch s {
        case .waiting: self = .waiting
        case .readingAudio: self = .readingAudio
        case .sending(let origin): self = .sending(origin: origin)
        case .recognising(let fraction): self = .recognising(fraction: fraction)
        case .timingWords: self = .timingWords
        case .done: self = .done
        case .failed(let message): self = .failed(message: message)
        case .cancelled: self = .cancelled
        }
    }
}

extension ModelStrength {
    init(_ note: ModelNote) {
        switch note {
        case .quickest: self = .quickest
        case .quick: self = .quick
        case .quickEnglish: self = .quickEnglish
        case .light: self = .light
        case .balanced: self = .balanced
        case .exact: self = .exact
        case .exactQuick: self = .exactQuick
        case .exactFull: self = .exactFull
        case .mostExactLight: self = .mostExactLight
        case .mostExact: self = .mostExact
        case .texts: self = .texts
        }
    }
}

extension SpeechModelProgress {
    init(_ s: SpeechModelStatus) {
        switch s {
        case .notDownloaded: self = .notDownloaded
        case .downloading(let fraction): self = .downloading(fraction: fraction)
        case .ready: self = .ready
        case .failed(let message): self = .failed(message: message)
        }
    }
}

// MARK: - The look

extension LookPlace {
    init(_ p: Place) {
        switch p {
        case .home: self = .home
        case .albums: self = .albums
        case .artists: self = .artists
        case .songs: self = .songs
        case .playlists: self = .playlists
        case .favourites: self = .favourites
        case .search: self = .search
        case .sources: self = .sources
        }
    }
}

extension LookHomeSection {
    init(_ s: HomeSection) {
        switch s {
        case .summary: self = .summary
        case .recentlyAdded: self = .recentlyAdded
        case .recentlyPlayed: self = .recentlyPlayed
        case .mostPlayed: self = .mostPlayed
        case .favourites: self = .favourites
        }
    }
}

extension LookTypeface {
    init(_ t: Typeface) {
        switch t {
        case .system: self = .system
        case .rounded: self = .rounded
        case .serif: self = .serif
        case .mono: self = .mono
        }
    }
}

extension LookLyricsWeight {
    init(_ w: LyricsWeight) {
        switch w {
        case .regular: self = .regular
        case .medium: self = .medium
        case .semibold: self = .semibold
        case .bold: self = .bold
        case .heavy: self = .heavy
        }
    }

    var ffi: LyricsWeight {
        switch self {
        case .regular: return .regular
        case .medium: return .medium
        case .semibold: return .semibold
        case .bold: return .bold
        case .heavy: return .heavy
        }
    }
}

extension LookHighlight {
    init(_ h: LyricsHighlight) {
        switch h {
        case .artwork: self = .artwork
        case .accent: self = .accent
        case .custom(let rgb): self = .custom(rgb: rgb)
        }
    }

    var ffi: LyricsHighlight {
        switch self {
        case .artwork: return .artwork
        case .accent: return .accent
        case .custom(let rgb): return .custom(rgb: rgb)
        }
    }
}

extension LookState {
    init(_ l: LookSnapshot) {
        let density: LookDensity
        switch l.density {
        case .compact: density = .compact
        case .standard: density = .standard
        case .roomy: density = .roomy
        }
        let layout: LookNowPlayingLayout
        switch l.nowPlaying {
        case .stage: layout = .stage
        case .artwork: layout = .artwork
        case .lyrics: layout = .lyrics
        }
        let mini: LookMiniPlayerStyle
        switch l.miniPlayer {
        case .bar: mini = .bar
        case .compact: mini = .compact
        case .floating: mini = .floating
        }
        self.init(version: l.version, cornerScale: l.cornerScale, glass: l.glass, aurora: l.aurora,
                  typeface: LookTypeface(l.typeface), textScale: l.textScale, density: density,
                  lyricsWeight: LookLyricsWeight(l.lyricsWeight), lyricsHighlight: LookHighlight(l.lyricsHighlight),
                  sidebar: l.sidebar.map(LookPlace.init),
                  home: l.home.map(LookHomeSection.init), nowPlaying: layout, miniPlayer: mini,
                  customized: l.customized, plugin: l.plugin, fontFamily: l.fontFamily,
                  glassStyle: GlassStyleOption(l.glassStyle), glassRecipe: GlassStyleRecipe(l.glassRecipe),
                  backdrop: BackdropOption(l.backdrop), fluid: l.fluid.map(FluidBackdropSpec.init),
                  vinyl: l.vinyl, miniWindow: MiniWindowSpec(l.miniWindow),
                  shortcuts: l.shortcuts.map(CommandKeys.init), lyricsTypeface: LookTypeface(l.lyricsTypeface),
                  lyricsFontFamily: l.lyricsFontFamily)
    }
}

// MARK: - Shortcut keys (ADR-0052)

extension KeyCommand {
    init(_ c: ShortcutCommand) {
        switch c {
        case .playPause: self = .playPause
        case .stop: self = .stop
        case .next: self = .next
        case .previous: self = .previous
        case .skipForward: self = .skipForward
        case .skipBack: self = .skipBack
        case .volumeUp: self = .volumeUp
        case .volumeDown: self = .volumeDown
        case .mute: self = .mute
        case .shuffle: self = .shuffle
        case .repeat: self = .repeat
        case .like: self = .like
        case .nowPlaying: self = .nowPlaying
        case .lyrics: self = .lyrics
        case .queue: self = .queue
        case .translations: self = .translations
        case .desktopLyrics: self = .desktopLyrics
        case .miniPlayer: self = .miniPlayer
        case .refresh: self = .refresh
        case .home: self = .home
        case .forYou: self = .forYou
        case .albums: self = .albums
        case .artists: self = .artists
        case .songs: self = .songs
        case .playlists: self = .playlists
        case .favourites: self = .favourites
        case .downloads: self = .downloads
        case .search: self = .search
        case .sources: self = .sources
        case .settings: self = .settings
        case .back: self = .back
        }
    }

    var ffi: ShortcutCommand {
        switch self {
        case .playPause: return .playPause
        case .stop: return .stop
        case .next: return .next
        case .previous: return .previous
        case .skipForward: return .skipForward
        case .skipBack: return .skipBack
        case .volumeUp: return .volumeUp
        case .volumeDown: return .volumeDown
        case .mute: return .mute
        case .shuffle: return .shuffle
        case .repeat: return .repeat
        case .like: return .like
        case .nowPlaying: return .nowPlaying
        case .lyrics: return .lyrics
        case .queue: return .queue
        case .translations: return .translations
        case .desktopLyrics: return .desktopLyrics
        case .miniPlayer: return .miniPlayer
        case .refresh: return .refresh
        case .home: return .home
        case .forYou: return .forYou
        case .albums: return .albums
        case .artists: return .artists
        case .songs: return .songs
        case .playlists: return .playlists
        case .favourites: return .favourites
        case .downloads: return .downloads
        case .search: return .search
        case .sources: return .sources
        case .settings: return .settings
        case .back: return .back
        }
    }
}

extension KeyChord {
    init(_ c: ShortcutChord) {
        self.init(caps: c.caps, text: c.text, ctrl: c.ctrl, cmd: c.cmd, alt: c.alt, shift: c.shift, key: c.key,
                  whileTyping: c.whileTyping)
    }
}

extension CommandKeys {
    init(_ s: Shortcut) {
        self.init(command: KeyCommand(s.command), chords: s.chords.map(KeyChord.init), changed: s.changed)
    }
}

extension ReportedKey {
    var ffi: PressedKey {
        PressedKey(ctrl: ctrl, cmd: cmd, alt: alt, shift: shift, key: key, shifted: shifted, latin: latin)
    }
}

extension KeySetting {
    init(_ r: ShortcutRow) {
        self.init(setting: r.setting, keys: CommandKeys(r.shortcut))
    }
}

extension KeyChoice {
    var ffi: ShortcutChoice {
        switch self {
        case .press(let key): return .press(key: key.ffi)
        case .noKey: return .noKey
        case .reset: return .reset
        }
    }
}

extension KeyChange {
    init(_ c: ShortcutChange) {
        self.init(setting: c.setting, value: c.value)
    }
}

extension KeyRefusal {
    init(_ r: ShortcutRefusal) {
        switch r {
        case .unknownKey: self = .unknownKey
        case .textEditing: self = .textEditing
        case .navigation: self = .navigation
        case .system: self = .system
        case .browser: self = .browser
        case .app: self = .app
        }
    }
}

extension KeyAnswer {
    init(_ a: ShortcutAnswer) {
        switch a {
        case .waiting: self = .waiting
        case .cancelled: self = .cancelled
        case .done(let changes): self = .done(changes.map(KeyChange.init))
        case .inUse(let chord, let by, let changes):
            self = .inUse(KeyChord(chord), by: KeyCommand(by), changes.map(KeyChange.init))
        case .refused(let chord, let reason): self = .refused(chord.map(KeyChord.init), KeyRefusal(reason))
        }
    }
}

// MARK: - Discover, details, comments, covers

extension DiscoverAnswer {
    init(_ d: DiscoverPage) {
        self.init(request: d.request, source: d.source, shelves: d.shelves.map { shelf -> DiscoverShelf in
            let layout: ShelfLayout
            switch shelf.style {
            case .row: layout = .row
            case .grid: layout = .grid
            case .chart: layout = .chart
            }
            return DiscoverShelf(id: shelf.id, title: shelf.title, layout: layout,
                                 items: shelf.items.map(SourceResult.init), more: shelf.more)
        }, error: d.error)
    }
}

extension DetailFactKey {
    init(_ k: FactKey) {
        switch k {
        case .version: self = .version
        case .genre: self = .genre
        case .language: self = .language
        case .released: self = .released
        case .label: self = .label
        case .composer: self = .composer
        case .lyricist: self = .lyricist
        case .arranger: self = .arranger
        case .producer: self = .producer
        case .popularity: self = .popularity
        case .quality: self = .quality
        case .isrc: self = .isrc
        case .disc: self = .disc
        case .track: self = .track
        case .other(let label): self = .other(label: label)
        }
    }
}

extension DetailsAnswer {
    init(_ d: DetailsPage) {
        self.init(
            request: d.request,
            item: ItemReference(d.item),
            title: d.title,
            subtitle: d.subtitle,
            notes: d.description,
            image: d.image.map(ArtworkLocation.init),
            facts: d.facts.map { DetailFact(key: DetailFactKey($0.key), value: $0.value) },
            technical: d.technical.map { t in
                TechnicalFacts(
                    format: AudioQuality(t.format),
                    container: t.container,
                    fileSizeBytes: t.fileSizeBytes,
                    durationMs: t.durationMs,
                    replayGain: t.replaygain.map {
                        ReplayGainInfo(trackGainDb: $0.trackGainDb, trackPeak: $0.trackPeak,
                                       albumGainDb: $0.albumGainDb, albumPeak: $0.albumPeak)
                    },
                    path: t.path
                )
            },
            commentCount: d.commentCount,
            attribution: d.attribution,
            error: d.error
        )
    }
}

extension SourceComment {
    init(_ c: CommentEntry) {
        self.init(id: c.id, author: c.author, avatar: c.avatar.map(ArtworkLocation.init), text: c.text,
                  likes: c.likes, timeMs: c.timeMs, replies: c.replies)
    }
}

extension CommentsAnswer {
    init(_ c: CommentsPage) {
        self.init(request: c.request, item: ItemReference(c.item), hot: c.hot.map(SourceComment.init),
                  comments: c.comments.map(SourceComment.init), total: c.total, next: c.next,
                  attribution: c.attribution, error: c.error)
    }
}

// MARK: - Snapshot, events, commands

extension CoreState {
    init(_ s: Snapshot) {
        self.init(playback: PlaybackState(s.playback), queue: QueueState(s.queue),
                  nowPlaying: s.nowPlaying.map(NowPlayingInfo.init), lyrics: s.lyrics.map(LyricsState.init),
                  theme: s.theme.map(ThemeState.init), libraryRevision: s.libraryRevision,
                  scanning: s.scanning, settings: AppSettings(s.settings), devices: DevicesState(s.devices),
                  sources: SourcesState(s.sources), muted: s.muted, remote: RemoteSession(s.remote),
                  aiLyrics: AiLyricsState(s.aiLyrics), look: LookState(s.look), pro: ProState(s.pro),
                  update: UpdateState(s.update), sourceLibrary: SourceLibraryState(s.sourceLibrary),
                  downloads: DownloadsState(s.downloads), aiSorting: AiSortingState(s.aiSorting),
                  radio: RadioState(s.radio), trial: TrialState(s.trial))
    }
}

extension RadioState {
    init(_ r: RadioSnapshot) {
        self.init(version: r.version, on: r.on, seeds: r.seeds, finding: r.finding)
    }
}

extension TrialState {
    init(_ t: TrialSnapshot) {
        self.init(version: t.version, active: t.active, changes: t.changes.map(TrialChangeKind.init),
                  plugin: t.plugin, pluginSettingsJSON: t.pluginSettingsJson, needsPro: t.needsPro,
                  keeping: t.keeping)
    }
}

extension TrialChangeKind {
    init(_ c: TrialChange) {
        switch c {
        case .theme: self = .theme
        case .accent: self = .accent
        case .transparency: self = .transparency
        case .glassStyle: self = .glassStyle
        case .panelMaterial: self = .panelMaterial
        case .backdrop: self = .backdrop
        case .fluidMotion: self = .fluidMotion
        case .lyricsSize: self = .lyricsSize
        case .lyricsAlign: self = .lyricsAlign
        case .translation: self = .translation
        case .romanization: self = .romanization
        case .lyricsBar: self = .lyricsBar
        case .lyricsGradual: self = .lyricsGradual
        case .lyricsFont: self = .lyricsFont
        case .lyricsWeight: self = .lyricsWeight
        case .lyricsColour: self = .lyricsColour
        case .wordByWord: self = .wordByWord
        case .navigation: self = .navigation
        case .homeLayout: self = .homeLayout
        case .plugin: self = .plugin
        }
    }
}

extension CoreEvent {
    init(_ e: Event) {
        switch e {
        case .playback(let snapshot): self = .playback(PlaybackState(snapshot))
        case .queue(let snapshot): self = .queue(QueueState(snapshot))
        case .nowPlaying(let snapshot): self = .nowPlaying(snapshot.map(NowPlayingInfo.init))
        case .lyrics(let snapshot): self = .lyrics(LyricsState(snapshot))
        case .theme(let snapshot): self = .theme(ThemeState(snapshot))
        case .scan(let status): self = .scan(ScanState(status))
        case .libraryChanged(let revision): self = .libraryChanged(revision: revision)
        case .playlistCreated(let request, let id): self = .playlistCreated(request: request, id: id)
        case .settings(let snapshot): self = .settings(AppSettings(snapshot))
        case .devices(let snapshot): self = .devices(DevicesState(snapshot))
        case .sources(let snapshot): self = .sources(SourcesState(snapshot))
        case .remote(let snapshot): self = .remote(RemoteSession(snapshot))
        case .auth(let update): self = .signIn(SignInUpdate(update))
        case .searchResults(let update): self = .searchResults(SearchBatch(update))
        case .browsePage(let update): self = .browsePage(BrowseBatch(update))
        case .buffering(let uid, let buffering): self = .buffering(uid: uid, buffering: buffering)
        case .commandFailed(let id, let error): self = .commandFailed(id: id, message: error)
        case .error(let message): self = .error(message)
        case .aiLyrics(let snapshot): self = .aiLyrics(AiLyricsState(snapshot))
        case .look(let snapshot): self = .look(LookState(snapshot))
        case .pro(let snapshot): self = .pro(ProState(snapshot))
        case .update(let snapshot): self = .update(UpdateState(snapshot))
        case .discover(let page): self = .discover(DiscoverAnswer(page))
        case .details(let page): self = .details(DetailsAnswer(page))
        case .comments(let page): self = .comments(CommentsAnswer(page))
        case .artwork(let ready): self = .artwork(ArtworkFetched(url: ready.url, sizePx: ready.sizePx, path: ready.path))
        case .searchPage(let page): self = .searchPage(SearchPageBatch(page))
        case .sourceLibrary(let snapshot): self = .sourceLibrary(SourceLibraryState(snapshot))
        case .sourceLibraryPage(let page): self = .sourceLibraryPage(SourceLibraryPageBatch(page))
        case .downloads(let snapshot): self = .downloads(DownloadsState(snapshot))
        case .playlistImport(let update): self = .playlistImport(PlaylistImportProgress(update))
        case .forYou(let snapshot): self = .forYou(ForYouState(snapshot))
        case .aiSorting(let snapshot): self = .aiSorting(AiSortingState(snapshot))
        case .radio(let snapshot): self = .radio(RadioState(snapshot))
        case .refreshed(let request, let error): self = .refreshed(request: request, error: error)
        case .collectionLoading(let update): self = .collectionLoading(CollectionLoadingProgress(update))
        case .trial(let snapshot): self = .trial(TrialState(snapshot))
        }
    }
}

extension SortingGroupBy {
    init(_ g: GroupBy) {
        switch g {
        case .language: self = .language
        case .singer: self = .singer
        case .style: self = .style
        case .mood: self = .mood
        }
    }

    var ffi: GroupBy {
        switch self {
        case .language: return .language
        case .singer: return .singer
        case .style: return .style
        case .mood: return .mood
        }
    }
}

extension CollectionReference {
    /// A grouping's collection as the app names it; nil for one it has no name for.
    init?(_ c: JellyfeshFFI.Collection) {
        switch c {
        case .playlist(let id): self = .playlist(id: id)
        case .source(let plugin, let id, let kind): self = .source(plugin: plugin, id: id, kind: ResultKind(kind))
        case .album(let id): self = .album(id: id)
        case .artist(let id): self = .artist(id: id)
        case .favorites: self = .favorites
        case .tracks(let tracks): self = .tracks(tracks.map(TrackReference.init))
        case .likedSongs(let plugin): self = .likedSongs(plugin: plugin)
        default: return nil
        }
    }
}

extension AiSortingState {
    init(_ s: AiSortingSnapshot) {
        var needs: [SortingGroupBy: SortingNeed] = [:]
        for facet in s.facets {
            let need: SortingNeed
            switch facet.need {
            case .nothing: need = .nothing
            case .pro: need = .pro
            case .model(let id, let name, let bytes): need = .model(id: id, name: name, bytes: bytes)
            case .unavailable(let reason): need = .unavailable(reason: reason)
            }
            needs[SortingGroupBy(facet.by)] = need
        }
        let models = s.models.map { model -> TextModelInfo in
            let progress: TextModelProgress
            switch model.state {
            case .notDownloaded: progress = .notDownloaded
            case .downloading(let fraction): progress = .downloading(fraction: fraction)
            case .ready: progress = .ready
            case .failed(let message): progress = .failed(message)
            }
            return TextModelInfo(id: model.id, name: model.name, bytes: model.bytes, progress: progress,
                                 facts: ModelFacts(keptBytes: model.keptBytes,
                                                   strength: model.note.map(ModelStrength.init),
                                                   memoryBytes: model.memoryBytes, languages: model.languages,
                                                   language: model.language, recommended: model.recommended,
                                                   inUse: model.inUse, next: model.next))
        }
        let grouping = s.grouping.map { g -> SongGrouping in
            let phase: GroupingPhase
            switch g.state {
            case .running(let progress): phase = .running(progress: progress)
            case .done: phase = .done
            case .failed(let message): phase = .failed(message)
            case .cancelled: phase = .cancelled
            }
            return SongGrouping(id: g.id, collection: CollectionReference(g.collection), by: SortingGroupBy(g.by),
                                phase: phase, canSortPlaylist: g.canSortPlaylist, canMakePlaylists: g.canMakePlaylists,
                                groups: g.groups.map { group in
                                    SortedGroup(key: group.key, name: group.name, songs: group.songs.map { song in
                                        SortedSong(position: song.position, track: TrackReference(song.track),
                                                   entry: song.entry, guessed: song.basis == .model)
                                    })
                                })
        }
        self.init(version: s.version, available: s.available, plugin: s.plugin, engine: s.engine, needs: needs,
                  models: models, grouping: grouping)
    }
}

extension PlaylistImportProgress {
    init(_ u: PlaylistImportUpdate) {
        self.init(request: u.request, name: u.name, total: u.total, done: u.done, found: u.found,
                  searching: u.searching, finished: u.finished, playlist: u.playlist,
                  missing: u.missing.map { MissingImportSong(title: $0.title, artist: $0.artist) })
    }
}

extension ForYouState {
    init(_ s: ForYouSnapshot) {
        self.init(version: s.version,
                  sources: s.sources.map { source in
                      ForYouSourceShelf(plugin: source.plugin, name: source.name, attribution: source.attribution,
                                        items: source.items.map(SourceResult.init),
                                        refreshedAtMs: source.refreshedAtMs, loading: source.loading,
                                        error: source.error)
                  },
                  because: s.because.map { BecauseYouPlayedShelf(artist: $0.artist, items: $0.items.map(SourceResult.init)) },
                  becauseLoading: s.becauseLoading, becauseRefreshedAtMs: s.becauseRefreshedAtMs)
    }
}

extension CoreCommand {
    var ffi: Command {
        switch self {
        case .play: return .play
        case .pause: return .pause
        case .togglePlayPause: return .togglePlayPause
        case .stop: return .stop
        case .next: return .next
        case .previous: return .previous
        case .seek(let positionMs): return .seek(positionMs: positionMs)
        case .setVolume(let volume): return .setVolume(volume: volume)
        case .setMuted(let muted): return .setMuted(muted: muted)
        case .playTracks(let tracks, let start): return .playTracks(tracks: tracks.map(\.ffi), start: start)
        case .playCollection(let collection, let start, let shuffle):
            return .playCollection(collection: collection.ffi, start: start, shuffle: shuffle)
        case .enqueue(let tracks, let playNext): return .enqueue(tracks: tracks.map(\.ffi), playNext: playNext)
        case .enqueueCollection(let collection, let playNext):
            return .enqueueCollection(collection: collection.ffi, playNext: playNext)
        case .removeFromQueue(let uid): return .removeFromQueue(uid: uid)
        case .moveInQueue(let uid, let to): return .moveInQueue(uid: uid, to: to)
        case .jumpTo(let uid): return .jumpTo(uid: uid)
        case .clearQueue: return .clearQueue
        case .setShuffle(let on): return .setShuffle(on: on)
        case .setRepeat(let mode): return .setRepeat(mode: mode.ffi)
        case .setSettings(let settings): return .setSettings(settings: settings.ffi)
        case .setProxyPassword(let password): return .setProxyPassword(password: password)
        case .setEq(let eq): return .setEq(eq: eq.ffi)
        case .setReplayGain(let mode, let preampDb): return .setReplayGain(mode: mode.ffi, preampDb: preampDb)
        case .setCrossfade(let crossfade): return .setCrossfade(crossfade: crossfade.ffi)
        case .setOutputDevice(let name): return .setOutputDevice(name: name)
        case .refreshDevices: return .refreshDevices
        case .addRoot(let path): return .addRoot(path: path)
        case .removeRoot(let path): return .removeRoot(path: path)
        case .rescan: return .rescan
        case .createPlaylist(let name, let tracks): return .createPlaylist(name: name, tracks: tracks.map(\.ffi))
        case .renamePlaylist(let id, let name): return .renamePlaylist(id: id, name: name)
        case .deletePlaylist(let id): return .deletePlaylist(id: id)
        case .addToPlaylist(let id, let tracks): return .addToPlaylist(id: id, tracks: tracks.map(\.ffi))
        case .addCollectionToPlaylist(let id, let collection):
            return .addCollectionToPlaylist(id: id, collection: collection.ffi)
        case .removeFromPlaylist(let id, let entries): return .removeFromPlaylist(id: id, entries: entries)
        case .movePlaylistEntry(let id, let entry, let to): return .movePlaylistEntry(id: id, entry: entry, to: to)
        case .importPlaylist(let path): return .importPlaylist(path: path)
        case .cancelPlaylistImport(let request): return .cancelPlaylistImport(request: request)
        case .setFavorite(let track, let favorite): return .setFavorite(track: track.ffi, favorite: favorite)
        case .installPlugin(let path): return .installPlugin(path: path)
        case .uninstallPlugin(let id): return .uninstallPlugin(id: id)
        case .setPluginEnabled(let id, let enabled): return .setPluginEnabled(id: id, enabled: enabled)
        case .setPluginSettings(let id, let json): return .setPluginSettings(id: id, settingsJson: json)
        case .allowCommunityPlugins: return .allowCommunityPlugins
        case .beginLogin(let plugin, let method): return .beginLogin(plugin: plugin, method: method.ffi)
        case .connectSource(let preset, let address, let method):
            return .connectSource(preset: preset, address: address, method: method.ffi)
        case .submitLogin(let plugin, let flow, let fields): return .submitLogin(plugin: plugin, flow: flow, fields: fields)
        case .cancelLogin(let plugin, let flow): return .cancelLogin(plugin: plugin, flow: flow)
        case .logout(let plugin): return .logout(plugin: plugin)
        case .addAccount(let plugin, let method): return .addAccount(plugin: plugin, method: method.ffi)
        case .switchAccount(let plugin, let account): return .switchAccount(plugin: plugin, account: account)
        case .signOutAccount(let plugin, let account): return .signOutAccount(plugin: plugin, account: account)
        case .search(let query, let area): return .search(query: query, scope: area.ffi)
        case .browse(let plugin, let node, let page): return .browse(plugin: plugin, node: node, page: page)
        case .remote(let request): return .remote(action: request.ffi)
        case .resetPluginSettings(let plugin): return .resetPluginSettings(plugin: plugin)
        case .makeLyrics(let song): return .makeLyrics(song: song.ffi)
        case .cancelLyrics(let job): return .cancelLyrics(job: job)
        case .deleteMadeLyrics(let song): return .deleteMadeLyrics(song: song.ffi)
        case .allowAudioUpload(let plugin, let origin): return .allowAudioUpload(plugin: plugin, origin: origin)
        case .revokeAudioUpload(let plugin, let origin): return .revokeAudioUpload(plugin: plugin, origin: origin)
        case .chooseSpeechModel(let id): return .chooseSpeechModel(id: id)
        case .downloadSpeechModel(let id): return .downloadSpeechModel(id: id)
        case .cancelSpeechModelDownload(let id): return .cancelSpeechModelDownload(id: id)
        case .deleteSpeechModel(let id): return .deleteSpeechModel(id: id)
        case .enterCode(let code): return .enterCode(code: code)
        case .removeCode: return .removeCode
        case .checkCode: return .checkCode
        case .signInDevice: return .signInDevice
        case .putOffSignIn: return .putOffSignIn
        case .lookForAccounts: return .lookForAccounts
        case .signInAccount(let name, let password, let insteadOf):
            return .signInAccount(name: name, password: password, insteadOf: insteadOf)
        case .makeAccount(let name, let password, let code):
            return .makeAccount(name: name, password: password, code: code)
        case .leaveAccount: return .leaveAccount
        case .changeAccountPassword(let current, let new):
            return .changeAccountPassword(current: current, new: new)
        case .loadAccountDevices: return .loadAccountDevices
        case .signOutAccountDevices(let device): return .signOutAccountDevices(device: device)
        case .deleteAccount(let password): return .deleteAccount(password: password)
        case .forgetAccountRefusal: return .forgetAccountError
        case .checkForUpdates: return .checkForUpdates
        case .discover(let source): return .discover(source: source)
        case .details(let item): return .details(item: item.ffi)
        case .comments(let item, let page): return .comments(item: item.ffi, page: page)
        case .setNetworkState(let online, let metered): return .setNetworkState(online: online, metered: metered)
        case .searchMore(let plugin, let kind, let cursor):
            return .searchMore(plugin: plugin, kind: kind.ffi, cursor: cursor)
        case .refreshSourceLibrary(let plugin): return .refreshSourceLibrary(plugin: plugin)
        case .refreshForYou(let plugin): return .refreshForYou(plugin: plugin)
        case .startRadio: return .startRadio
        case .stopRadio: return .stopRadio
        case .groupSongs(let collection, let by): return .groupSongs(collection: collection.ffi, by: by.ffi)
        case .cancelGrouping: return .cancelGrouping
        case .sortPlaylistByGroups(let id): return .sortPlaylistByGroups(id: id)
        case .makeGroupPlaylists(let names):
            return .makeGroupPlaylists(names: names.map { GroupName(group: $0.group, name: $0.name) })
        case .chooseTextModel(let id): return .chooseTextModel(id: id)
        case .downloadTextModel(let id): return .downloadTextModel(id: id)
        case .cancelTextModelDownload(let id): return .cancelTextModelDownload(id: id)
        case .deleteTextModel(let id): return .deleteTextModel(id: id)
        case .clearSortingResults: return .clearSortingResults
        case .sourceLibraryMore(let plugin, let part, let cursor):
            return .sourceLibraryMore(plugin: plugin, part: part.ffi, cursor: cursor)
        case .savePlaylistCopy(let plugin, let id, let name): return .savePlaylistCopy(plugin: plugin, id: id, name: name)
        case .download(let request, let choices): return .download(target: request.ffi, choices: choices?.ffi)
        case .cancelDownload(let id): return .cancelDownload(id: id)
        case .retryDownload(let id): return .retryDownload(id: id)
        case .removeDownload(let id): return .removeDownload(id: id)
        case .removeAllDownloads: return .removeAllDownloads
        case .refresh(let target): return .refresh(page: target.ffi)
        case .cancelCollectionLoading(let request): return .cancelCollectionLoading(request: request)
        case .trySettings(let settings): return .trySettings(settings: settings.ffi)
        case .tryPluginSettings(let id, let json): return .tryPluginSettings(id: id, settingsJson: json)
        case .keepTrial: return .keepTrial
        case .undoTrial: return .undoTrial
        }
    }
}

extension CoreClientError {
    init(_ error: Error) {
        guard let ffi = error as? CoreFfiError else {
            self = .core(String(describing: error))
            return
        }
        // UniFFI flat errors keep the Rust variant names (`CoreFfiError.NotAvailable(message:)`).
        switch ffi {
        case .Core(let message): self = .core(message)
        case .NotAvailable(let message): self = .notAvailable(message)
        case .ShutDown: self = .shutDown
        case .InvalidArgument(let message): self = .invalidArgument(message)
        }
    }
}
