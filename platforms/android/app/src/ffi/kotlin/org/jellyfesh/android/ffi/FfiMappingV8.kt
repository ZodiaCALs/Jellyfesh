package org.jellyfesh.android.ffi

// Conversions for the core's v0.0.8 types (docs/core-api.md: streaming quality, downloads, the
// mini player's settings, search by source and the sources' likes and playlists), next to
// FfiMapping. Like it, the only code that names these generated types, so a renamed field is
// fixed here.

import org.jellyfesh.ffi.DownloadChoices as FDownloadChoices
import org.jellyfesh.ffi.DownloadError as FDownloadError
import org.jellyfesh.ffi.DownloadItem as FDownloadItem
import org.jellyfesh.ffi.DownloadQuality as FDownloadQuality
import org.jellyfesh.ffi.DownloadSettings as FDownloadSettings
import org.jellyfesh.ffi.DownloadState as FDownloadState
import org.jellyfesh.ffi.DownloadTags as FDownloadTags
import org.jellyfesh.ffi.DownloadTarget as FDownloadTarget
import org.jellyfesh.ffi.DownloadTemplate as FDownloadTemplate
import org.jellyfesh.ffi.DownloadsPaused as FDownloadsPaused
import org.jellyfesh.ffi.DownloadsSnapshot as FDownloadsSnapshot
import org.jellyfesh.ffi.MiniPlayerSettings as FMiniPlayerSettings
import org.jellyfesh.ffi.MiniPlayerSize as FMiniPlayerSize
import org.jellyfesh.ffi.QualityNote as FQualityNote
import org.jellyfesh.ffi.SearchGroup as FSearchGroup
import org.jellyfesh.ffi.SearchPage as FSearchPage
import org.jellyfesh.ffi.SourceLibrary as FSourceLibrary
import org.jellyfesh.ffi.SourceLibraryEntry as FSourceLibraryEntry
import org.jellyfesh.ffi.SourceLibraryList as FSourceLibraryList
import org.jellyfesh.ffi.SourceLibraryPage as FSourceLibraryPage
import org.jellyfesh.ffi.SourceLibraryPart as FSourceLibraryPart
import org.jellyfesh.ffi.SourceLibrarySnapshot as FSourceLibrarySnapshot
import org.jellyfesh.ffi.StreamingQuality as FStreamingQuality
import org.jellyfesh.ffi.TemplateEdit as FTemplateEdit
import org.jellyfesh.ffi.TemplateField as FTemplateField
import org.jellyfesh.ffi.TemplateIssue as FTemplateIssue
import org.jellyfesh.ffi.TemplatePart as FTemplatePart
import org.jellyfesh.ffi.TemplateSeparator as FTemplateSeparator
import org.jellyfesh.android.ffi.FfiMapping.toLogic
import org.jellyfesh.android.ffi.FfiMappingV7.toLogicKind
import org.jellyfesh.logic.core.DownloadChoices
import org.jellyfesh.logic.core.DownloadError
import org.jellyfesh.logic.core.DownloadItem
import org.jellyfesh.logic.core.DownloadQuality
import org.jellyfesh.logic.core.DownloadSettings
import org.jellyfesh.logic.core.DownloadState
import org.jellyfesh.logic.core.DownloadTags
import org.jellyfesh.logic.core.DownloadTarget
import org.jellyfesh.logic.core.DownloadsPaused
import org.jellyfesh.logic.core.DownloadsSnapshot
import org.jellyfesh.logic.core.MiniPlayerSettings
import org.jellyfesh.logic.core.MiniPlayerSize
import org.jellyfesh.logic.core.NameEdit
import org.jellyfesh.logic.core.NameField
import org.jellyfesh.logic.core.NameIssue
import org.jellyfesh.logic.core.NamePart
import org.jellyfesh.logic.core.NameSeparator
import org.jellyfesh.logic.core.QualityNote
import org.jellyfesh.logic.core.SearchGroup
import org.jellyfesh.logic.core.SearchPage
import org.jellyfesh.logic.core.ShownTemplate
import org.jellyfesh.logic.core.SourceLibrary
import org.jellyfesh.logic.core.SourceLibraryEntry
import org.jellyfesh.logic.core.SourceLibraryList
import org.jellyfesh.logic.core.SourceLibraryPage
import org.jellyfesh.logic.core.SourceLibraryPart
import org.jellyfesh.logic.core.SourceLibrarySnapshot
import org.jellyfesh.logic.core.StreamingQuality

object FfiMappingV8 {
    // ---- shell -> core ---------------------------------------------------------------------------

