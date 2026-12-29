package org.jellyfesh.logic.core

// v0.0.8's contract (docs/core-api.md; ADR-0024 to ADR-0026): streaming quality, downloads, the
// mini player's settings, search by source and the sources' likes and playlists. Mirrors of the
// core's types; the app decides nothing with them that the core has not (ADR-0001).

/** The streaming level asked of sources (ADR-0026 §1). */
enum class StreamingQuality {
    /** Lossless, or High on a connection the platform reports as metered. */
    Auto,
    /** The service's best master (plugin API 1.4, ADR-0029 §2), where a source offers it. */
    Master,
    /** Lossless above CD quality (plugin API 1.4), where a source offers it. */
    HiRes,
    Lossless,
    High,
    Normal,
    Low,
}

/** The quality downloads are asked for (ADR-0025 §2). */
enum class DownloadQuality {
    /** The file exactly as the server keeps it. */
    Original,
    High,
    Normal,
    Low,
}

/**
 * The tags Jellyfesh writes into downloads (ADR-0034 §3): converted files get the checked ones,
 * originals with Add Missing Tags the checked ones they lack. All on by default.
 */
data class DownloadTags(
    val title: Boolean = true,
    val artist: Boolean = true,
    val album: Boolean = true,
    val albumArtist: Boolean = true,
    val track: Boolean = true,
    val disc: Boolean = true,
    val year: Boolean = true,
    val genre: Boolean = true,
    val cover: Boolean = true,
    val lyrics: Boolean = true,
)

/** Settings › Downloads (ADR-0025 §2, ADR-0034); the core's defaults until its slice arrives. */
data class DownloadSettings(
    /** The folder the person chose; null uses the default ([DownloadsSnapshot.folder]). */
    val folder: String? = null,
    val quality: DownloadQuality = DownloadQuality.Original,
    /** File Names: `{artist}`, `{album_artist}`, `{album}`, `{title}`, `{track}`, `{disc}`, `{year}`, `{source}`. */
    val nameTemplate: String = "{album_artist}/{album}/{track} {title}",
    /** Add Missing Tags (off: original files stay byte for byte; on: they gain the checked tags they lack). */
    val addMissingTags: Boolean = false,
    /** The tags written: converted files always, originals with Add Missing Tags. */
    val tags: DownloadTags = DownloadTags(),
    val saveLrcFiles: Boolean = false,
    /** Save Cover Image: `cover.jpg` in each album's folder, or an image named after the song. */
    val saveCoverImage: Boolean = false,
    /** Pause on Metered Connections: downloads wait while the connection is metered (the core's `wifi_only`). */
    val wifiOnly: Boolean = true,
    /** Downloads at Once, 1–4. */
    val atOnce: Int = 2,
    /** Ask Each Time (ADR-0041): Download opens the Download sheet first. On by default. */
    val askEachTime: Boolean = true,
)

/**
 * What the Download sheet chose for one download (ADR-0041): the folder (null keeps the settings'; on
 * Android always the settings', Music/Jellyfesh), the quality and what to include. They apply to that
 * download only, unless [useNextTime] or [dontAskAgain] (which also turns Ask Each Time off) keeps them as
 * Settings › Downloads.
 */
data class DownloadChoices(
    val folder: String? = null,
    val quality: DownloadQuality = DownloadQuality.Original,
    val addMissingTags: Boolean = false,
    val tags: DownloadTags = DownloadTags(),
    val saveLrcFiles: Boolean = false,
    val saveCoverImage: Boolean = false,
    /** Use These Settings Next Time. */
    val useNextTime: Boolean = false,
    /** Don't Ask Again. */
    val dontAskAgain: Boolean = false,
)

// ---- File Names' name picker (v0.1.0, ADR-0034 §1) ----------------------------------------------

/** A field of a File Names template (the core's `TemplateField`). */
enum class NameField { Artist, AlbumArtist, Album, Title, Track, Disc, Year, Source }

/** What the name picker puts between parts (`TemplateSeparator`): a space, " - " or ".". */
enum class NameSeparator { Space, Dash, Dot }

