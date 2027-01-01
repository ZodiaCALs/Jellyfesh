package org.jellyfesh.android.ffi

import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.file.Files
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.math.PI
import kotlin.math.sin
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.ffi.CoreConfig
import org.jellyfesh.ffi.OutputKind
import org.jellyfesh.logic.core.Animations
import org.jellyfesh.logic.core.CollectionRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.CoreException
import org.jellyfesh.logic.core.DownloadQuality
import org.jellyfesh.logic.core.DownloadSettings
import org.jellyfesh.logic.core.DownloadTags
import org.jellyfesh.logic.core.DownloadTarget
import org.jellyfesh.logic.core.DownloadsPaused
import org.jellyfesh.logic.core.HomeLayout
import org.jellyfesh.logic.core.ItemKind
import org.jellyfesh.logic.core.LyricsHighlight
import org.jellyfesh.logic.core.LyricsWeight
import org.jellyfesh.logic.core.MiniPlayerLayout
import org.jellyfesh.logic.core.MiniPlayerSettings
import org.jellyfesh.logic.core.MiniWindow
import org.jellyfesh.logic.core.NameEdit
import org.jellyfesh.logic.core.NameField
import org.jellyfesh.logic.core.NameIssue
import org.jellyfesh.logic.core.NamePart
import org.jellyfesh.logic.core.NameSeparator
import org.jellyfesh.logic.core.Navigation
import org.jellyfesh.logic.core.ProxyMode
import org.jellyfesh.logic.core.ProxySettings
import org.jellyfesh.logic.core.QualityNote
import org.jellyfesh.logic.core.RemoteAction
import org.jellyfesh.logic.core.RemoteDeviceKind
import org.jellyfesh.logic.core.ScanStatus
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.SourceLibraryPart
import org.jellyfesh.logic.core.SpeechModelStatus
import org.jellyfesh.logic.core.Status
import org.jellyfesh.logic.core.StreamingQuality
import org.jellyfesh.logic.core.TrackQuery
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.core.TrackSort
import org.jellyfesh.logic.core.TrialChange
import org.jellyfesh.logic.core.Typeface
import org.jellyfesh.logic.settings.TrialModel
import org.jellyfesh.logic.state.CoreStore
import org.jellyfesh.logic.theme.FallbackTheme
import org.jellyfesh.logic.time.LyricLineKind
import org.jellyfesh.logic.time.LyricPlace
import org.junit.jupiter.api.Assumptions.assumeTrue

/**
 * The app's FFI adapter against the real core (built for this machine), through the same
 * CoreClient and CoreStore the app uses: the scenario of tests/contract/core-scenario.json, seen
 * from the shell's side.
 */
class UniffiCoreClientTest {
    private fun library(): File {
        val path = System.getProperty("uniffi.component.jellyfesh.libraryOverride").orEmpty()
        val file = File(path)
        assumeTrue(file.isFile, "jf-ffi is not built for this machine ($path); run cargo xtask bindings --lang kotlin")
        return file
    }

    /** A core on a null output: as fast as it decodes, or in real time ([realtime]) where timing matters. */
    private fun start(dir: File, realtime: Boolean = false): UniffiCoreClient = UniffiCoreClient.startWithoutContext(
        CoreConfig(
            dataDir = dir.resolve("data").path,
            cacheDir = dir.resolve("cache").path,
            output = OutputKind.Null(realtime = realtime),
            restoreSession = false,
            persistSession = false,
            watchFolders = false,
            distribution = org.jellyfesh.ffi.Distribution.SOURCE,
        ),
    )

