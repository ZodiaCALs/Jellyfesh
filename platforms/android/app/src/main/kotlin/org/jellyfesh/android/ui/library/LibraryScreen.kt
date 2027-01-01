package org.jellyfesh.android.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.QueryResult
import org.jellyfesh.android.R
import org.jellyfesh.android.images.ArtKey
import org.jellyfesh.android.ui.LocalChromePadding
import org.jellyfesh.android.ui.LocalWindowWidthDp
import org.jellyfesh.android.ui.theme.ButtonKind
import org.jellyfesh.android.ui.theme.Ground
import org.jellyfesh.android.ui.theme.PillTabs
import org.jellyfesh.android.ui.actions.TrackTarget
import org.jellyfesh.android.ui.actions.rememberHeart
import org.jellyfesh.android.ui.actions.rememberNames
import org.jellyfesh.android.ui.actions.rememberTrackActions
import org.jellyfesh.android.ui.components.PullToRefresh
import org.jellyfesh.android.ui.components.rememberPageRefresh
import org.jellyfesh.android.ui.components.AlbumCard
import org.jellyfesh.android.ui.components.ArtworkImage
import org.jellyfesh.android.ui.components.ChoiceRow
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.EmptyState
import org.jellyfesh.android.ui.components.InitialTile
import org.jellyfesh.android.ui.components.LoadingRow
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.NavRow
import org.jellyfesh.android.ui.components.Notice
import org.jellyfesh.android.ui.components.Overlays
import org.jellyfesh.android.ui.components.ScreenTitle
import org.jellyfesh.android.ui.components.SettingRow
import org.jellyfesh.android.ui.components.TrackRow
import org.jellyfesh.android.ui.components.bleed
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.data.PagedSource
import org.jellyfesh.android.ui.data.rememberPagedGridSource
import org.jellyfesh.android.ui.data.rememberPagedSource
import org.jellyfesh.android.ui.data.rememberPageQuery
import org.jellyfesh.android.ui.nav.LocalNav
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfSwitch
import org.jellyfesh.android.ui.theme.statusBarFade
import org.jellyfesh.logic.library.Refresh
import org.jellyfesh.logic.player.RemoteModel
import org.jellyfesh.logic.nav.ReturnFocus
import org.jellyfesh.logic.core.AlbumSort
import org.jellyfesh.logic.core.CollectionRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.core.TrackSort
import org.jellyfesh.logic.format.Labels
import org.jellyfesh.logic.images.ArtworkSizes
import org.jellyfesh.logic.library.SortMenus
import org.jellyfesh.logic.library.SortOrder
import org.jellyfesh.logic.nav.Layout
import org.jellyfesh.logic.nav.LibrarySection
import android.text.format.Formatter
import androidx.compose.ui.platform.LocalContext
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.SectionHeader
import org.jellyfesh.android.ui.components.SheetAction
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.MiniProgressLine
import org.jellyfesh.logic.core.DownloadError
import org.jellyfesh.logic.core.DownloadItem
import org.jellyfesh.logic.core.DownloadsPaused
import org.jellyfesh.logic.library.DownloadProgress
import org.jellyfesh.logic.library.DownloadsModel
import org.jellyfesh.logic.core.SourceLibraryList
import org.jellyfesh.logic.library.SourceLibraryModel
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.logic.theme.LookPlaces
import org.jellyfesh.tokens.Tokens
import org.jellyfesh.android.ui.theme.rounded
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import org.jellyfesh.android.ui.Page
import org.jellyfesh.android.ui.motion.SectionRoom
import org.jellyfesh.android.ui.motion.SectionTop
import org.jellyfesh.android.ui.motion.Sections
import org.jellyfesh.android.ui.motion.follows
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.Tab
import org.jellyfesh.android.ui.motion.cascades
import org.jellyfesh.android.ui.motion.glides
import org.jellyfesh.android.ui.motion.rememberCascade
import org.jellyfesh.android.ui.motion.rememberGlide
import org.jellyfesh.android.ui.motion.rememberRowMoves

/**
 * A library page (docs/ui.md, "Navigation"): Albums, Artists, Songs, Playlists, Favourites or
 * Downloads, under its own title. In the phone layout the Library tab switches between them with
 * Jellyfesh Web's pills above the title, in the look's order and only those the look keeps
 * (ADR-0020); wider windows open each from the sidebar.
 */
