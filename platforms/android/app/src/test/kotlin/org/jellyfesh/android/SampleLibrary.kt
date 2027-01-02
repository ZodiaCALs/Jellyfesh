package org.jellyfesh.android

import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.util.zip.CRC32
import java.util.zip.DeflaterOutputStream
import kotlin.math.roundToInt
import kotlin.math.sqrt
import org.jellyfesh.logic.core.Album
import org.jellyfesh.logic.core.AlbumSort
import org.jellyfesh.logic.core.Appearance
import org.jellyfesh.logic.core.Artist
import org.jellyfesh.logic.core.ArtistLink
import org.jellyfesh.logic.core.ArtworkRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreClient
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.CoreSnapshot
import org.jellyfesh.logic.core.DeviceInfo
import org.jellyfesh.logic.core.DevicesSnapshot
import org.jellyfesh.logic.core.EqPreset
import org.jellyfesh.logic.core.HistoryEntry
import org.jellyfesh.logic.core.ItemRef
import org.jellyfesh.logic.core.LibraryRevisions
import org.jellyfesh.logic.core.LibraryStats
import org.jellyfesh.logic.core.LyricsSnapshot
import org.jellyfesh.logic.core.LyricsSource
import org.jellyfesh.logic.core.MiniPlayerLayout
import org.jellyfesh.logic.core.MiniWindow
import org.jellyfesh.logic.core.NameEdit
import org.jellyfesh.logic.core.NowPlaying
import org.jellyfesh.logic.core.PlaybackAnchor
import org.jellyfesh.logic.core.PlaybackSnapshot
import org.jellyfesh.logic.core.PlaylistEntry
import org.jellyfesh.logic.core.PlaylistSummary
import org.jellyfesh.logic.core.QueueItem
import org.jellyfesh.logic.core.QueueSnapshot
import org.jellyfesh.logic.core.RepeatMode
import org.jellyfesh.logic.core.SearchResults
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.ShownTemplate
import org.jellyfesh.logic.core.SourcesSnapshot
import org.jellyfesh.logic.core.Status
import org.jellyfesh.logic.core.StoreEntitlement
import org.jellyfesh.logic.core.Theme
import org.jellyfesh.logic.core.ThemeSnapshot
import org.jellyfesh.logic.core.Track
import org.jellyfesh.logic.core.TrackInfo
import org.jellyfesh.logic.core.TrackQuery
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.core.TrackRow
import org.jellyfesh.logic.theme.FallbackTheme
import org.jellyfesh.logic.time.DrawClock

/** What a picture shows of the song and the settings; the library is always the same. */
internal data class SampleState(
    val lyrics: SampleSong = SampleLyrics.byLine,
    val positionMs: Long = 9_400,
    /** Paused, the song stays where it is: a picture in the middle of a word. */
    val playing: Boolean = true,
    // The pictures show the app with its guides closed (ADR-0042, ADR-0048).
    val settings: Settings = Settings(welcomeSeen = true, pluginGuideSeen = true),
    /** Whatever else a picture needs from the core: a look, sources, Pro. */
    val more: (CoreSnapshot) -> CoreSnapshot = { it },
)

/**
 * The invented library the screenshots show, as a core would answer it: two artists and six albums
 * (the web mock servers' two and four more, as in the macOS and Windows screenshots), the first
 * album's first song playing as [state] says, and a backdrop and Blurred Cover made from its
 * cover's colours in place of the core's bake.
 */
internal class SampleLibrary(media: File, private val now: () -> Long) : CoreClient {
    data class SampleAlbum(val id: Long, val title: String, val artist: String, val year: Int, val from: IntArray, val to: IntArray, val tracks: List<String>)

    companion object {
        val ALBUMS = listOf(
            SampleAlbum(1, "Slow Tide", "Glass Harbour", 2025, intArrayOf(38, 132, 160), intArrayOf(22, 40, 92), listOf("Morning Harbour", "Rope and Mast", "Lanterns", "Still Water")),
            SampleAlbum(2, "Paper Lanterns", "Tidal Choir", 2024, intArrayOf(236, 132, 104), intArrayOf(104, 60, 152), listOf("Night Ferry", "海の灯", "Salt Road")),
            SampleAlbum(3, "Harbour Lights", "Glass Harbour", 2023, intArrayOf(120, 190, 140), intArrayOf(24, 70, 80), listOf("Every Rope and Mast", "Low Water")),
            SampleAlbum(4, "Weathervane", "Tidal Choir", 2022, intArrayOf(230, 200, 120), intArrayOf(150, 70, 60), listOf("North Quay", "Gull Circles")),
            SampleAlbum(5, "Blue Hours", "Glass Harbour", 2021, intArrayOf(110, 140, 230), intArrayOf(40, 30, 110), listOf("Sounding", "Abyssal Plain")),
            SampleAlbum(6, "Cedar and Salt", "Tidal Choir", 2020, intArrayOf(200, 120, 170), intArrayOf(60, 40, 90), listOf("Paper Boats", "Lighthouse Keeper")),
        )
        private const val UID = 7L
    }

