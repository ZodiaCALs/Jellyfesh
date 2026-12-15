package org.jellyfesh.android

import android.app.Application
import android.content.ComponentName
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.RoborazziTaskType
import com.github.takahirom.roborazzi.captureScreenRoboImage
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.time.Duration
import java.util.zip.CRC32
import java.util.zip.DeflaterOutputStream
import kotlin.math.roundToInt
import kotlin.math.sqrt
import kotlinx.coroutines.flow.MutableSharedFlow
import org.jellyfesh.android.ui.AppRoot
import org.jellyfesh.logic.core.Album
import org.jellyfesh.logic.core.AlbumSort
import org.jellyfesh.logic.core.Appearance
import org.jellyfesh.logic.core.Artist
import org.jellyfesh.logic.core.ArtworkRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreClient
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.CoreSnapshot
import org.jellyfesh.logic.core.DeviceInfo
import org.jellyfesh.logic.core.DevicesSnapshot
import org.jellyfesh.logic.core.EqPreset
import org.jellyfesh.logic.core.HistoryEntry
import org.jellyfesh.logic.core.LibraryStats
import org.jellyfesh.logic.core.LyricDoc
import org.jellyfesh.logic.core.LyricFormat
import org.jellyfesh.logic.core.LyricLine
import org.jellyfesh.logic.core.LyricsSnapshot
import org.jellyfesh.logic.core.LyricsSource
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
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.core.Theme
import org.jellyfesh.logic.core.ThemeSnapshot
import org.jellyfesh.logic.core.Timing
import org.jellyfesh.logic.core.Track
import org.jellyfesh.logic.core.TrackInfo
import org.jellyfesh.logic.core.TrackQuery
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.core.TrackRow
import org.jellyfesh.logic.lyrics.LyricsBar
import org.jellyfesh.logic.nav.NavState
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.Tab
import org.jellyfesh.logic.theme.FallbackTheme
import org.jellyfesh.logic.time.DrawClock
import org.jellyfesh.logic.time.LyricCursor
import org.jellyfesh.logic.time.LyricTimelineLookup
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Screenshots for CI (docs/testing.md, "Screenshots"): the whole app (AppRoot) drawn by Robolectric's
 * native graphics on the JVM, on a phone and on a wide window, light and dark, with an invented
 * library (the same artists, albums and lyrics as the other apps' screenshots; gradient covers made
 * here) answered by [SampleLibrary] while the core never starts. Each picture's name ends in
 * "-sample-data". Only with `-Pjellyfesh.screenshots=<folder>` (app/build.gradle.kts), which says
 * where the pictures go; otherwise skipped.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class)
@OptIn(ExperimentalRoborazziApi::class)
class ScreenshotTest {
    private data class Shot(val name: String, val qualifiers: String, val nav: NavState)