    @Test
    fun theScenarioThroughTheShellsStore() {
        library()
        val dir = Files.createTempDirectory("jf-android-ffi").toFile()
        try {
            val music = dir.resolve("music").apply { mkdirs() }
            // Played in real time and longer than the core's media lookup, so the theme of the
            // song playing arrives while it plays (after the queue ends there is none, by design).
            writeTone(music.resolve("01 Harbor.wav"), 440.0, seconds = 2.0)
            writeTone(music.resolve("02 Lantern.wav"), 660.0, seconds = 2.0)

            val client = start(dir, realtime = true)
            val store = CoreStore()
            val events = LinkedBlockingQueue<CoreEvent>()
            // As the app does: the store listens and merges the snapshot; this test then also
            // keeps the events it needs to wait for (nothing is sent in between).
            store.attach(client)
            client.setListener { event ->
                store.onEvent(event)
                events.put(event)
            }
            assertTrue(store.state.value.ready)
            assertEquals("automatic", store.state.value.settings.appIcon)

            // Scan the folder.
            assertTrue(client.send(Command.AddRoot(music.path)) > 0)
            val scan = waitFor(events) { it is CoreEvent.Scan && it.status is ScanStatus.Finished } as CoreEvent.Scan
            assertEquals(2L, (scan.status as ScanStatus.Finished).added)
            assertEquals(listOf(music.path), client.roots())

            // Queries map into the shell's types.
            val tracks = client.tracks(TrackQuery(sort = TrackSort.Path))
            assertEquals(listOf("01 Harbor", "02 Lantern"), tracks.map { it.title })
            assertEquals(listOf("01 Harbor"), client.searchLibrary("harbor", 10).tracks.map { it.title })
            assertEquals(tracks[0], client.track(tracks[0].id))
            assertEquals(emptyList(), client.albumsSorted(org.jellyfesh.logic.core.AlbumSort.Title, false, 0, 50))
            assertNull(client.artworkThumbnail("0000000000000000", 128))

            // A playlist, through the signal stream's PlaylistCreated.
            val request = client.send(Command.CreatePlaylist("Evening", tracks.map { TrackRef.Library(it.id) }))
            val created = waitFor(events) { it is CoreEvent.PlaylistCreated && it.request == request } as CoreEvent.PlaylistCreated
            assertEquals(2, client.playlist(created.id)?.entryCount)
            assertEquals(listOf("01 Harbor", "02 Lantern"), client.playlistEntries(created.id, 0, 50).map { it.row.title })

            // Export Playlist… and Import Playlist… go through these after the document picker:
            // the core writes M3U8 to a path and reads one back as a new playlist named after it.
            val exported = dir.resolve("Evening.m3u8")
            client.exportPlaylist(created.id, exported.path)
            val m3u = exported.readText()
            assertTrue(m3u.startsWith("#EXTM3U"), m3u)
            assertTrue("01 Harbor.wav" in m3u && "02 Lantern.wav" in m3u, m3u)
            val importRequest = client.send(Command.ImportPlaylist(exported.path))
            val imported = waitFor(events) { it is CoreEvent.PlaylistCreated && it.request == importRequest } as CoreEvent.PlaylistCreated
            assertEquals("Evening", client.playlist(imported.id)?.name)
            assertEquals(listOf("01 Harbor", "02 Lantern"), client.playlistEntries(imported.id, 0, 50).map { it.row.title })

            // Dragging a row by its handle sends MovePlaylistEntry with the row it lands on.
            val second = client.playlistEntries(imported.id, 0, 50)[1]
            client.send(Command.MovePlaylistEntry(imported.id, second.entryId, 0))
            waitFor(events) { it is CoreEvent.LibraryChanged }
            assertEquals(listOf("02 Lantern", "01 Harbor"), client.playlistEntries(imported.id, 0, 50).map { it.row.title })

            // Play it. Tones have no artwork: while one plays, the core's theme is the fallback
            // hue, which the app's first-frame colours must match.
            client.send(Command.PlayCollection(CollectionRef.Playlist(created.id), start = 0, shuffle = false))
            val themed = waitFor(events) { it is CoreEvent.Theme || (it is CoreEvent.Playback && it.snapshot.status == Status.Ended) }
            val theme = assertNotNull((themed as? CoreEvent.Theme)?.snapshot, "a theme slice while a song plays")
            assertEquals(FallbackTheme.HUE, theme.hue)
            assertEquals(FallbackTheme.light, theme.light.colors)
            assertEquals(FallbackTheme.dark, theme.dark.colors)

            // The store mirrors the slices.
            waitFor(events) { it is CoreEvent.Playback && it.snapshot.status == Status.Ended }
            drain(events, 500)
            val state = store.state.value
            assertEquals(Status.Ended, state.playback.status)
            assertEquals(2, state.queue.len)
            val snapshot = client.snapshot()
            assertEquals(snapshot.playback, state.playback)
            assertEquals(snapshot.queue, state.queue)


            // Shut down: queries fail with the shell's ShutDown.
            client.shutdown()
            assertFailsWith<CoreException.ShutDown> { client.stats() }
            assertEquals(0L, client.send(Command.Play))
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun everyCommandMaps() {
        val commands = listOf(
            Command.Play, Command.Pause, Command.TogglePlayPause, Command.Stop, Command.Next, Command.Previous,
            Command.Seek(-5), Command.SetVolume(2f), Command.SetMuted(true),
            Command.PlayTracks(listOf(TrackRef.File("/a.flac")), -1),
            Command.PlayCollection(CollectionRef.Favorites, 0, true),
            Command.Enqueue(listOf(TrackRef.Library(1)), true),
            Command.EnqueueCollection(CollectionRef.Source("p", "x", ItemKind.Playlist), false),
            Command.RemoveFromQueue(3), Command.MoveInQueue(3, 1), Command.JumpTo(3), Command.ClearQueue,
            Command.SetShuffle(true), Command.SetRepeat(org.jellyfesh.logic.core.RepeatMode.One),
            Command.SetSettings(org.jellyfesh.logic.core.Settings()),
            Command.SetEq(org.jellyfesh.logic.core.EqSettings.Default),
            Command.SetReplayGain(org.jellyfesh.logic.core.ReplayGainMode.Album, -3f),
            Command.SetCrossfade(org.jellyfesh.logic.core.CrossfadeSettings.Default),
            Command.SetOutputDevice(null), Command.RefreshDevices,
            Command.AddRoot("/m"), Command.RemoveRoot("/m"), Command.Rescan,
            Command.CreatePlaylist("x", emptyList()), Command.RenamePlaylist(1, "y"), Command.DeletePlaylist(1),
            Command.AddToPlaylist(1, emptyList()), Command.RemoveFromPlaylist(1, listOf(2)), Command.MovePlaylistEntry(1, 2, 0),
            Command.AddCollectionToPlaylist(1, CollectionRef.Source("p", "al-1", ItemKind.Album)),
            Command.ImportPlaylist("/p.m3u"), Command.SetFavorite(TrackRef.Library(1), true),
            Command.InstallPlugin("/x.jfpkg"), Command.UninstallPlugin("p"), Command.SetPluginEnabled("p", true),
            Command.SetPluginSettings("p", "{}"), Command.AllowCommunityPlugins,
            Command.BeginLogin("p", org.jellyfesh.logic.core.AuthMethod.Qr),
            Command.ConnectSource("navidrome", "https://music.example", org.jellyfesh.logic.core.AuthMethod.PasswordExchange),
            Command.ConnectSource("hosted", null, org.jellyfesh.logic.core.AuthMethod.Oauth),
            Command.SubmitLogin("p", 1, mapOf("a" to "b")),
            Command.CancelLogin("p", 1), Command.Logout("p"),
            Command.Search("tide", org.jellyfesh.logic.core.SearchScope.Plugin("p")), Command.Browse("p", null, 0),
            Command.Remote(RemoteAction.Refresh), Command.Remote(RemoteAction.Transfer("d-1")),
            Command.Remote(RemoteAction.SetVolume(64)), Command.Remote(RemoteAction.End),
        )
        val mapped = commands.map { FfiMapping.ffi(it) }
        assertEquals(commands.size, mapped.size)
        // Out-of-range values are clamped rather than wrapped.
        assertEquals(org.jellyfesh.ffi.Command.Seek(positionMs = 0uL), mapped[6])
        assertEquals(org.jellyfesh.ffi.Command.SetVolume(volume = 1f), mapped[7])
        // A source container goes with its kind, so a playlist is never fetched as an album.
        assertEquals(
            org.jellyfesh.ffi.Command.EnqueueCollection(org.jellyfesh.ffi.Collection.Source("p", "x", org.jellyfesh.ffi.ItemKind.PLAYLIST), false),
            mapped[12],
        )
        assertEquals(
            org.jellyfesh.ffi.Command.Remote(org.jellyfesh.ffi.RemoteAction.SetVolume(percent = 100u)),
            FfiMapping.ffi(Command.Remote(RemoteAction.SetVolume(140))),
        )
        assertEquals(org.jellyfesh.ffi.Command.Remote(org.jellyfesh.ffi.RemoteAction.Transfer(device = "d-1")), mapped[mapped.size - 3])
        assertEquals(org.jellyfesh.ffi.Command.Remote(org.jellyfesh.ffi.RemoteAction.End), mapped.last())
    }

    @Test
    fun theRemoteSliceAndLinksMapIntoTheShellsModel() {
        val kitchen = org.jellyfesh.ffi.RemoteDevice("d-1", "Kitchen", org.jellyfesh.ffi.RemoteDeviceKind.SPEAKER, true, 64u)
        val tv = org.jellyfesh.ffi.RemoteDevice("d-2", "Living Room", org.jellyfesh.ffi.RemoteDeviceKind.TV, false, null)
        val item = org.jellyfesh.ffi.SourceItem(
            source = "spotify",
            kind = org.jellyfesh.ffi.ItemKind.TRACK,
            id = "t-9",
            title = "Gulls at Noon",
            subtitle = "Saskia Merrowhill",
            album = null,
            durationMs = 178_000uL,
            artwork = org.jellyfesh.ffi.ArtworkRef.Url("https://images.example/a.jpg"),
            playable = true,
            unplayableReason = null,
            track = null,
            alsoIn = emptyList(),
            link = "https://open.example/track/9",
            artistId = "ar-3",
            albumId = null,
            downloaded = false,
        )
        val slice = org.jellyfesh.ffi.RemoteSnapshot(
            version = 4uL,
            source = "spotify",
            sourceName = "Spotify",
            status = org.jellyfesh.ffi.Status.PLAYING,
            item = item,
            context = null,
            anchor = org.jellyfesh.ffi.PlaybackAnchor(3uL, 42_000_000, 7uL, 1f, 180_000_000),
            shuffle = true,
            repeat = org.jellyfesh.ffi.RepeatMode.ONE,
            device = kitchen,
            devices = listOf(kitchen, tv),
            error = null,
            qualityNote = org.jellyfesh.ffi.QualityNote.SetInService(service = "Spotify"),
            artists = listOf(
                org.jellyfesh.ffi.ArtistLink(
                    text = "Saskia Merrowhill",
                    page = org.jellyfesh.ffi.ItemRef.Source("spotify", org.jellyfesh.ffi.ItemKind.ARTIST, "ar-3"),
                ),
            ),
            albumPage = null,
        )
        val event = with(FfiMapping) { org.jellyfesh.ffi.Event.Remote(slice).toLogic { PortLyricTimeline(it) } }
        val remote = (event as CoreEvent.Remote).snapshot
        assertEquals(4L, remote.version)
        assertEquals("Spotify", remote.sourceName)
        assertEquals(Status.Playing, remote.status)
        assertEquals("https://open.example/track/9", remote.item?.link)
        assertEquals(org.jellyfesh.logic.core.PlaybackAnchor(3, 42_000_000, 7, 1f, 180_000_000), remote.anchor)
        assertEquals(org.jellyfesh.logic.core.RepeatMode.One, remote.repeat)
        assertEquals(64, remote.device?.volumePercent)
        assertEquals(listOf(RemoteDeviceKind.Speaker, RemoteDeviceKind.Tv), remote.devices.map { it.kind })
        assertNull(remote.devices[1].volumePercent)
        // The quality menu's note while the session runs.
        assertEquals(QualityNote.SetInService("Spotify"), remote.qualityNote)
        // Its artist links to the source's page (ADR-0038 §3).
        assertEquals(
            listOf(
                org.jellyfesh.logic.core.ArtistLink(
                    "Saskia Merrowhill",
                    org.jellyfesh.logic.core.ItemRef.Source("spotify", org.jellyfesh.logic.core.ItemKind.Artist, "ar-3"),
                ),
            ),
            remote.artists,
        )
        assertNull(remote.albumPage)
    }

    /** v0.0.8's commands, with what each carries, and the settings' new groups both ways. */
    @Test
    fun theV008CommandsAndSettingsMap() {
        assertEquals(
            org.jellyfesh.ffi.Command.SetNetworkState(online = true, metered = true),
            FfiMapping.ffi(Command.SetNetworkState(online = true, metered = true)),
        )
        assertEquals(
            org.jellyfesh.ffi.Command.SearchMore("p", org.jellyfesh.ffi.ItemKind.ALBUM, "c-2"),
            FfiMapping.ffi(Command.SearchMore("p", ItemKind.Album, "c-2")),
        )
        assertEquals(org.jellyfesh.ffi.Command.RefreshSourceLibrary(null), FfiMapping.ffi(Command.RefreshSourceLibrary(null)))
        assertEquals(
            org.jellyfesh.ffi.Command.SourceLibraryMore("p", org.jellyfesh.ffi.SourceLibraryPart.PLAYLISTS, "c-3"),
            FfiMapping.ffi(Command.SourceLibraryMore("p", SourceLibraryPart.Playlists, "c-3")),
        )
        assertEquals(
            org.jellyfesh.ffi.Command.SavePlaylistCopy("p", "pl-1", "Road Trip"),
            FfiMapping.ffi(Command.SavePlaylistCopy("p", "pl-1", "Road Trip")),
        )
        assertEquals(
            org.jellyfesh.ffi.Command.Download(org.jellyfesh.ffi.DownloadTarget.Collection("p", "al-1", org.jellyfesh.ffi.ItemKind.ALBUM)),
            FfiMapping.ffi(Command.Download(DownloadTarget.Collection("p", "al-1", ItemKind.Album))),
        )
        val song = TrackRef.Source(org.jellyfesh.logic.core.SourceTrack("org.jellyfesh.jellyfin", "t-1", "Morning Harbour", "Glass Harbour"))
        assertEquals(
            org.jellyfesh.ffi.Command.Download(org.jellyfesh.ffi.DownloadTarget.Track(FfiMapping.ffi(song))),
            FfiMapping.ffi(Command.Download(DownloadTarget.Track(song))),
        )
        // The Download sheet's choices (ADR-0041) cross with every field.
        assertEquals(
            org.jellyfesh.ffi.Command.Download(
                org.jellyfesh.ffi.DownloadTarget.Collection("p", "al-1", org.jellyfesh.ffi.ItemKind.ALBUM),
                org.jellyfesh.ffi.DownloadChoices(
                    folder = null,
                    quality = org.jellyfesh.ffi.DownloadQuality.HIGH,
                    addMissingTags = true,
                    tags = org.jellyfesh.ffi.DownloadTags(true, true, true, true, true, true, true, false, true, true),
                    saveLrcFiles = false,
                    saveCoverImage = true,
                    useNextTime = true,
                    dontAskAgain = true,
                ),
            ),
            FfiMapping.ffi(
                Command.Download(
                    DownloadTarget.Collection("p", "al-1", ItemKind.Album),
                    org.jellyfesh.logic.core.DownloadChoices(
                        quality = org.jellyfesh.logic.core.DownloadQuality.High,
                        addMissingTags = true,
                        tags = org.jellyfesh.logic.core.DownloadTags(genre = false),
                        saveCoverImage = true,
                        useNextTime = true,
                        dontAskAgain = true,
                    ),
                ),
            ),
        )
        // Download ids are the core's u64s carried in a Long: every bit survives.
        assertEquals(org.jellyfesh.ffi.Command.CancelDownload(ULong.MAX_VALUE), FfiMapping.ffi(Command.CancelDownload(-1)))
        assertEquals(org.jellyfesh.ffi.Command.RetryDownload(7uL), FfiMapping.ffi(Command.RetryDownload(7)))
        assertEquals(org.jellyfesh.ffi.Command.RemoveDownload(7uL), FfiMapping.ffi(Command.RemoveDownload(7)))
        assertEquals(org.jellyfesh.ffi.Command.RemoveAllDownloads, FfiMapping.ffi(Command.RemoveAllDownloads))

        val settings = org.jellyfesh.logic.core.Settings(
            streamingQuality = StreamingQuality.Normal,
            downloads = DownloadSettings(folder = "/storage/emulated/0/Music/Mine", quality = DownloadQuality.High, wifiOnly = false, atOnce = 9),
            miniPlayer = MiniPlayerSettings(androidPip = true),
        )
        val sent = (FfiMapping.ffi(Command.SetSettings(settings)) as org.jellyfesh.ffi.Command.SetSettings).settings
        assertEquals(org.jellyfesh.ffi.StreamingQuality.NORMAL, sent.streamingQuality)
        assertEquals(org.jellyfesh.ffi.DownloadQuality.HIGH, sent.downloads.quality)
        // Downloads at Once stays within 1-4.
        assertEquals(4u, sent.downloads.atOnce)
        assertEquals(true, sent.miniPlayer.androidPip)
        assertEquals(settings.copy(downloads = settings.downloads.copy(atOnce = 4)), with(FfiMapping) { sent.toLogic() })
    }

    @Test
    fun theV009SourceSongsKeepTheirAlbumArtistAndLink() {
        // A source song's album and artist ids go both ways (ADR-0027): queued, played or added, the core keeps them.
        val song = org.jellyfesh.logic.core.SourceTrack("p", "t-1", "Morning Harbour", "Glass Harbour", "Tides", artistId = "ar-1", albumId = "al-1")
        val sent = (FfiMapping.ffi(TrackRef.Source(song)) as org.jellyfesh.ffi.TrackRef.Source).track
        assertEquals("ar-1", sent.artistId)
        assertEquals("al-1", sent.albumId)
        assertEquals(song, with(FfiMapping) { sent.toLogic() })
        // A row carries them with its link, wherever it shows (Home, Favourites, playlists).
        val row = org.jellyfesh.ffi.TrackRow(
            track = org.jellyfesh.ffi.TrackRef.Source(sent),
            title = "Morning Harbour",
            artist = "Glass Harbour",
            album = "Tides",
            durationMs = null,
            artwork = null,
            artworkHash = null,
            favorite = false,
            missing = false,
            downloaded = false,
            artistId = "ar-1",
            albumId = "al-1",
            link = "https://example.com/track/t-1",
        )
        val shown = with(FfiMapping) { row.toLogic() }
        assertEquals("ar-1", shown.artistId)
        assertEquals("al-1", shown.albumId)
        assertEquals("https://example.com/track/t-1", shown.link)
        assertEquals(TrackRef.Source(song), shown.track)
        // Rows stored before have none.
        val before = with(FfiMapping) { row.copy(artistId = null, albumId = null, link = null).toLogic() }
        assertNull(before.artistId)
        assertNull(before.link)
        // A queue entry carries its link too (Open in {Service} on queue rows); a library song has none.
        val entry = with(FfiMapping) { org.jellyfesh.ffi.QueueItem(uid = 3uL, track = org.jellyfesh.ffi.TrackRef.Source(sent), link = "https://example.com/track/t-1").toLogic() }
        assertEquals(org.jellyfesh.logic.core.QueueItem(3, TrackRef.Source(song), "https://example.com/track/t-1"), entry)
        assertNull(with(FfiMapping) { org.jellyfesh.ffi.QueueItem(uid = 4uL, track = org.jellyfesh.ffi.TrackRef.Library(id = 1)).toLogic() }.link)
    }

    @Test
    fun theFreeFunctionsReachTheShell() {
        library()
        val dir = Files.createTempDirectory("jf-android-ffi").toFile()
        try {
            val client = start(dir)
            // The equalizer's Preset picker lists the core's presets, in its order.
            val presets = client.eqPresets()
            assertEquals(listOf("flat", "bass_boost", "vocal", "treble"), presets.map { it.id })
            assertTrue(presets.all { it.settings.bands.size == 10 && it.settings.preampDb == 0f })
            assertTrue(presets.first().settings.bands.all { it.gainDb == 0f })
            // Settings › About shows the version from the build, never a typed-in one.
            assertTrue(client.libraryVersion().matches(Regex("\\d+\\.\\d+\\.\\d+.*")), client.libraryVersion())
            // Add a Source asks the core whether a typed address is on the local network.
            assertTrue(client.addressIsLocal("http://192.168.1.20:4533"))
            assertTrue(client.addressIsLocal("jellyfin.local"))
            assertEquals(false, client.addressIsLocal("https://music.example"))
            assertEquals(false, client.addressIsLocal("http://127.0.0.1:8096"))
            // Settings › Downloads › File Names: the live preview is the core's.
            assertEquals("Album Artist/Album/01 Title.flac", client.downloadPreview("{album_artist}/{album}/{track} {title}"))
            assertEquals("Album_ Title_.flac", client.downloadPreview("{album}: {title}?"))
            // The name picker (ADR-0034 §1): the parts, what is wrong and the edits are the core's.
            val picked = client.downloadTemplate("{album}/{track}.{title}")
            assertEquals(
                listOf(
                    NamePart.Field(NameField.Album),
                    NamePart.Folder,
                    NamePart.Field(NameField.Track),
                    NamePart.Separator(NameSeparator.Dot),
                    NamePart.Field(NameField.Title),
                ),
                picked.parts,
            )
            assertTrue(picked.valid && picked.issues.isEmpty())
            assertEquals("Album/01.Title.flac", picked.preview)
            val broken = client.downloadTemplate("{artist}/{nope} - {title")
            assertEquals(listOf(NameIssue.UnknownField("nope"), NameIssue.Unclosed, NameIssue.NoTitle), broken.issues)
            assertEquals(false, broken.valid)
            assertEquals(listOf(NameIssue.Empty), client.downloadTemplate("").issues)
            assertEquals("{artist}/", client.editDownloadTemplate("{artist}", NameEdit.Add(NamePart.Folder)))
            assertEquals("{artist}/{title}", client.editDownloadTemplate("{artist}/", NameEdit.Add(NamePart.Field(NameField.Title))))
            assertEquals("{title}{artist}/", client.editDownloadTemplate("{artist}/{title}", NameEdit.Move(2, 0)))
            assertEquals("{artist}{title}", client.editDownloadTemplate("{artist}/{title}", NameEdit.Remove(1)))
            client.shutdown()
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun theDrawClockAndLyricCursorAreThePorts() {
        library()
        val clock = PortDrawClock()
        clock.update(org.jellyfesh.logic.core.PlaybackAnchor(1, 1_250_000, 0, 1f, 240_000_000), 0)
        assertEquals(1_250_000, clock.positionUs(0))
        assertEquals(750_000_000L, clock.waitUntilNs(2_000_000, 0))
        assertTrue(clock.isRunning)

        // One line from 1 s to 2 s with words at 1.0-1.4 s and 1.5-2.0 s.
        val timeline = PortLyricTimeline(
            org.jellyfesh.ffi.LyricTimeline(
                lineStarts = listOf(1_000u),
                lineEnds = listOf(2_000u),
                segmentStarts = listOf(1_000u, 2_000u),
                segmentLines = listOf(0u, UInt.MAX_VALUE),
                wordOffsets = listOf(0u, 2u),
                wordStarts = listOf(1_000u, 1_500u),
                wordEnds = listOf(1_400u, 2_000u),
            ),
        )
        assertEquals(org.jellyfesh.logic.time.LyricCursor(0, 0, 0.5f), timeline.cursor(1_200))
        assertEquals(1_400L, timeline.nextChange(1_200))
        assertEquals(org.jellyfesh.logic.time.LyricCursor.None, timeline.cursor(2_500))
        assertNull(timeline.nextChange(2_500))

        // Where the lyrics stay (v0.1.2): the line stays the current one in a pause, and dims in a long one.
        val places = PortLyricTimeline(
            org.jellyfesh.ffi.LyricTimeline(
                lineStarts = listOf(1_000u, 3_000u),
                lineEnds = listOf(2_000u, 20_000u),
                segmentStarts = listOf(1_000u, 2_000u, 3_000u, 20_000u),
                segmentLines = listOf(0u, UInt.MAX_VALUE, 1u, UInt.MAX_VALUE),
                wordOffsets = listOf(0u, 0u, 0u),
                wordStarts = emptyList(),
                wordEnds = emptyList(),
                lineKinds = listOf(org.jellyfesh.ffi.LyricLineKind.WORDS, org.jellyfesh.ffi.LyricLineKind.DOTS),
                placeStarts = listOf(1_000u, 3_000u, 20_000u),
                placeLines = listOf(0u, 1u, 1u),
                placeCurrent = listOf(true, true, false),
            ),
        )
        assertEquals(LyricPlace.None, places.place(500))
        assertEquals(LyricPlace(0, current = true), places.place(2_500))
        assertEquals(LyricPlace(1, current = false), places.place(21_000))
        assertEquals(listOf(LyricLineKind.Words, LyricLineKind.Dots), places.arrays.lineKinds)
    }

    /**
     * v0.0.7 through the shell's adapter and store: the new slices' starting values for a build
     * from source, a refused licence key, a library song's details, the library's Discover page,
     * the decoded format of what plays, and the store's view of each.
     */
    @Test
    fun theV007SlicesAndCommandsThroughTheShellsStore() {
        library()
        val dir = Files.createTempDirectory("jf-android-ffi-v007").toFile()
        try {
            val music = dir.resolve("music").apply { mkdirs() }
            // In real time and long enough to still be playing when the store is read.
            writeTone(music.resolve("01 Harbor.wav"), 440.0, seconds = 5.0)
            val client = start(dir, realtime = true)
            val store = CoreStore()
            val events = LinkedBlockingQueue<CoreEvent>()
            store.attach(client)
            client.setListener { event ->
                store.onEvent(event)
                events.put(event)
            }
            val first = store.state.value
            // A build from source: no store sells Pro, codes work, no update check, the Luminous look.
            assertEquals(false, first.pro.active)
            assertEquals(emptyList(), first.pro.stores)
            assertTrue(first.pro.codes)
            assertEquals(false, first.update.supported)
            assertEquals(false, first.look.customized)
            assertEquals(org.jellyfesh.logic.core.LookSnapshot.Default.copy(version = first.look.version), first.look)
            assertTrue(first.sources.canInstallPlugins)

            // A code that is not one: the Pro slice says why without reading the list, and Pro stays off.
            client.send(Command.EnterCode("not a code"))
            val refused = waitFor(events) { it is CoreEvent.Pro && it.snapshot.codeError != null } as CoreEvent.Pro
            assertEquals(org.jellyfesh.logic.core.CodeError.Malformed, refused.snapshot.codeError)
            assertEquals(false, refused.snapshot.active)

            client.send(Command.AddRoot(music.path))
            waitFor(events) { it is CoreEvent.Scan && it.status is ScanStatus.Finished }
            val track = client.tracks(TrackQuery(sort = TrackSort.Path)).single()

            // Get Info: the core's details of a library song, answering its own request.
            val asked = client.send(Command.Details(org.jellyfesh.logic.core.ItemRef.Track(track.id)))
            val details = (waitFor(events) { it is CoreEvent.Details && it.page.request == asked } as CoreEvent.Details).page
            assertEquals("01 Harbor", details.title)
            assertEquals(org.jellyfesh.logic.core.ItemRef.Track(track.id), details.item)
            val technical = assertNotNull(details.technical, "a library song's technical details")
            assertEquals(44_100, technical.format.sampleRateHz)
            assertEquals(2, technical.format.channels)
            assertTrue((technical.fileSizeBytes ?: 0) > 0)

            // The library's Discover page: only the core's own shelves.
            val discoverRequest = client.send(Command.Discover("library"))
            val page = (waitFor(events) { it is CoreEvent.Discover && it.page.request == discoverRequest } as CoreEvent.Discover).page
            assertEquals("library", page.source)
            assertTrue(page.shelves.all { it.id in setOf("recently_added", "most_played", "rediscover") }, page.shelves.map { it.id }.toString())

            // What plays, as decoded, with the core's quality label.
            client.send(Command.PlayTracks(listOf(TrackRef.Library(track.id)), 0))
            val playing = waitFor(events) { it is CoreEvent.NowPlayingChanged && it.snapshot?.quality != null } as CoreEvent.NowPlayingChanged
            val quality = assertNotNull(playing.snapshot?.quality)
            assertEquals(44_100, quality.sampleRateHz)
            assertEquals(true, quality.lossless)
            assertEquals(org.jellyfesh.logic.core.QualityLabel.Lossless, quality.quality)
            // The store applied the event before the test saw it.
            assertEquals(quality, store.state.value.nowPlaying?.quality)
            client.shutdown()
        } finally {
            dir.deleteRecursively()
        }
    }

    /**
     * v0.0.8 through the shell's adapter and store: the new slices at start with the platform's
     * downloads folder, the network's effect on downloads, the new settings through the core and
     * back, and the quality menu's note for a file.
     */
    /** Trying looks (ADR-0046): a try shows in the Settings slice and the Trial slice, Undo brings the saved look back. */
    @Test
    fun aTriedLookThroughTheShellsStore() {
        library()
        val dir = Files.createTempDirectory("jf-android-ffi-trial").toFile()
        try {
            val client = start(dir)
            val store = CoreStore()
            val events = LinkedBlockingQueue<CoreEvent>()
            store.attach(client)
            client.setListener { event ->
                store.onEvent(event)
                events.put(event)
            }
            assertEquals(false, store.state.value.trial.active)
            val saved = store.state.value.settings
            client.send(org.jellyfesh.logic.settings.TrialModel.tryLooks(saved) { copy(appearance = org.jellyfesh.logic.core.AppearancePref.Dark, reduceEffects = true) })
            waitFor(events) { it is CoreEvent.Trial && it.snapshot.active }
            val trying = store.state.value
            assertEquals(listOf(org.jellyfesh.logic.core.TrialChange.Theme), trying.trial.changes)
            assertEquals(false, trying.trial.needsPro)
            assertEquals(org.jellyfesh.logic.core.AppearancePref.Dark, trying.settings.appearance)
            assertEquals(false, trying.settings.reduceEffects, "a try changes looks only")
            // A glass style without Pro: shown, and keeping it needs Pro.
            client.send(org.jellyfesh.logic.settings.TrialModel.tryLooks(trying.settings) { copy(glassStyle = org.jellyfesh.logic.core.GlassStyle.Smoked) })
            // The look and the trial come in events of their own, the look first.
            settle("the trial needs Pro") { store.state.value.trial.needsPro }
            settle("the tried glass style shows") { store.state.value.look.glassStyle == org.jellyfesh.logic.core.GlassStyle.Smoked }
            client.send(Command.KeepTrial)
            waitFor(events) { it is CoreEvent.Trial && it.snapshot.keeping }
            client.send(Command.UndoTrial)
            waitFor(events) { it is CoreEvent.Trial && !it.snapshot.active }
            assertEquals(saved.appearance, store.state.value.settings.appearance)
            assertEquals(org.jellyfesh.logic.core.GlassStyle.Standard, store.state.value.look.glassStyle)
            // Every trial command maps.
            assertEquals(org.jellyfesh.ffi.Command.KeepTrial, FfiMapping.ffi(Command.KeepTrial))
            assertEquals(org.jellyfesh.ffi.Command.UndoTrial, FfiMapping.ffi(Command.UndoTrial))
            assertEquals(
                org.jellyfesh.ffi.Command.TryPluginSettings(id = "org.jellyfesh.customize", settingsJson = "{}"),
                FfiMapping.ffi(Command.TryPluginSettings("org.jellyfesh.customize", "{}")),
            )
            client.shutdown()
        } finally {
            dir.deleteRecursively()
        }
    }

    /** v0.1.2: the new settings' defaults, a tried page layout, the mini player's window at a size, and saving them. */
    @Test
    fun theV012SettingsAndLooksThroughTheShellsStore() {
        library()
        val dir = Files.createTempDirectory("jf-android-ffi-v012").toFile()
        try {
            val client = start(dir)
            val store = CoreStore()
            store.attach(client)
            client.setListener(store::onEvent)
            val first = store.state.value.settings
            val shell = Settings()
            assertEquals(shell.navigation, first.navigation)
            assertEquals(shell.homeLayout, first.homeLayout)
            assertEquals(shell.lyricsGradual, first.lyricsGradual)
            assertEquals(shell.openingAnimation, first.openingAnimation)
            assertEquals(shell.pluginGuideSeen, first.pluginGuideSeen)
            assertEquals(MiniWindow.Default, store.state.value.look.miniWindow)

            client.send(TrialModel.tryLooks(first) { copy(navigation = Navigation.Rail, homeLayout = HomeLayout.Compact, lyricsGradual = false) })
            settle("the page layouts are tried") { store.state.value.trial.active && store.state.value.settings.navigation == Navigation.Rail }
            assertEquals(listOf(TrialChange.LyricsGradual, TrialChange.Navigation, TrialChange.HomeLayout), store.state.value.trial.changes)
            assertEquals(false, store.state.value.trial.needsPro)
            client.send(Command.KeepTrial)
            settle("the page layouts are kept") { !store.state.value.trial.active && store.state.value.settings.homeLayout == HomeLayout.Compact }

            // The picture-in-picture window's layouts: every length at a size is the core's.
            for ((navigation, layout) in Navigation.entries.zip(MiniPlayerLayout.entries)) {
                val chosen = store.state.value.settings.let {
                    it.copy(navigation = navigation, pluginGuideSeen = true, openingAnimation = false, miniPlayer = it.miniPlayer.copy(layout = layout, androidPip = true))
                }
                client.send(Command.SetSettings(chosen))
                settle("the settings come back with $layout") { store.state.value.settings == chosen }
                settle("the look has the window of $layout") { store.state.value.look.miniWindow.layout == layout }
                val window = store.state.value.look.miniWindow
                val large = client.miniWindowSized(window, 4_000f, 4_000f)
                assertEquals(window.limits.maxWidth, large.width, "$layout")
                assertEquals(layout == MiniPlayerLayout.Cover, large.width == large.height, "$layout")
                assertEquals(layout, large.layout)
            }
            client.shutdown()
        } finally {
            dir.deleteRecursively()
        }
    }

    /** v0.2.0: the lyrics' look and words (ADR-0059), how much the app moves (ADR-0056) and the proxy go to the core and come back. */
    @Test
    fun theV020SettingsAndLooksThroughTheShellsStore() {
        library()
        val dir = Files.createTempDirectory("jf-android-ffi-v020").toFile()
        try {
            val client = start(dir)
            val store = CoreStore()
            store.attach(client)
            client.setListener(store::onEvent)
            val first = store.state.value.settings
            val shell = Settings()
            fun own(s: Settings) = listOf(
                s.lyricsScale, s.lyricsFont, s.lyricsWeight, s.lyricsColour, s.wordByWord, s.wordRise, s.wordGrow, s.wordEstimate, s.animations, s.proxy,
            )
            assertEquals(own(shell), own(first), "the shell's defaults are the core's")
            assertEquals(LyricsWeight.Bold, store.state.value.look.lyricsWeight)
            assertEquals(LyricsHighlight.Artwork, store.state.value.look.lyricsHighlight)

            // A font is everyone's; a weight and a colour are tried without Pro and need it to be kept.
            client.send(TrialModel.tryLooks(first) { copy(lyricsFont = "serif", lyricsWeight = LyricsWeight.Heavy, lyricsColour = LyricsHighlight.Custom(0xFF9F0A), wordRise = false) })
            settle("the lyrics' look is tried") { store.state.value.trial.active && store.state.value.look.lyricsWeight == LyricsWeight.Heavy }
            assertEquals(
                listOf(TrialChange.LyricsFont, TrialChange.LyricsWeight, TrialChange.LyricsColour, TrialChange.WordByWord),
                store.state.value.trial.changes.sortedBy { it.ordinal },
            )
            assertEquals(true, store.state.value.trial.needsPro)
            assertEquals(Typeface.Serif, store.state.value.look.lyricsTypeface)
            assertEquals(LyricsHighlight.Custom(0xFF9F0A), store.state.value.look.lyricsHighlight)
            client.send(Command.UndoTrial)
            settle("the saved look is back") { !store.state.value.trial.active && store.state.value.look.lyricsTypeface == Typeface.System }

            val chosen = store.state.value.settings.copy(
                lyricsScale = 1.35f, lyricsFont = "Harbour Sans", wordByWord = false, wordRise = false, wordGrow = false, wordEstimate = true,
                animations = Animations.Calm, proxy = ProxySettings(ProxyMode.Custom, "socks5://127.0.0.1:1080", "ada"),
            )
            client.send(Command.SetSettings(chosen))
            settle("the settings come back") { store.state.value.settings == chosen }
            assertEquals("Harbour Sans", store.state.value.look.lyricsFontFamily)
            assertEquals(true, client.proxyAddressOk("127.0.0.1:7890"))
            assertEquals(false, client.proxyAddressOk("ftp://127.0.0.1"))
            assertEquals(org.jellyfesh.ffi.Command.SetProxyPassword(password = "word"), FfiMapping.ffi(Command.SetProxyPassword("word")))
            client.setLanguage("ja-JP")
            // What a list reads again: nothing has changed here yet.
            assertEquals(client.libraryRevisions().all, client.libraryRevisions().songs)
            client.shutdown()
        } finally {
            dir.deleteRecursively()
        }
    }

    /** The system's proxies (docs/proxy.md): the core asks the app for the address it needs, and the answer is where it goes. */
    @Test
    fun theSystemsProxiesAreAsked() {
        library()
        val dir = Files.createTempDirectory("jf-android-ffi-proxy").toFile()
        try {
            val client = start(dir)
            val store = CoreStore()
            store.attach(client)
            client.setListener(store::onEvent)
            val asked = LinkedBlockingQueue<String>()
            client.setSystemProxies { url ->
                asked.put(url)
                listOf("http://127.0.0.1:9")
            }
            // A model's download starts only when asked for, so nothing goes out before.
            client.send(Command.DownloadSpeechModel("tiny"))
            fun failure() = store.state.value.aiLyrics.models.firstNotNullOfOrNull { (it.state as? SpeechModelStatus.Failed)?.message }
            settle("the download fails") { failure() != null }
            assertTrue("the proxy 127.0.0.1:9 does not answer" in failure().orEmpty(), failure())
            assertEquals(setOf("https://huggingface.co/"), asked.toSet())
            client.shutdown()
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun theV008SlicesAndSettingsThroughTheShellsStore() {
        library()
        val dir = Files.createTempDirectory("jf-android-ffi-v008").toFile()
        try {
            val file = dir.resolve("01 Harbor.wav")
            writeTone(file, 440.0)
            val downloads = dir.resolve("Music/Jellyfesh").path
            val client = UniffiCoreClient.startWithoutContext(
                CoreConfig(
                    dataDir = dir.resolve("data").path,
                    cacheDir = dir.resolve("cache").path,
                    output = OutputKind.Null(realtime = false),
                    restoreSession = false,
                    persistSession = false,
                    watchFolders = false,
                    distribution = org.jellyfesh.ffi.Distribution.SOURCE,
                    downloadsDir = downloads,
                ),
            )
            val store = CoreStore()
            val events = LinkedBlockingQueue<CoreEvent>()
            store.attach(client)
            client.setListener { event ->
                store.onEvent(event)
                events.put(event)
            }
            val first = store.state.value
            // No source lists likes or playlists, nothing is downloaded, and the folder is the platform's.
            assertEquals(emptyList(), first.sourceLibrary.sources)
            assertEquals(downloads, first.downloads.folder)
            assertEquals(emptyList(), first.downloads.items)
            assertNull(first.downloads.paused)
            // The shell's defaults are the core's, so a page drawn before the slice arrives is right.
            assertEquals(StreamingQuality.Auto, first.settings.streamingQuality)
            assertEquals(DownloadSettings(), first.settings.downloads)
            assertEquals(MiniPlayerSettings(), first.settings.miniPlayer)

            // Metered with Pause on Metered Connections on, downloads wait; offline, they wait for a network.
            client.send(Command.SetNetworkState(online = true, metered = true))
            waitFor(events) { it is CoreEvent.Downloads && it.snapshot.paused == DownloadsPaused.Metered }
            client.send(Command.SetNetworkState(online = false, metered = false))
            waitFor(events) { it is CoreEvent.Downloads && it.snapshot.paused == DownloadsPaused.Offline }
            client.send(Command.SetNetworkState(online = true, metered = false))
            waitFor(events) { it is CoreEvent.Downloads && it.snapshot.paused == null }
            assertNull(store.state.value.downloads.paused)

            // The new settings go to the core and come back in its Settings slice.
            val chosen = store.state.value.settings.copy(
                streamingQuality = StreamingQuality.High,
                downloads = DownloadSettings(
                    quality = DownloadQuality.Normal,
                    nameTemplate = "{artist}/{title}",
                    addMissingTags = true,
                    tags = DownloadTags(genre = false, cover = false),
                    saveLrcFiles = true,
                    saveCoverImage = true,
                    wifiOnly = false,
                    atOnce = 3,
                ),
                miniPlayer = MiniPlayerSettings(androidPip = true),
            )
            client.send(Command.SetSettings(chosen))
            val saved = (waitFor(events) { it is CoreEvent.SettingsChanged && it.snapshot.streamingQuality == StreamingQuality.High } as CoreEvent.SettingsChanged).snapshot
            assertEquals(chosen.downloads, saved.downloads)
            assertEquals(chosen.miniPlayer, saved.miniPlayer)
            assertEquals("Artist/Title.flac", client.downloadPreview(saved.downloads.nameTemplate))

            // A file: the quality menu offers no levels and says files play as they are.
            client.send(Command.PlayTracks(listOf(TrackRef.File(file.path)), 0))
            val playing = assertNotNull((waitFor(events) { it is CoreEvent.NowPlayingChanged && it.snapshot != null } as CoreEvent.NowPlayingChanged).snapshot)
            assertEquals(emptyList(), playing.qualities)
            assertEquals(QualityNote.FilesPlayAsTheyAre, playing.qualityNote)
            assertNull(playing.qualityLevel)
            client.shutdown()
        } finally {
            dir.deleteRecursively()
        }
    }

    private fun waitFor(events: LinkedBlockingQueue<CoreEvent>, done: (CoreEvent) -> Boolean): CoreEvent {
        val end = System.nanoTime() + 30_000_000_000L
        while (true) {
            val left = end - System.nanoTime()
            val event = events.poll(left.coerceAtLeast(0), TimeUnit.NANOSECONDS) ?: throw AssertionError("timed out")
            if (done(event)) return event
        }
    }

    /** Waits until the store shows what the core sent, in whatever order its slices come. */
    private fun settle(what: String, done: () -> Boolean) {
        val end = System.nanoTime() + 30_000_000_000L
        while (!done()) {
            if (System.nanoTime() > end) throw AssertionError("timed out: $what")
            Thread.sleep(5)
        }
    }

    private fun drain(events: LinkedBlockingQueue<CoreEvent>, quietMs: Long) {
        while (events.poll(quietMs, TimeUnit.MILLISECONDS) != null) Unit
    }

    /** Half a second of a sine tone as 16-bit stereo PCM WAV. */
    private fun writeTone(file: File, hz: Double, rate: Int = 44_100, seconds: Double = 0.5) {
        val frames = (rate * seconds).toInt()
        val data = ByteBuffer.allocate(frames * 4).order(ByteOrder.LITTLE_ENDIAN)
        for (i in 0 until frames) {
            val v = (sin(2 * PI * hz * i / rate) * 0.3 * Short.MAX_VALUE).toInt().toShort()
            data.putShort(v).putShort(v)
        }
        val header = ByteBuffer.allocate(44).order(ByteOrder.LITTLE_ENDIAN)
        header.put("RIFF".toByteArray()).putInt(36 + frames * 4).put("WAVE".toByteArray())
        header.put("fmt ".toByteArray()).putInt(16).putShort(1).putShort(2).putInt(rate).putInt(rate * 4).putShort(4).putShort(16)
        header.put("data".toByteArray()).putInt(frames * 4)
        file.writeBytes(header.array() + data.array())
    }
}