    /** What the next [snapshot] says is playing, and with which settings. */
    var state = SampleState()
    private var version = 0L

    private val covers = mutableMapOf<Long, String>()
    private val tracks = mutableListOf<Track>()
    private val backdrops: List<String>

    init {
        media.mkdirs()
        var next = 1L
        for (album in ALBUMS) {
            val cover = File(media, "cover-${album.id}.png")
            cover.writeBytes(gradientPng(512, album.from, album.to, disc = true))
            covers[album.id] = cover.path
            album.tracks.forEachIndexed { index, title ->
                tracks += Track(
                    id = next++, path = "/Music/${album.artist}/${album.title}/${index + 1} $title.flac", title = title,
                    artist = album.artist, album = album.title, albumArtist = album.artist, albumId = album.id,
                    trackNo = index + 1, discNo = null, year = album.year, genre = null,
                    durationMs = 180_000L + 17_000L * index, sampleRate = 44_100, channels = 2, bitDepth = 16,
                    codec = "FLAC", artworkHash = "cover-${album.id}",
                )
            }
        }
        val first = ALBUMS[0]
        fun toned(c: IntArray, toward: Int, amount: Float) = IntArray(3) { (c[it] + (toward - c[it]) * amount).roundToInt() }
        backdrops = listOf(
            Triple("backdrop-light", 256, gradientPng(256, toned(first.from, 240, 0.78f), toned(first.to, 232, 0.72f), disc = false)),
            Triple("backdrop-dark", 256, gradientPng(256, toned(first.from, 14, 0.62f), toned(first.to, 10, 0.5f), disc = false)),
            Triple("blurred-light", 96, gradientPng(96, toned(first.from, 245, 0.55f), toned(first.to, 235, 0.5f), disc = true)),
            Triple("blurred-dark", 96, gradientPng(96, toned(first.from, 12, 0.45f), toned(first.to, 8, 0.35f), disc = true)),
        ).map { (name, _, bytes) -> File(media, "$name.png").apply { writeBytes(bytes) }.path }
    }

    private val albums: List<Album> get() = ALBUMS.map { Album(it.id, it.title, it.artist, it.year, it.tracks.size, "cover-${it.id}") }
    private val favourites = setOf<TrackRef>(TrackRef.Library(1), TrackRef.Library(6))
    private val rows: List<TrackRow>
        get() = tracks.take(6).map { t ->
            TrackRow(TrackRef.Library(t.id), t.title, t.artist, t.album, t.durationMs, null, t.artworkHash, TrackRef.Library(t.id) in favourites, false)
        }
    private val upNext: List<QueueItem> get() = tracks.drop(1).take(8).mapIndexed { i, t -> QueueItem(UID + 1 + i, TrackRef.Library(t.id)) }

    override fun send(command: Command): Long = 1

    override fun snapshot(): CoreSnapshot {
        val song = tracks[0]
        val durationUs = (song.durationMs ?: 0) * 1_000
        version++
        val snapshot = CoreSnapshot(
            playback = PlaybackSnapshot.Initial.copy(
                version = version, status = if (state.playing) Status.Playing else Status.Paused, volume = 0.7f,
                anchor = PlaybackAnchor(version, state.positionMs * 1_000, now(), if (state.playing) 1f else 0f, durationUs),
            ),
            queue = QueueSnapshot(version, 1 + upNext.size, 0, QueueItem(UID, TrackRef.Library(song.id)), false, RepeatMode.All, upNext),
            nowPlaying = NowPlaying(
                UID, TrackRef.Library(song.id), song.path, song.title, song.artist, song.album, song.durationMs,
                ArtworkRef.File(covers.getValue(1)), TrackInfo("FLAC", 44_100, 2, durationUs, true, null, 16),
                artists = listOf(ArtistLink(song.artist.orEmpty(), ItemRef.Artist(1))), albumPage = ItemRef.Album(1),
            ),
            lyrics = LyricsSnapshot(UID, state.lyrics.doc, state.lyrics.timeline, LyricsSource.Sidecar("/Music/sample.lrc")),
            theme = ThemeSnapshot(
                UID, FallbackTheme.HUE, false,
                Theme(FallbackTheme.HUE, Appearance.Light, FallbackTheme.light),
                Theme(FallbackTheme.HUE, Appearance.Dark, FallbackTheme.dark),
                backdrops[0], backdrops[1], backdrops[2], backdrops[3],
            ),
            libraryRevision = 1,
            scanning = false,
            settings = state.settings,
            devices = DevicesSnapshot.Empty,
            sources = SourcesSnapshot.Empty,
            muted = false,
        )
        return state.more(snapshot)
    }