    @Test
    fun screens() {
        val folder = System.getProperty(FOLDER_PROPERTY)?.takeIf { it.isNotBlank() }?.let(::File)
        assumeTrue("screenshots only with -P$FOLDER_PROPERTY=<folder>", folder != null)
        val out = folder!!.apply { mkdirs() }
        val app = ApplicationProvider.getApplicationContext<Application>()
        shadowOf(app.packageManager).addActivityIfNotPresent(ComponentName(app, ComponentActivity::class.java))
        val graph = AppGraph(app)
        val sample = SampleLibrary(File(app.cacheDir, "sample-media"), graph::nowNs)
        graph.showSampleWithoutCore(sample)

        val library = Screen.Library()
        val album = Screen.Album(1, SampleLibrary.ALBUMS[0].title)
        val shots = listOf(
            Shot("now-playing-phone-light", "$PHONE-notnight-xhdpi", NavState(nowPlayingOpen = true)),
            Shot("now-playing-phone-dark", "$PHONE-night-xhdpi", NavState(nowPlayingOpen = true)),
            Shot("home-phone-light", "$PHONE-notnight-xhdpi", NavState()),
            Shot("albums-phone-dark", "$PHONE-night-xhdpi", NavState(tab = Tab.Library)),
            Shot("album-phone-light", "$PHONE-notnight-xhdpi", stacked(Tab.Library, library, album)),
            Shot("settings-phone-light", "$PHONE-notnight-xhdpi", NavState(tab = Tab.Settings)),
            Shot("now-playing-wide-light", "$WIDE-notnight-hdpi", NavState(nowPlayingOpen = true)),
            Shot("now-playing-wide-dark", "$WIDE-night-hdpi", NavState(nowPlayingOpen = true)),
            Shot("home-wide-light", "$WIDE-notnight-hdpi", NavState()),
            Shot("albums-wide-light", "$WIDE-notnight-hdpi", NavState(tab = Tab.Library)),
            Shot("album-wide-dark", "$WIDE-night-hdpi", stacked(Tab.Library, library, album)),
            Shot("settings-wide-dark", "$WIDE-night-hdpi", NavState(tab = Tab.Settings)),
        )
        val options = RoborazziOptions(taskType = RoborazziTaskType.Record)
        var taken = 0
        for (shot in shots) {
            try {
                RuntimeEnvironment.setQualifiers(shot.qualifiers)
                graph.nav.value = shot.nav
                val controller = Robolectric.buildActivity(ComponentActivity::class.java).setup()
                controller.get().setContent { AppRoot(graph, MutableSharedFlow()) }
                settle()
                captureScreenRoboImage(File(out, "${shot.name}-sample-data.png"), options)
                controller.pause().stop().destroy()
                taken++
            } catch (e: Throwable) {
                System.err.println("screenshot ${shot.name} failed: $e")
                e.printStackTrace()
            }
        }
        File(out, "README.md").writeText(README)
        assertTrue("no screenshot could be taken", taken > 0)
    }

    /** Lets pictures decode off the main thread, and frames, animations and their results run on it. */
    private fun settle() {
        val looper = shadowOf(Looper.getMainLooper())
        repeat(30) {
            Thread.sleep(40)
            looper.idleFor(Duration.ofMillis(100))
        }
    }

    private fun stacked(tab: Tab, vararg screens: Screen): NavState {
        val base = NavState(tab = tab)
        return base.copy(stacks = base.stacks + (tab to screens.toList()))
    }

    companion object {
        const val FOLDER_PROPERTY = "jellyfesh.screenshots"
        private const val PHONE = "w411dp-h891dp-port"
        private const val WIDE = "w1280dp-h800dp-land"
        private const val README = "# Android screenshots (sample data)\n\n" +
            "Made by app/src/test/kotlin/org/jellyfesh/android/ScreenshotTest.kt in CI: the app drawn by Robolectric's " +
            "native graphics on the JVM, with an invented library (made-up names and lyrics, generated gradient covers, " +
            "no core). Every picture's name ends in -sample-data.\n"
    }
}

/**
 * The invented library the screenshots show, as a core would answer it: two artists and six albums
 * (the web mock servers' two and four more, as in the macOS and Windows screenshots), the first
 * album's first song playing a minute in, with line-timed lyrics, and a backdrop and Blurred Cover
 * made from its cover's colours in place of the core's bake.
 */