@Composable
fun LibraryScreen(chosen: LibrarySection, state: CoreState) {
    val nav = LocalNav.current
    val sections = LookPlaces.librarySections(Jf.look)
    val section = LookPlaces.shown(chosen, sections)
    val phone = !Layout.isWide(LocalWindowWidthDp.current)
    // Pull to refresh (ADR-0044): the core reloads the sources' parts of the place; the library's
    // own rows follow the library as it changes. Downloads has nothing to reload.
    val refresh = rememberPageRefresh({ Refresh.pageOf(section) })
    PullToRefresh(refresh.refreshing, onRefresh = refresh::refresh, enabled = section != LibrarySection.Downloads) {
        if (!phone) {
            SectionList(state, LibraryHead(section))
            return@PullToRefresh
        }
        Sections(
            section,
            sections,
            Modifier.fillMaxSize().statusBarFade(),
            top = {
                PillTabs(
                    options = sections,
                    selected = section,
                    label = { stringResource(sectionLabel(it)) },
                    onSelect = { nav.openLibrary(it) },
                    description = stringResource(R.string.a11y_library_sections),
                    modifier = Modifier.windowInsetsPadding(WindowInsets.statusBars).padding(start = 16.dp, end = 16.dp, top = 8.dp),
                )
            },
        ) { shown, here, top -> Page(Tab.Library, Screen.Library(shown)) { SectionList(state, LibraryHead(shown, top, here)) } }
    }
}

@Composable
private fun SectionList(state: CoreState, head: LibraryHead) {
    when (head.section) {
        LibrarySection.Albums -> AlbumsGrid(state, head)
        LibrarySection.Artists -> ArtistsList(state, head)
        LibrarySection.Songs -> SongsList(state, head)
        LibrarySection.Playlists -> PlaylistsList(state, head)
        LibrarySection.Favorites -> FavouritesList(state, head)
        LibrarySection.Downloads -> DownloadsPage(state, head)
    }
}

/** What a section's list begins with: its title, under the phone's tabs ([top]), which scroll with the list that is [shown]. */
private class LibraryHead(val section: LibrarySection, val top: SectionTop? = null, private val shown: Boolean = true) {
    @Composable
    fun Title(actions: @Composable RowScope.() -> Unit = {}) {
        Column(if (top == null) Modifier.windowInsetsPadding(WindowInsets.statusBars) else Modifier) {
            if (top != null) SectionRoom(top)
            ScreenTitle(stringResource(sectionLabel(section)), actions = actions)
        }
    }

    @Composable
    fun listState(): LazyListState = rememberLazyListState(0, top?.startOffset ?: 0).also { top?.follows(it, shown) }

    @Composable
    fun gridState(): LazyGridState = rememberLazyGridState(0, top?.startOffset ?: 0).also { top?.follows(it, shown) }

    /** The list fades out under the status bar; with tabs over it the two do together. */
    @Composable
    fun Modifier.fades(): Modifier = if (top == null) statusBarFade() else this
}

fun sectionLabel(section: LibrarySection): Int = when (section) {
    LibrarySection.Albums -> R.string.section_albums
    LibrarySection.Artists -> R.string.section_artists
    LibrarySection.Songs -> R.string.section_songs
    LibrarySection.Playlists -> R.string.section_playlists
    LibrarySection.Favorites -> R.string.section_favourites
    LibrarySection.Downloads -> R.string.section_downloads
}

/**
 * Downloads (docs/ui.md, "Downloads"; ADR-0025), on the core's Downloads slice ([DownloadsModel]):
 * Play and Shuffle with "{n} songs · {size} used"; the line while the core pauses downloads
 * (offline, or a metered network with Pause on Metered Connections on); In Progress, each download with "Waiting",
 * its percentage, or the failure and Try Again, and Cancel; then the downloaded songs by album,
 * Remove Download… (asks first) on each song and on a whole album. Empty: "No Downloads Yet".
 */