/** One part of a File Names template, as the name picker shows it (`TemplatePart`). */
sealed interface NamePart {
    data class Field(val field: NameField) : NamePart

    /** `/`: what follows goes in a folder named by what comes before. */
    data object Folder : NamePart

    data class Separator(val separator: NameSeparator) : NamePart

    /** Text typed in the template's text field: shown, moved and removed as it is. */
    data class Text(val text: String) : NamePart
}

/** What is wrong with a File Names template (`TemplateIssue`): all but [NoTitle] keep it from being saved. */
sealed interface NameIssue {
    data object Empty : NameIssue

    /** [name] is the unknown field without its braces. */
    data class UnknownField(val name: String) : NameIssue

    data object Unclosed : NameIssue

    data object EmptyFolder : NameIssue

    data object EndsWithFolder : NameIssue

    /** A warning: the template can be saved. */
    data object NoTitle : NameIssue
}

/** One change the name picker makes (`TemplateEdit`). */
sealed interface NameEdit {
    /** Adds a part at the end. */
    data class Add(val part: NamePart) : NameEdit

    data class Remove(val index: Int) : NameEdit

    /** Move Left: [to] is [from] - 1; Move Right: [from] + 1. */
    data class Move(val from: Int, val to: Int) : NameEdit
}

/**
 * File Names as the name picker shows it (the core's `download_template`): the parts, what is wrong
 * (errors first, then the warning), whether it can be saved, and the live preview (empty without parts).
 */
data class ShownTemplate(val parts: List<NamePart>, val issues: List<NameIssue>, val valid: Boolean, val preview: String) {
    companion object {
        /** What shows while the core cannot answer: no parts, nothing to say, and nothing to save. */
        val NONE = ShownTemplate(emptyList(), emptyList(), false, "")
    }
}

/**
 * Settings › Appearance › Mini Player (ADR-0026 §4, ADR-0049). Android uses [androidPip] and
 * [layout]; the rest is kept, so a changed copy sends it back as it was.
 */
data class MiniPlayerSettings(
    val keepOnTop: Boolean = true,
    val openWhenWindowClosed: Boolean = false,
    val showLyricsLine: Boolean = true,
    /** Mini Player in Picture-in-Picture, off by default. */
    val androidPip: Boolean = false,
    val layout: MiniPlayerLayout = MiniPlayerLayout.Card,
    val shape: MiniPlayerShape = MiniPlayerShape.Rounded,
    val size: MiniPlayerSize = MiniPlayerSize.Medium,
    /** The size with [MiniPlayerSize.Custom]. */
    val width: Int = 340,
    val height: Int = 122,
    /** Hide at the Screen's Edge, which Android's window does by itself. */
    val hideAtEdge: Boolean = true,
)

/** Why the quality menu offers no levels; the app words it. */
sealed interface QualityNote {
    /** "Files play as they are." (library songs, files, downloads) */
    data object FilesPlayAsTheyAre : QualityNote

    /** "Quality is set in {service}." (remote playback, sources that offer no levels) */
    data class SetInService(val service: String) : QualityNote
}

/** One kind of a source's search results, for its tab, with Show More's cursor ([next]). */
data class SearchGroup(val kind: ItemKind, val items: List<SourceItem>, val next: String?, val total: Int?)

/** More of one kind of a source's results (`Command.SearchMore`). */
data class SearchPage(
    /** The id `send` returned for the `SearchMore` command. */
    val request: Long,
    val query: String,
    val source: String,
    val kind: ItemKind,
    val items: List<SourceItem>,
    val next: String?,
    val error: String?,
)

/** One of a source's lists (ADR-0024). */
enum class SourceLibraryPart { LikedSongs, LikedAlbums, LikedArtists, Playlists }

/** An entry of a source's list. */
data class SourceLibraryEntry(
    val item: SourceItem,
    /** Playlists: the person's own (or collaborative), not followed. */
    val owned: Boolean,
    /** Playlists: false when the service lists its songs only in its own app. True for likes. */
    val songsListed: Boolean,
)