private class SampleLibrary(media: File, private val now: () -> Long) : CoreClient {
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
        val LYRICS = listOf(
            "Morning folds the harbour into light",
            "Every rope and mast remembers night",
            "Slow tide, carry me",
            "Lanterns drift where the water ends",
            "Gulls write circles over the pier",
            "Hold the evening a little longer",
            "Slow tide, carry me home",
            "The ferry hums its one low note",
        )
        private const val UID = 7L
    }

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
        val starts = LYRICS.indices.map { it * 3_200L + 400 }
        val lines = LYRICS.mapIndexed { i, text ->
            LyricLine(i, starts[i], starts.getOrNull(i + 1), null, text, emptyList(), emptyList(), TextDir.Ltr)
        }
        val doc = LyricDoc("en", Timing.Line, 0, emptyList(), lines, emptyList(), LyricFormat.Lrc, null)
        return CoreSnapshot(
            playback = PlaybackSnapshot.Initial.copy(
                version = 1, status = Status.Playing, volume = 0.7f,
                anchor = PlaybackAnchor(1, 9_400_000, now(), 1f, durationUs),
            ),
            queue = QueueSnapshot(1, 1 + upNext.size, 0, QueueItem(UID, TrackRef.Library(song.id)), false, RepeatMode.All, upNext),
            nowPlaying = NowPlaying(
                UID, TrackRef.Library(song.id), song.path, song.title, song.artist, song.album, song.durationMs,
                ArtworkRef.File(covers.getValue(1)), TrackInfo("FLAC", 44_100, 2, durationUs, true, null, 16),
            ),
            lyrics = LyricsSnapshot(UID, doc, LineTimeline(starts), LyricsSource.Sidecar("/Music/sample.lrc")),
            theme = ThemeSnapshot(
                UID, FallbackTheme.HUE, false,
                Theme(FallbackTheme.HUE, Appearance.Light, FallbackTheme.light),
                Theme(FallbackTheme.HUE, Appearance.Dark, FallbackTheme.dark),
                backdrops[0], backdrops[1], backdrops[2], backdrops[3],
            ),
            libraryRevision = 1,
            scanning = false,
            // The pictures show the app with the welcome guide closed (ADR-0042).
            settings = Settings(welcomeSeen = true),
            devices = DevicesSnapshot.Empty,
            sources = SourcesSnapshot.Empty,
            muted = false,
        )
    }

    override fun setListener(listener: ((CoreEvent) -> Unit)?) = Unit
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
    override fun artworkThumbnail(hash: String, sizePx: Int): String? = hash.removePrefix("cover-").toLongOrNull()?.let { covers[it] }
    override fun queueWindow(offset: Int, limit: Int): List<QueueItem> = upNext.drop(offset).take(limit)
    override fun history(): List<HistoryEntry> = emptyList()
    override fun roots(): List<String> = listOf("/Music")
    override fun stats(): LibraryStats =
        LibraryStats(1, tracks.size.toLong(), ALBUMS.size.toLong(), 2, ALBUMS.size.toLong(), tracks.sumOf { it.durationMs ?: 0 }, 412_000_000)
    override fun localizedSettingsSchema(plugin: String, language: String): String? = null
    override fun sourceArtwork(url: String, sizePx: Int): String? = null
    override fun setStoreEntitlement(entitlement: StoreEntitlement) = Unit
    override fun outputDevices(): List<DeviceInfo> = emptyList()
    override fun eqPresets(): List<EqPreset> = emptyList()
    override fun libraryVersion(): String = "sample"
    override fun addressIsLocal(address: String): Boolean = false
    override fun downloadPreview(template: String): String = template
    // The screenshots never open the name picker: no parts and nothing to save.
    override fun downloadTemplate(template: String): ShownTemplate = ShownTemplate.NONE
    override fun editDownloadTemplate(template: String, edit: NameEdit): String = template
    override fun monotonicNowNs(): Long = now()
    override fun newDrawClock(): DrawClock = LinearClock()
    override fun shutdown() = Unit
}

/** Line-timed lyrics: each line from its start to the next one's. */
private class LineTimeline(private val starts: List<Long>) : LyricTimelineLookup {
    override val isEmpty: Boolean get() = starts.isEmpty()

    private fun line(tMs: Long): Int? = starts.indexOfLast { it <= tMs }.takeIf { it >= 0 }

    override fun cursor(tMs: Long): LyricCursor = line(tMs)?.let { LyricCursor(it, null, 0f) } ?: LyricCursor.None

    override fun nextChange(tMs: Long): Long? = starts.firstOrNull { it > tMs }

    override fun bar(tMs: Long): LyricsBar {
        val line = line(tMs)
        val next = (line?.plus(1) ?: 0).takeIf { it < starts.size }
        return LyricsBar(line, next, emptyList(), 0f)
    }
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