@Composable
private fun DownloadsPage(state: CoreState, head: LibraryHead) {
    val graph = LocalGraph.current
    // Try Again on Android 8 and 9 goes through storage access too (ADR-0025 §2).
    val gate = LocalDownloadGate.current
    val retry: (Command) -> Unit = { command -> gate?.download(command) ?: graph.send(command) }
    val overlays = LocalOverlays.current
    val actions = rememberTrackActions()
    val context = LocalContext.current
    val downloads = state.downloads
    val first = rememberCascade(ready = true)
    val rows = rememberRowMoves()
    val inProgress = DownloadsModel.inProgress(downloads)
    val albums = DownloadsModel.albums(downloads)
    val songs = albums.sumOf { it.items.size }
    val playing = state.nowPlaying?.track
    val removeConfirm = stringResource(R.string.download_remove_confirm)
    val songMessage = stringResource(R.string.download_remove_song_message)
    val albumMessage = stringResource(R.string.download_remove_album_message)
    val removeLabel = stringResource(R.string.download_remove)
    val unknownAlbum = stringResource(R.string.downloads_unknown_album)
    // "Remove the Download of “Name”?" (docs/ui.md, "Steps that ask first"), for a song or a whole album.
    fun askToRemove(name: String, message: String, items: List<DownloadItem>) {
        val title = context.getString(R.string.download_remove_title, name)
        overlays.confirm(title, message, removeConfirm, destructive = true) { DownloadsModel.remove(items).forEach { graph.send(it) } }
    }
    LazyColumn(with(head) { Modifier.fillMaxSize().fades() }, head.listState(), contentPadding = listPadding()) {
        item(key = "header") { head.Title() }
        item(key = "storage") { StorageOffNotice() }
        if (downloads.items.isEmpty()) {
            item(key = "empty") { EmptyState(R.drawable.ic_download, stringResource(R.string.downloads_empty_title), stringResource(R.string.downloads_empty_body)) }
            return@LazyColumn
        }
        if (songs > 0) {
            item(key = "play") {
                Column(Modifier.padding(horizontal = 16.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        JfButton(stringResource(R.string.action_play), { DownloadsModel.play(downloads, shuffle = false)?.let(graph::send) }, style = ButtonStyle.Accent, icon = R.drawable.ic_play)
                        JfButton(stringResource(R.string.action_shuffle), { DownloadsModel.play(downloads, shuffle = true)?.let(graph::send) }, icon = R.drawable.ic_shuffle)
                    }
                    val used = stringResource(R.string.downloads_used, Formatter.formatFileSize(context, downloads.bytesUsed))
                    JfText("${pluralStringResource(R.plurals.count_songs, songs, songs)} · $used", style = JfType.small, color = Jf.colors.ink70)
                }
            }
        }
        downloads.paused?.let { paused ->
            item(key = "paused") {
                Notice(stringResource(if (paused == DownloadsPaused.Offline) R.string.downloads_paused_offline else R.string.downloads_paused_metered))
            }
        }
        if (inProgress.isNotEmpty()) {
            item(key = "progress-h") { SectionHeader(stringResource(R.string.downloads_in_progress)) }
            items(inProgress, key = { "dl-${it.id}" }) { item -> DownloadProgressRow(item, graph::send, retry, glides(rows)) }
        }
        albums.forEach { album ->
            val title = album.album ?: unknownAlbum
            item(key = "album-${album.key}") {
                SectionHeader(title, action = {
                    JfIconButton(R.drawable.ic_more, stringResource(R.string.action_more), {
                        overlays.showActions(
                            title,
                            null,
                            listOf(SheetAction(removeLabel, R.drawable.ic_trash, destructive = true) { askToRemove(title, albumMessage, album.items) }),
                        )
                    }, ground = Ground.Card)
                })
            }
            itemsIndexed(album.items, key = { _, it -> "done-${it.id}" }) { index, item ->
                val track = item.track
                val target = TrackTarget.of(DownloadsModel.track(item), track.title, track.artist, downloaded = true)
                TrackRow(
                    modifier = Modifier.cascades(first, index).then(glides(rows)),
                    title = track.title,
                    subtitle = track.artist,
                    onClick = { graph.send(DownloadsModel.playFrom(album, index)) },
                    art = track.artworkUrl?.let(ArtKey::Url),
                    durationMs = track.durationMs,
                    playing = DownloadsModel.track(item) == playing || TrackRef.Source(track) == playing,
                    // The song menu, with Remove Download… (asks first).
                    onMore = {
                        actions.showFor(
                            target,
                            extra = listOf(SheetAction(removeLabel, R.drawable.ic_trash, destructive = true) { askToRemove(track.title, songMessage, listOf(item)) }),
                        )
                    },
                    // Under their album's heading the rows leave the album out, as on its page; each says its source.
                    heart = rememberHeart(target.track),
                    returnKey = ReturnFocus.song(target.track),
                    names = rememberNames(actions, target, showAlbum = false, note = item.source.takeIf { it.isNotBlank() }),
                )
            }
        }
    }
}