    private var listener: ((CoreEvent) -> Unit)? = null

    override fun setListener(listener: ((CoreEvent) -> Unit)?) {
        this.listener = listener
    }

    /** Says [event] as a core would. */
    fun say(event: CoreEvent) {
        listener?.invoke(event)
    }

    override fun albums(offset: Int, limit: Int): List<Album> = albums.drop(offset).take(limit)
    override fun albumsSorted(sort: AlbumSort, descending: Boolean, offset: Int, limit: Int): List<Album> = albums(offset, limit)
    override fun artists(offset: Int, limit: Int): List<Artist> =
        listOf(Artist(1, "Glass Harbour", tracks.count { it.artist == "Glass Harbour" }), Artist(2, "Tidal Choir", tracks.count { it.artist == "Tidal Choir" }))
            .drop(offset).take(limit)
    override fun tracks(query: TrackQuery): List<Track> =
        tracks.filter { query.albumId == null || it.albumId == query.albumId }.drop(query.offset).take(query.limit)
    override fun track(id: Long): Track? = tracks.firstOrNull { it.id == id }
    override fun albumTracks(albumId: Long): List<Track> = tracks.filter { it.albumId == albumId }
    override fun artistAlbums(artistId: Long): List<Album> = albums.filter { (it.albumArtist == "Glass Harbour") == (artistId == 1L) }
    override fun searchLibrary(text: String, limit: Int): SearchResults = SearchResults.Empty
    override fun recentlyAdded(limit: Int): List<Track> = tracks.take(limit)
    override fun recentlyPlayed(limit: Int): List<TrackRow> = rows.take(limit)
    override fun mostPlayed(limit: Int): List<TrackRow> = rows.reversed().take(limit)
    override fun playlists(): List<PlaylistSummary> = listOf(
        PlaylistSummary(1, "Evening Walk", 3, 624_000, 1_764_000_000_000, "cover-2"),
        PlaylistSummary(2, "Harbour Mornings", 2, 401_000, 1_763_000_000_000, "cover-1"),
    )
    override fun playlist(id: Long): PlaylistSummary? = playlists().firstOrNull { it.id == id }
    override fun playlistEntries(id: Long, offset: Int, limit: Int): List<PlaylistEntry> =
        rows.take(3).mapIndexed { i, row -> PlaylistEntry(i + 1L, i, row) }.drop(offset).take(limit)
    override fun exportPlaylist(id: Long, path: String) = Unit
    override fun favorites(offset: Int, limit: Int): List<TrackRow> = rows.filter { it.favorite }.drop(offset).take(limit)
    override fun isFavorite(track: TrackRef): Boolean = track in favourites
    override fun favoritesAmong(tracks: List<TrackRef>): List<Boolean> = tracks.map(::isFavorite)
    override fun artworkThumbnail(hash: String, sizePx: Int): String? = hash.removePrefix("cover-").toLongOrNull()?.let { covers[it] }
    override fun queueWindow(offset: Int, limit: Int): List<QueueItem> = upNext.drop(offset).take(limit)
    override fun history(): List<HistoryEntry> = emptyList()
    override fun roots(): List<String> = listOf("/Music")
    override fun stats(): LibraryStats =
        LibraryStats(1, tracks.size.toLong(), ALBUMS.size.toLong(), 2, ALBUMS.size.toLong(), tracks.sumOf { it.durationMs ?: 0 }, 412_000_000)
    override fun libraryRevisions(): LibraryRevisions = LibraryRevisions(1, 1, 1, 1, 1)
    override fun setLanguage(language: String) = Unit
    override fun setSystemProxies(proxiesFor: (url: String) -> List<String>) = Unit
    override fun proxyAddressOk(address: String): Boolean = ':' in address
    override fun localizedSettingsSchema(plugin: String, language: String): String? = null
    override fun sourceArtwork(url: String, sizePx: Int): String? = null
    override fun forgetSourceArtwork(url: String, sizePx: Int): Boolean = false
    override fun setStoreEntitlement(entitlement: StoreEntitlement) = Unit
    override fun outputDevices(): List<DeviceInfo> = emptyList()
    override fun eqPresets(): List<EqPreset> = emptyList()
    override fun libraryVersion(): String = "sample"
    /** Nearly the core's answer: the Card's lengths grow with its height, and the Cover is its picture. */
    override fun miniWindowSized(window: MiniWindow, width: Float, height: Float): MiniWindow {
        if (window.layout == MiniPlayerLayout.Cover) return window.copy(width = height, height = height, padding = 0f, cover = height, lyrics = false)
        val by = height / window.height
        return window.copy(
            width = width, height = height, padding = window.padding * by, endPadding = window.endPadding * by, cover = window.cover * by,
            coverCorner = window.coverCorner * by, gap = window.gap * by, title = window.title * by, second = window.second * by, lyric = window.lyric * by,
        )
    }
    override fun addressIsLocal(address: String): Boolean = false
    override fun downloadPreview(template: String): String = template
    // The screenshots never open the name picker: no parts and nothing to save.
    override fun downloadTemplate(template: String): ShownTemplate = ShownTemplate.NONE
    override fun editDownloadTemplate(template: String, edit: NameEdit): String = template
    override fun monotonicNowNs(): Long = now()
    override fun newDrawClock(): DrawClock = LinearClock()
    override fun shutdown() = Unit
}