    fun ffi(quality: StreamingQuality): FStreamingQuality = when (quality) {
        StreamingQuality.Auto -> FStreamingQuality.AUTO
        StreamingQuality.Master -> FStreamingQuality.MASTER
        StreamingQuality.HiRes -> FStreamingQuality.HI_RES
        StreamingQuality.Lossless -> FStreamingQuality.LOSSLESS
        StreamingQuality.High -> FStreamingQuality.HIGH
        StreamingQuality.Normal -> FStreamingQuality.NORMAL
        StreamingQuality.Low -> FStreamingQuality.LOW
    }

    fun ffi(quality: DownloadQuality): FDownloadQuality = when (quality) {
        DownloadQuality.Original -> FDownloadQuality.ORIGINAL
        DownloadQuality.High -> FDownloadQuality.HIGH
        DownloadQuality.Normal -> FDownloadQuality.NORMAL
        DownloadQuality.Low -> FDownloadQuality.LOW
    }

    fun ffi(field: NameField): FTemplateField = when (field) {
        NameField.Artist -> FTemplateField.ARTIST
        NameField.AlbumArtist -> FTemplateField.ALBUM_ARTIST
        NameField.Album -> FTemplateField.ALBUM
        NameField.Title -> FTemplateField.TITLE
        NameField.Track -> FTemplateField.TRACK
        NameField.Disc -> FTemplateField.DISC
        NameField.Year -> FTemplateField.YEAR
        NameField.Source -> FTemplateField.SOURCE
    }

    fun ffi(separator: NameSeparator): FTemplateSeparator = when (separator) {
        NameSeparator.Space -> FTemplateSeparator.SPACE
        NameSeparator.Dash -> FTemplateSeparator.DASH
        NameSeparator.Dot -> FTemplateSeparator.DOT
    }

    fun ffi(part: NamePart): FTemplatePart = when (part) {
        is NamePart.Field -> FTemplatePart.Field(ffi(part.field))
        NamePart.Folder -> FTemplatePart.Folder
        is NamePart.Separator -> FTemplatePart.Separator(ffi(part.separator))
        is NamePart.Text -> FTemplatePart.Text(part.text)
    }

    /** A name picker's edit; an index below 0 (Move Left on the first chip) is 0. */
    fun ffi(edit: NameEdit): FTemplateEdit = when (edit) {
        is NameEdit.Add -> FTemplateEdit.Add(ffi(edit.part))
        is NameEdit.Remove -> FTemplateEdit.Remove(edit.index.coerceAtLeast(0).toUInt())
        is NameEdit.Move -> FTemplateEdit.Move(edit.from.coerceAtLeast(0).toUInt(), edit.to.coerceAtLeast(0).toUInt())
    }

    fun ffi(tags: DownloadTags): FDownloadTags = FDownloadTags(
        title = tags.title,
        artist = tags.artist,
        album = tags.album,
        albumArtist = tags.albumArtist,
        track = tags.track,
        disc = tags.disc,
        year = tags.year,
        genre = tags.genre,
        cover = tags.cover,
        lyrics = tags.lyrics,
    )

    fun ffi(settings: DownloadSettings): FDownloadSettings = FDownloadSettings(
        folder = settings.folder,
        quality = ffi(settings.quality),
        nameTemplate = settings.nameTemplate,
        addMissingTags = settings.addMissingTags,
        tags = ffi(settings.tags),
        saveLrcFiles = settings.saveLrcFiles,
        saveCoverImage = settings.saveCoverImage,
        wifiOnly = settings.wifiOnly,
        atOnce = settings.atOnce.coerceIn(1, 4).toUInt(),
        askEachTime = settings.askEachTime,
    )

    /** The Download sheet's choices (ADR-0041). */
    fun ffi(choices: DownloadChoices): FDownloadChoices = FDownloadChoices(
        folder = choices.folder,
        quality = ffi(choices.quality),
        addMissingTags = choices.addMissingTags,
        tags = ffi(choices.tags),
        saveLrcFiles = choices.saveLrcFiles,
        saveCoverImage = choices.saveCoverImage,
        useNextTime = choices.useNextTime,
        dontAskAgain = choices.dontAskAgain,
    )

    fun ffi(settings: MiniPlayerSettings): FMiniPlayerSettings = FMiniPlayerSettings(
        keepOnTop = settings.keepOnTop,
        openWhenWindowClosed = settings.openWhenWindowClosed,
        showLyricsLine = settings.showLyricsLine,
        androidPip = settings.androidPip,
        layout = FfiMappingV12.ffi(settings.layout),
        shape = FfiMappingV12.ffi(settings.shape),
        size = when (settings.size) {
            MiniPlayerSize.Small -> FMiniPlayerSize.SMALL
            MiniPlayerSize.Medium -> FMiniPlayerSize.MEDIUM
            MiniPlayerSize.Large -> FMiniPlayerSize.LARGE
            MiniPlayerSize.Custom -> FMiniPlayerSize.CUSTOM
        },
        width = settings.width.coerceAtLeast(0).toUInt(),
        height = settings.height.coerceAtLeast(0).toUInt(),
        hideAtEdge = settings.hideAtEdge,
    )