/** A download on its way: the song, "Waiting", its percentage or the failure with Try Again, and Cancel. */
@Composable
private fun DownloadProgressRow(item: DownloadItem, send: (Command) -> Long, retry: (Command) -> Unit, modifier: Modifier = Modifier) {
    val colors = Jf.colors
    val progress = DownloadsModel.progress(item)
    val status = when (progress) {
        DownloadProgress.Waiting, null -> stringResource(R.string.downloads_waiting)
        is DownloadProgress.Downloading -> progress.percent?.let { stringResource(R.string.downloads_percent, it) } ?: stringResource(R.string.downloads_downloading)
        is DownloadProgress.Failed -> downloadErrorText(progress.error)
    }
    Row(
        modifier.fillMaxWidth().padding(start = 16.dp, end = 8.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            JfText(item.track.title, style = JfType.listTitle, maxLines = 1)
            JfText(
                listOfNotNull(item.track.artist, item.source.takeIf { it.isNotBlank() }, status).joinToString(" · "),
                style = JfType.listSecondary,
                color = if (progress is DownloadProgress.Failed) colors.danger else colors.ink70,
                maxLines = 2,
            )
            if (progress is DownloadProgress.Downloading) {
                val fraction = rememberGlide((progress.percent ?: 0) / 100f, Jf.effects.moves.value)
                MiniProgressLine({ fraction.value }, Modifier.padding(top = 4.dp), inset = 0.dp)
            }
        }
        if (progress is DownloadProgress.Failed) {
            JfButton(stringResource(R.string.downloads_try_again), { retry(DownloadsModel.retry(item)) }, kind = ButtonKind.Small)
        }
        JfIconButton(R.drawable.ic_close, stringResource(R.string.action_cancel), { send(DownloadsModel.cancel(item)) })
    }
}

/** Why a download failed, as the app words it. */
@Composable
private fun downloadErrorText(error: DownloadError): String = when (error) {
    is DownloadError.NotAllowed -> stringResource(R.string.download_error_not_allowed, error.service)
    is DownloadError.NotOffered -> stringResource(R.string.download_error_not_offered, error.service)
    is DownloadError.Preview -> stringResource(R.string.download_error_preview, error.service)
    is DownloadError.Protected -> stringResource(R.string.download_error_protected, error.service)
    is DownloadError.Network -> error.message
    is DownloadError.Storage -> error.message
    is DownloadError.Other -> error.message
}

/** Shared bottom space: the floating chrome plus a margin. */
@Composable
fun listPadding(): PaddingValues = PaddingValues(bottom = LocalChromePadding.current.calculateBottomPadding() + 16.dp)

@Composable
private fun AlbumsGrid(state: CoreState, head: LibraryHead) {
    val nav = LocalNav.current
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val actions = rememberTrackActions()
    var sortField by rememberSaveable { mutableStateOf(SortMenus.DEFAULT_ALBUMS.field) }
    var descending by rememberSaveable { mutableStateOf(SortMenus.DEFAULT_ALBUMS.descending) }
    val order = SortOrder(sortField, descending)
    val gridState = head.gridState()
    val albums = rememberPagedGridSource(gridState, state.libraryRevision, order, rowOffset = 1) { core, offset, limit ->
        core.albumsSorted(order.field, order.descending, offset, limit)
    }
    val first = rememberCascade(albums.count > 0)
    val sortTitle = stringResource(R.string.sort_albums)
    val cellPx = with(LocalDensity.current) { 180.dp.roundToPx() }
    // The sources' liked albums after the library's (v0.0.10), as Favourites shows its likes.
    val sourcePages = rememberSourceLibraryPages()
    val showMore: (String, SourceLibraryList) -> Unit = { plugin, list ->
        SourceLibraryModel.showMore(plugin, list, sourcePages.value)?.let { sourcePages.value = SourceLibraryModel.moreSent(sourcePages.value, plugin, list, graph.send(it)) }
    }
    LazyVerticalGrid(
        columns = GridCells.Adaptive(150.dp),
        state = gridState,
        modifier = with(head) { Modifier.fillMaxSize().fades() },
        contentPadding = PaddingValues(start = 12.dp, end = 12.dp, bottom = listPadding().calculateBottomPadding()),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item(key = "header", span = { GridItemSpan(maxLineSpan) }) {
            Column(Modifier.bleed(12.dp)) {
                head.Title {
                    SortButton(sortTitle, stringResource(albumSortLabel(order.field)), order.descending) {
                        showSortMenu(
                            overlays,
                            sortTitle,
                            SortMenus.ALBUM_FIELDS,
                            { stringResource(albumSortLabel(it)) },
                            { SortOrder(sortField, descending) },
                            SortMenus::album,
                        ) { chosen ->
                            sortField = chosen.field
                            descending = chosen.descending
                        }
                    }
                }
            }
        }
        pagedStates(albums, emptyTitle = R.string.albums_empty_title, emptyBody = R.string.albums_empty_body)
        items(albums.count, key = { i -> albums[i]?.id ?: "pending-$i" }) { i ->
            val album = albums[i]
            if (album != null) {
                AlbumCard(
                    modifier = Modifier.cascades(first, i, cover = true),
                    artist = album.albumArtist,
                    title = album.title,
                    subtitle = album.albumArtist ?: stringResource(R.string.unknown_artist),
                    art = ArtKey.ofHash(album.artworkHash),
                    sizePx = ArtworkSizes.bucket(cellPx),
                    onClick = { nav.openAlbum(album.id, album.title) },
                    returnKey = ReturnFocus.album(album.id),
                    onMenu = { actions.showForAlbum(album.id, album.title, album.albumArtist) },
                    onPlay = { graph.send(Command.PlayCollection(CollectionRef.Album(album.id), 0, false)) },
                )
            }
        }
        sourceLibrarySections(
            SourceLibraryModel.likedAlbums(state.sourceLibrary),
            sourcePages.value,
            titled = false,
            playing = state.nowPlaying?.track,
            send = graph::send,
            push = nav::push,
            actions = actions,
            onShowMore = showMore,
            bleed = 12.dp,
        )
    }
}