/** A plain extrapolating clock, for anything that asks the sample core for one. */
private class LinearClock : DrawClock {
    private var anchor: PlaybackAnchor? = null

    override fun update(anchor: PlaybackAnchor, nowNs: Long) {
        this.anchor = anchor
    }

    override fun positionUs(nowNs: Long): Long {
        val a = anchor ?: return 0
        if (a.rate == 0f) return a.positionUs
        val position = a.positionUs + ((nowNs - a.anchorMonoNs) * a.rate / 1_000.0).toLong()
        return position.coerceIn(0, a.durationUs ?: Long.MAX_VALUE)
    }

    override val isRunning: Boolean get() = (anchor?.rate ?: 0f) > 0f

    override fun waitUntilNs(targetUs: Long, nowNs: Long): Long? {
        val a = anchor?.takeIf { it.rate > 0f } ?: return null
        val ahead = targetUs - positionUs(nowNs)
        return if (ahead <= 0) 0 else (ahead * 1_000 / a.rate).toLong()
    }
}

/** A square PNG: a diagonal gradient between two colours (0–255) with a soft light disc when [disc]. */
private fun gradientPng(size: Int, from: IntArray, to: IntArray, disc: Boolean): ByteArray {
    val raw = ByteArrayOutputStream()
    for (y in 0 until size) {
        raw.write(0)
        for (x in 0 until size) {
            val t = (x + y).toFloat() / (2 * (size - 1))
            val dx = x - size * 0.62f
            val dy = y - size * 0.38f
            val glow = if (disc) maxOf(0f, 1f - sqrt(dx * dx + dy * dy) / (size * 0.3f)) * 0.35f else 0f
            for (c in 0 until 3) {
                val base = from[c] + (to[c] - from[c]) * t
                raw.write((base + (255 - base) * glow).roundToInt().coerceIn(0, 255))
            }
        }
    }
    val pixels = ByteArrayOutputStream().also { out -> DeflaterOutputStream(out).use { it.write(raw.toByteArray()) } }.toByteArray()
    val png = ByteArrayOutputStream()
    png.write(byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A))
    fun chunk(type: String, data: ByteArray) {
        val body = type.toByteArray(Charsets.US_ASCII) + data
        val crc = CRC32().apply { update(body) }.value
        png.write(ByteBuffer.allocate(4).putInt(data.size).array())
        png.write(body)
        png.write(ByteBuffer.allocate(4).putInt(crc.toInt()).array())
    }
    chunk("IHDR", ByteBuffer.allocate(13).putInt(size).putInt(size).put(8).put(2).put(0).put(0).put(0).array())
    chunk("IDAT", pixels)
    chunk("IEND", ByteArray(0))
    return png.toByteArray()
}