    fun ffi(part: SourceLibraryPart): FSourceLibraryPart = when (part) {
        SourceLibraryPart.LikedSongs -> FSourceLibraryPart.LIKED_SONGS
        SourceLibraryPart.LikedAlbums -> FSourceLibraryPart.LIKED_ALBUMS
        SourceLibraryPart.LikedArtists -> FSourceLibraryPart.LIKED_ARTISTS
        SourceLibraryPart.Playlists -> FSourceLibraryPart.PLAYLISTS
    }

    fun ffi(target: DownloadTarget): FDownloadTarget = when (target) {
        is DownloadTarget.Track -> FDownloadTarget.Track(track = FfiMapping.ffi(target.track))
        is DownloadTarget.Collection -> FDownloadTarget.Collection(plugin = target.plugin, id = target.id, itemKind = FfiMappingV7.ffi(target.kind))
    }

    // ---- core -> shell ---------------------------------------------------------------------------

    fun FStreamingQuality.toLogic(): StreamingQuality = when (this) {
        FStreamingQuality.AUTO -> StreamingQuality.Auto
        FStreamingQuality.MASTER -> StreamingQuality.Master
        FStreamingQuality.HI_RES -> StreamingQuality.HiRes
        FStreamingQuality.LOSSLESS -> StreamingQuality.Lossless
        FStreamingQuality.HIGH -> StreamingQuality.High
        FStreamingQuality.NORMAL -> StreamingQuality.Normal
        FStreamingQuality.LOW -> StreamingQuality.Low
    }

    fun FDownloadQuality.toLogic(): DownloadQuality = when (this) {
        FDownloadQuality.ORIGINAL -> DownloadQuality.Original
        FDownloadQuality.HIGH -> DownloadQuality.High
        FDownloadQuality.NORMAL -> DownloadQuality.Normal
        FDownloadQuality.LOW -> DownloadQuality.Low
    }

    fun FDownloadTags.toLogic(): DownloadTags = DownloadTags(
        title = title,
        artist = artist,
        album = album,
        albumArtist = albumArtist,
        track = track,
        disc = disc,
        year = year,
        genre = genre,
        cover = cover,
        lyrics = lyrics,
    )

    fun FTemplateField.toLogic(): NameField = when (this) {
        FTemplateField.ARTIST -> NameField.Artist
        FTemplateField.ALBUM_ARTIST -> NameField.AlbumArtist
        FTemplateField.ALBUM -> NameField.Album
        FTemplateField.TITLE -> NameField.Title
        FTemplateField.TRACK -> NameField.Track
        FTemplateField.DISC -> NameField.Disc
        FTemplateField.YEAR -> NameField.Year
        FTemplateField.SOURCE -> NameField.Source
    }

    fun FTemplateSeparator.toLogic(): NameSeparator = when (this) {
        FTemplateSeparator.SPACE -> NameSeparator.Space
        FTemplateSeparator.DASH -> NameSeparator.Dash
        FTemplateSeparator.DOT -> NameSeparator.Dot
    }

    fun FTemplatePart.toLogic(): NamePart = when (this) {
        is FTemplatePart.Field -> NamePart.Field(this.field.toLogic())
        is FTemplatePart.Folder -> NamePart.Folder
        is FTemplatePart.Separator -> NamePart.Separator(this.separator.toLogic())
        is FTemplatePart.Text -> NamePart.Text(this.text)
    }

    fun FTemplateIssue.toLogic(): NameIssue = when (this) {
        is FTemplateIssue.Empty -> NameIssue.Empty
        is FTemplateIssue.UnknownField -> NameIssue.UnknownField(this.name)
        is FTemplateIssue.Unclosed -> NameIssue.Unclosed
        is FTemplateIssue.EmptyFolder -> NameIssue.EmptyFolder
        is FTemplateIssue.EndsWithFolder -> NameIssue.EndsWithFolder
        is FTemplateIssue.NoTitle -> NameIssue.NoTitle
    }

    /** File Names as the core shows it (`download_template`). */
    fun shown(template: FDownloadTemplate): ShownTemplate =
        ShownTemplate(template.parts.map { it.toLogic() }, template.issues.map { it.toLogic() }, template.valid, template.preview)

    fun FDownloadSettings.toLogic(): DownloadSettings = DownloadSettings(
        folder = folder,
        quality = quality.toLogic(),
        nameTemplate = nameTemplate,
        addMissingTags = addMissingTags,
        tags = tags.toLogic(),
        saveLrcFiles = saveLrcFiles,
        saveCoverImage = saveCoverImage,
        wifiOnly = wifiOnly,
        atOnce = atOnce.toInt(),
        askEachTime = askEachTime,
    )