fun albumSortLabel(sort: AlbumSort): Int = when (sort) {
    AlbumSort.Title -> R.string.sort_title
    AlbumSort.Artist -> R.string.sort_artist
    AlbumSort.Year -> R.string.sort_year
    AlbumSort.Added -> R.string.sort_added
}

fun songSortLabel(sort: TrackSort): Int = when (sort) {
    TrackSort.Title -> R.string.sort_title
    TrackSort.Artist -> R.string.sort_artist
    TrackSort.Album -> R.string.sort_album
    TrackSort.Year -> R.string.sort_year
    TrackSort.Added -> R.string.sort_added
    // Not in the Songs menu (SortMenus.SONG_FIELDS).
    TrackSort.Duration -> R.string.info_length
    TrackSort.Path -> R.string.info_file
}

/** The sort menu's button beside the page's title, as on Jellyfesh Web: the order in use; it opens the menu. */
@Composable
private fun SortButton(title: String, field: String, descending: Boolean, onClick: () -> Unit) {
    val spoken = listOfNotNull(title, field, stringResource(R.string.sort_descending).takeIf { descending }).joinToString(", ")
    JfButton(field, onClick, icon = R.drawable.ic_sort, menu = true, description = spoken)
}

/**
 * A sort menu as a sheet (docs/ui.md): the fields, each starting in its own direction
 * ([SortMenus]), then Descending. [current] is read while the sheet shows, so the switch follows.
 */
private fun <F> showSortMenu(
    overlays: Overlays,
    title: String,
    fields: List<F>,
    label: @Composable (F) -> String,
    current: () -> SortOrder<F>,
    start: (F) -> SortOrder<F>,
    onChange: (SortOrder<F>) -> Unit,
) {
    overlays.showSheet(title) { dismiss ->
        val order = current()
        Column(Modifier.selectableGroup().padding(top = 4.dp)) {
            fields.forEach { field ->
                ChoiceRow(label(field), field == order.field, {
                    onChange(start(field))
                    dismiss()
                })
            }
        }
        Divider()
        SettingRow(stringResource(R.string.sort_descending), Modifier.padding(horizontal = 4.dp)) {
            JfSwitch(order.descending, { onChange(SortMenus.descending(order, it)) })
        }
    }
}

/** Empty, loading and failure rows of a paged grid. */
private fun androidx.compose.foundation.lazy.grid.LazyGridScope.pagedStates(source: PagedSource<*>, emptyTitle: Int, emptyBody: Int) {
    val failure = source.failure
    when {
        failure is QueryResult.NotAvailable -> item(key = "state", span = { GridItemSpan(maxLineSpan) }) { Notice(stringResource(R.string.not_available_yet)) }
        failure is QueryResult.Failed -> item(key = "state", span = { GridItemSpan(maxLineSpan) }) { Notice(stringResource(R.string.query_failed, failure.message), warning = true) }
        source.isLoading -> item(key = "state", span = { GridItemSpan(maxLineSpan) }) { LoadingRow() }
        source.complete && source.count == 0 -> item(key = "state", span = { GridItemSpan(maxLineSpan) }) {
            EmptyState(R.drawable.ic_album, stringResource(emptyTitle), stringResource(emptyBody)) { LibraryAccessButtons() }
        }
    }
}