/** One list of a source: the first page, kept on disk with its age. */
data class SourceLibraryList(
    val part: SourceLibraryPart,
    val entries: List<SourceLibraryEntry>,
    val total: Int?,
    /** `SourceLibraryMore`'s cursor; null when there is no more. */
    val next: String?,
    /** When it was last loaded, ms since the Unix epoch ("Updated 5 minutes ago"). */
    val refreshedAtMs: Long?,
    val loading: Boolean,
    val error: String?,
)

/** A source's likes and playlists; lists it does not keep are left out. */
data class SourceLibrary(
    val plugin: String,
    val name: String,
    /** "Content from {Service}" when its terms ask for it. */
    val attribution: String?,
    /** Liked Songs, Liked Albums, Liked Artists, Playlists, in that order. */
    val lists: List<SourceLibraryList>,
)

/** The `SourceLibrary` slice: every enabled, signed-in source with the `library` capability. */
data class SourceLibrarySnapshot(val version: Long, val sources: List<SourceLibrary>) {
    companion object {
        val Empty = SourceLibrarySnapshot(0, emptyList())
    }
}

/** More of a source's list (`Command.SourceLibraryMore`). */
data class SourceLibraryPage(
    val request: Long,
    val plugin: String,
    val part: SourceLibraryPart,
    val entries: List<SourceLibraryEntry>,
    val next: String?,
    val error: String?,
)

/** Why downloads wait. */
enum class DownloadsPaused {
    /** No network. */
    Offline,

    /** A metered network with Pause on Metered Connections on. */
    Metered,
}

/** Why a download failed; the app words it. */
sealed interface DownloadError {
    /** "Your {service} server doesn't allow downloads for this account." */
    data class NotAllowed(val service: String) : DownloadError

    /** The source offers no downloads. */
    data class NotOffered(val service: String) : DownloadError

    /** "{service} only lets your account play a preview of this song." (v0.0.10) */
    data class Preview(val service: String) : DownloadError

    /** "{service} sent a protected file, which Jellyfesh doesn't download." (v0.0.10) */
    data class Protected(val service: String) : DownloadError

    /** The connection failed after the retries. */
    data class Network(val message: String) : DownloadError

    /** The file could not be written. */
    data class Storage(val message: String) : DownloadError

    data class Other(val message: String) : DownloadError
}

/** Where a download is. */
sealed interface DownloadState {
    /** Waiting for its turn, or for the network ([DownloadsSnapshot.paused]). */
    data object Queued : DownloadState
    data object Downloading : DownloadState
    data object Done : DownloadState

    /** Try Again sends `RetryDownload`. */
    data class Failed(val error: DownloadError) : DownloadState
}

/** One download. */
data class DownloadItem(
    val id: Long,
    val track: SourceTrack,
    val state: DownloadState,
    val bytesDone: Long,
    val bytesTotal: Long?,
    /** The file, once finished. */
    val path: String?,
    /** Its library track, once finished. */
    val libraryId: Long?,
    /** The server's original rather than a conversion. */
    val original: Boolean,
    /** The source's name, shown on the Downloads page (v0.0.10). */
    val source: String = "",
)

/** The `Downloads` slice. */
data class DownloadsSnapshot(
    val version: Long,
    /** Where downloads go: the person's folder, or the default one. */
    val folder: String,
    /** In progress (queue order), then finished by album. */
    val items: List<DownloadItem>,
    /** Space the finished downloads take, in bytes. */
    val bytesUsed: Long,
    val paused: DownloadsPaused?,
) {
    companion object {
        val Empty = DownloadsSnapshot(0, "", emptyList(), 0, null)
    }
}

/** What `Command.Download` downloads. */
sealed interface DownloadTarget {
    /** One song: a source track. */
    data class Track(val track: TrackRef) : DownloadTarget

    /** Every song of an album or playlist a source listed. */
    data class Collection(val plugin: String, val id: String, val kind: ItemKind) : DownloadTarget
}