    fun FMiniPlayerSettings.toLogic(): MiniPlayerSettings = MiniPlayerSettings(
        keepOnTop = keepOnTop,
        openWhenWindowClosed = openWhenWindowClosed,
        showLyricsLine = showLyricsLine,
        androidPip = androidPip,
        layout = with(FfiMappingV12) { layout.toLogic() },
        shape = with(FfiMappingV12) { shape.toLogic() },
        size = when (size) {
            FMiniPlayerSize.SMALL -> MiniPlayerSize.Small
            FMiniPlayerSize.MEDIUM -> MiniPlayerSize.Medium
            FMiniPlayerSize.LARGE -> MiniPlayerSize.Large
            FMiniPlayerSize.CUSTOM -> MiniPlayerSize.Custom
        },
        width = width.toInt(),
        height = height.toInt(),
        hideAtEdge = hideAtEdge,
    )

    fun FQualityNote.toLogic(): QualityNote = when (this) {
        is FQualityNote.FilesPlayAsTheyAre -> QualityNote.FilesPlayAsTheyAre
        is FQualityNote.SetInService -> QualityNote.SetInService(service)
    }

    fun FSearchGroup.toLogic(): SearchGroup = SearchGroup(kind.toLogicKind(), items.map { it.toLogic() }, next, total?.toInt())

    fun FSearchPage.toLogic(): SearchPage =
        SearchPage(request.toLong(), query, source, kind.toLogicKind(), items.map { it.toLogic() }, next, error)

    fun FSourceLibraryPart.toLogic(): SourceLibraryPart = when (this) {
        FSourceLibraryPart.LIKED_SONGS -> SourceLibraryPart.LikedSongs
        FSourceLibraryPart.LIKED_ALBUMS -> SourceLibraryPart.LikedAlbums
        FSourceLibraryPart.LIKED_ARTISTS -> SourceLibraryPart.LikedArtists
        FSourceLibraryPart.PLAYLISTS -> SourceLibraryPart.Playlists
    }

    fun FSourceLibraryEntry.toLogic(): SourceLibraryEntry = SourceLibraryEntry(item.toLogic(), owned, songsListed)

    fun FSourceLibraryList.toLogic(): SourceLibraryList = SourceLibraryList(
        part = part.toLogic(),
        entries = entries.map { it.toLogic() },
        total = total?.toInt(),
        next = next,
        refreshedAtMs = refreshedAtMs,
        loading = loading,
        error = error,
    )

    fun FSourceLibrary.toLogic(): SourceLibrary = SourceLibrary(plugin, name, attribution, lists.map { it.toLogic() })

    fun FSourceLibrarySnapshot.toLogic(): SourceLibrarySnapshot = SourceLibrarySnapshot(version.toLong(), sources.map { it.toLogic() })

    fun FSourceLibraryPage.toLogic(): SourceLibraryPage =
        SourceLibraryPage(request.toLong(), plugin, part.toLogic(), entries.map { it.toLogic() }, next, error)

    fun FDownloadsPaused.toLogic(): DownloadsPaused = when (this) {
        FDownloadsPaused.OFFLINE -> DownloadsPaused.Offline
        FDownloadsPaused.METERED -> DownloadsPaused.Metered
    }

    fun FDownloadError.toLogic(): DownloadError = when (this) {
        is FDownloadError.NotAllowed -> DownloadError.NotAllowed(service)
        is FDownloadError.NotOffered -> DownloadError.NotOffered(service)
        is FDownloadError.Preview -> DownloadError.Preview(service)
        is FDownloadError.Protected -> DownloadError.Protected(service)
        is FDownloadError.Network -> DownloadError.Network(message)
        is FDownloadError.Storage -> DownloadError.Storage(message)
        is FDownloadError.Other -> DownloadError.Other(message)
    }

    fun FDownloadState.toLogic(): DownloadState = when (this) {
        is FDownloadState.Queued -> DownloadState.Queued
        is FDownloadState.Downloading -> DownloadState.Downloading
        is FDownloadState.Done -> DownloadState.Done
        is FDownloadState.Failed -> DownloadState.Failed(error.toLogic())
    }

    fun FDownloadItem.toLogic(): DownloadItem = DownloadItem(
        id = id.toLong(),
        track = track.toLogic(),
        state = state.toLogic(),
        bytesDone = bytesDone.toLong(),
        bytesTotal = bytesTotal?.toLong(),
        path = path,
        libraryId = libraryId,
        original = original,
        source = source,
    )

    fun FDownloadsSnapshot.toLogic(): DownloadsSnapshot =
        DownloadsSnapshot(version.toLong(), folder, items.map { it.toLogic() }, bytesUsed.toLong(), paused?.toLogic())
}