/** Empty, loading and failure rows of a paged list. */
fun LazyListScope.pagedStates(source: PagedSource<*>, icon: Int, emptyTitle: Int, emptyBody: Int?, emptyAction: (@Composable () -> Unit)? = null) {
    val failure = source.failure
    when {
        failure is QueryResult.NotAvailable -> item(key = "state") { Notice(stringResource(R.string.not_available_yet)) }
        failure is QueryResult.Failed -> item(key = "state") { Notice(stringResource(R.string.query_failed, failure.message), warning = true) }
        source.isLoading -> item(key = "state") { LoadingRow() }
        source.complete && source.count == 0 -> item(key = "state") {
            EmptyState(icon, stringResource(emptyTitle), emptyBody?.let { stringResource(it) }, action = emptyAction)
        }
    }
}

@Composable
private fun ArtistsList(state: CoreState, head: LibraryHead) {
    val nav = LocalNav.current
    val graph = LocalGraph.current
    val actions = rememberTrackActions()
    val listState = head.listState()
    val artists = rememberPagedSource(listState, state.libraryRevision, rowOffset = 1) { core, offset, limit -> core.artists(offset, limit) }
    val first = rememberCascade(artists.count > 0)
    // The sources' followed artists after the library's (v0.0.10), as Favourites shows its likes.
    val sourcePages = rememberSourceLibraryPages()
    val showMore: (String, SourceLibraryList) -> Unit = { plugin, list ->
        SourceLibraryModel.showMore(plugin, list, sourcePages.value)?.let { sourcePages.value = SourceLibraryModel.moreSent(sourcePages.value, plugin, list, graph.send(it)) }
    }
    LazyColumn(with(head) { Modifier.fillMaxSize().fades() }, listState, contentPadding = listPadding()) {
        item(key = "header") { head.Title() }
        pagedStates(artists, R.drawable.ic_artist, R.string.artists_empty_title, R.string.artists_empty_body) { LibraryAccessButtons() }
        items(artists.count, key = { i -> artists[i]?.id ?: "pending-$i" }) { i ->
            val artist = artists[i]
            if (artist != null) {
                NavRow(
                    modifier = Modifier.cascades(first, i),
                    title = artist.name,
                    subtitle = pluralStringResource(R.plurals.count_songs, artist.trackCount, artist.trackCount),
                    onClick = { nav.openArtist(artist.id, artist.name) },
                    returnKey = ReturnFocus.artist(artist.id),
                    leading = { InitialTile(artist.name) },
                    onMore = { actions.showForCollection(artist.name, null, CollectionRef.Artist(artist.id)) },
                )
            }
        }
        sourceLibrarySections(
            SourceLibraryModel.followedArtists(state.sourceLibrary),
            sourcePages.value,
            titled = false,
            playing = state.nowPlaying?.track,
            send = graph::send,
            push = nav::push,
            actions = actions,
            onShowMore = showMore,
        )
    }
}

@Composable
private fun SongsList(state: CoreState, head: LibraryHead) {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val actions = rememberTrackActions()
    val listState = head.listState()
    var sortField by rememberSaveable { mutableStateOf(SortMenus.DEFAULT_SONGS.field) }
    var descending by rememberSaveable { mutableStateOf(SortMenus.DEFAULT_SONGS.descending) }
    val order = SortOrder(sortField, descending)
    val songs = rememberPagedSource(listState, state.libraryRevision, order, rowOffset = 2) { core, offset, limit ->
        core.tracks(SortMenus.songsQuery(order, offset, limit))
    }
    val first = rememberCascade(songs.count > 0)
    val sortTitle = stringResource(R.string.sort_songs)
    val playing = state.nowPlaying?.track
    LazyColumn(with(head) { Modifier.fillMaxSize().fades() }, listState, contentPadding = listPadding()) {
        item(key = "header") {
            head.Title {
                SortButton(sortTitle, stringResource(songSortLabel(order.field)), order.descending) {
                    showSortMenu(
                        overlays,
                        sortTitle,
                        SortMenus.SONG_FIELDS,
                        { stringResource(songSortLabel(it)) },
                        { SortOrder(sortField, descending) },
                        SortMenus::song,
                    ) { chosen ->
                        sortField = chosen.field
                        descending = chosen.descending
                    }
                }
            }
        }
        item(key = "play") {
            // Every song in this order, read or not: the core plays the whole library.
            PlayButtons(
                onPlay = { graph.send(Command.PlayCollection(SortMenus.allSongs(order), 0, false)) },
                onShuffle = { graph.send(Command.PlayCollection(SortMenus.allSongs(order), 0, true)) },
            )
        }
        pagedStates(songs, R.drawable.ic_song, R.string.songs_empty_title, R.string.songs_empty_body) { LibraryAccessButtons() }
        items(songs.count, key = { i -> songs[i]?.id ?: "pending-$i" }) { i ->
            val track = songs[i]
            if (track != null) {
                val ref = TrackRef.Library(track.id)
                val subtitle = Labels.artistAlbum(track.artist, track.album)
                val target = TrackTarget(ref, track.title, subtitle, track.albumId, track.album, artist = track.artist)
                TrackRow(
                    modifier = Modifier.cascades(first, i),
                    title = track.title,
                    subtitle = subtitle,
                    art = ArtKey.ofHash(track.artworkHash),
                    durationMs = track.durationMs,
                    playing = ref == playing,
                    onClick = { graph.send(Command.PlayCollection(SortMenus.allSongs(order), i, false)) },
                    onMore = { actions.showFor(target) },
                    heart = rememberHeart(ref),
                    returnKey = ReturnFocus.song(ref),
                    names = rememberNames(actions, target),
                )
            }
        }
    }
}

/** From this width a page's header stands at its start and its buttons keep their own width. */
internal val WIDE_PAGE = 600.dp

/**
 * Play and Shuffle side by side: across a phone, and as wide as their words from [WIDE_PAGE], where the
 * page has room. [centred] is for a page whose header is in the middle.
 */
@Composable
fun PlayButtons(onPlay: () -> Unit, onShuffle: () -> Unit, modifier: Modifier = Modifier, centred: Boolean = false, extra: (@Composable () -> Unit)? = null) {
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val wide = maxWidth >= WIDE_PAGE
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp, if (centred) Alignment.CenterHorizontally else Alignment.Start),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val share = if (wide) Modifier.widthIn(min = 128.dp) else Modifier.weight(1f)
            JfButton(stringResource(R.string.action_play), onPlay, share, ButtonStyle.Accent, icon = R.drawable.ic_play)
            JfButton(stringResource(R.string.action_shuffle), onShuffle, share, icon = R.drawable.ic_shuffle)
            extra?.invoke()
        }
    }
}

/**
 * Playlists (docs/ui.md): New Playlist… (asks for the name first) and Import Playlist…, then the
 * playlists; each one's More menu adds Rename…, Export Playlist… and Delete Playlist….
 */
@Composable
private fun PlaylistsList(state: CoreState, head: LibraryHead) {
    val nav = LocalNav.current
    val graph = LocalGraph.current
    val actions = rememberTrackActions()
    val sourcePages = rememberSourceLibraryPages()
    val showMore: (String, SourceLibraryList) -> Unit = { plugin, list ->
        SourceLibraryModel.showMore(plugin, list, sourcePages.value)?.let { sourcePages.value = SourceLibraryModel.moreSent(sourcePages.value, plugin, list, graph.send(it)) }
    }
    val transfer = rememberPlaylistTransfer()
    val playlistActions = rememberPlaylistActions(transfer)
    val playlists by rememberPageQuery("playlists", state.libraryRevision) { it.playlists() }
    val newLabel = stringResource(R.string.action_new_playlist)
    val first = rememberCascade(playlists is QueryResult.Ok)
    val rows = rememberRowMoves()
    LazyColumn(with(head) { Modifier.fillMaxSize().fades() }, head.listState(), contentPadding = listPadding()) {
        item(key = "header") { head.Title() }
        item(key = "new") {
            Row(Modifier.padding(horizontal = 16.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                JfButton(newLabel, playlistActions::create, icon = R.drawable.ic_add)
                JfButton(stringResource(R.string.action_import_playlist), transfer.import, icon = R.drawable.ic_import)
            }
        }
        when (val p = playlists) {
            QueryResult.Loading -> item(key = "state") { LoadingRow() }
            is QueryResult.NotAvailable -> item(key = "state") { Notice(stringResource(R.string.not_available_yet)) }
            is QueryResult.Failed -> item(key = "state") { Notice(stringResource(R.string.query_failed, p.message), warning = true) }
            is QueryResult.Ok -> {
                if (p.value.isEmpty()) {
                    item(key = "state") {
                        EmptyState(R.drawable.ic_playlist, stringResource(R.string.playlists_empty_title), stringResource(R.string.playlists_empty_body)) {
                            JfButton(newLabel, playlistActions::create, style = ButtonStyle.Accent, icon = R.drawable.ic_add)
                        }
                    }
                }
                items(p.value.size, key = { p.value[it].id }) { i ->
                    val playlist = p.value[i]
                    val subtitle = pluralStringResource(R.plurals.count_songs, playlist.entryCount, playlist.entryCount)
                    NavRow(
                        modifier = Modifier.cascades(first, i).then(glides(rows)),
                        title = playlist.name,
                        subtitle = subtitle,
                        onClick = { nav.openPlaylist(playlist.id, playlist.name) },
                        returnKey = ReturnFocus.playlist(playlist.id),
                        leading = {
                            if (playlist.artworkHash != null) {
                                ArtworkImage(ArtKey.ofHash(playlist.artworkHash), playlist.name, 40.dp, rounded(Tokens.Artwork.radiusList.dp))
                            } else {
                                InitialTile(playlist.name, icon = R.drawable.ic_playlist)
                            }
                        },
                        onMore = {
                            actions.showForCollection(
                                playlist.name,
                                subtitle,
                                CollectionRef.Playlist(playlist.id),
                                extra = playlistActions.items(playlist.id, playlist.name),
                            )
                        },
                    )
                }
            }
        }
        // Then the sources' playlists, one section per signed-in source (ADR-0024).
        sourceLibrarySections(
            SourceLibraryModel.playlists(state.sourceLibrary),
            sourcePages.value,
            titled = false,
            playing = state.nowPlaying?.track,
            send = graph::send,
            push = nav::push,
            actions = actions,
            onShowMore = showMore,
        )
    }
}

@Composable
private fun FavouritesList(state: CoreState, head: LibraryHead) {
    val graph = LocalGraph.current
    val nav = LocalNav.current
    val actions = rememberTrackActions()
    val sourcePages = rememberSourceLibraryPages()
    val showMore: (String, SourceLibraryList) -> Unit = { plugin, list ->
        SourceLibraryModel.showMore(plugin, list, sourcePages.value)?.let { sourcePages.value = SourceLibraryModel.moreSent(sourcePages.value, plugin, list, graph.send(it)) }
    }
    val listState = head.listState()
    val favourites = rememberPagedSource(listState, state.libraryRevision, rowOffset = 2) { core, offset, limit -> core.favorites(offset, limit) }
    val first = rememberCascade(favourites.count > 0)
    val playing = state.nowPlaying?.track
    LazyColumn(with(head) { Modifier.fillMaxSize().fades() }, listState, contentPadding = listPadding()) {
        item(key = "header") { head.Title() }
        item(key = "play") {
            PlayButtons(
                onPlay = { graph.send(Command.PlayCollection(CollectionRef.Favorites, 0, false)) },
                onShuffle = { graph.send(Command.PlayCollection(CollectionRef.Favorites, 0, true)) },
                // Radio (v0.1.0, ADR-0035): songs like the liked ones, here and in the sources.
                extra = { JfButton(stringResource(R.string.radio), { graph.send(Command.StartRadio) }, icon = R.drawable.ic_radio) },
            )
        }
        pagedStates(favourites, R.drawable.ic_heart, R.string.favourites_empty_title, R.string.favourites_empty_body)
        items(favourites.count, key = { i -> favourites[i]?.let { "f-$i-${it.track}" } ?: "pending-$i" }) { i ->
            val row = favourites[i]
            if (row != null) {
                val subtitle = Labels.artistAlbum(row.artist, row.album)
                val target = TrackTarget.ofRow(row, subtitle, favorite = true)
                TrackRow(
                    modifier = Modifier.cascades(first, i),
                    title = row.title,
                    subtitle = subtitle,
                    art = ArtKey.ofHash(row.artworkHash) ?: ArtKey.of(row.artwork),
                    durationMs = row.durationMs,
                    playing = row.track == playing,
                    missing = row.missing,
                    downloaded = row.downloaded,
                    onClick = { graph.send(Command.PlayCollection(CollectionRef.Favorites, i, false)) },
                    onMore = { actions.showFor(target) },
                    heart = rememberHeart(row.track, known = true),
                    returnKey = ReturnFocus.song(row.track),
                    names = rememberNames(actions, target),
                )
            }
        }
        // Then each signed-in source's likes: its songs, albums and artists (ADR-0024).
        sourceLibrarySections(
            SourceLibraryModel.likes(state.sourceLibrary),
            sourcePages.value,
            titled = true,
            playing = playing,
            send = graph::send,
            push = nav::push,
            actions = actions,
            onShowMore = showMore,
            remote = { RemoteModel.isRemoteSource(state.sources, it) },
        )
    }
}
