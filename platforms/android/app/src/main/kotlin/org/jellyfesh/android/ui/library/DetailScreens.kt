package org.jellyfesh.android.ui.library

import org.jellyfesh.logic.nav.ReturnFocus
import org.jellyfesh.logic.core.ItemRef
import org.jellyfesh.android.ui.player.KnownInfo
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.launch
import org.jellyfesh.android.QueryResult
import org.jellyfesh.android.R
import org.jellyfesh.android.images.ArtKey
import org.jellyfesh.android.ui.statusBarInset
import org.jellyfesh.android.ui.actions.TrackTarget
import org.jellyfesh.android.ui.actions.rememberHeart
import org.jellyfesh.android.ui.actions.rememberNames
import org.jellyfesh.android.ui.actions.rememberTrackActions
import org.jellyfesh.android.ui.components.AlbumCard
import org.jellyfesh.android.ui.components.ArtworkFill
import org.jellyfesh.android.ui.components.ArtworkImage
import org.jellyfesh.android.ui.components.BackBar
import org.jellyfesh.android.ui.components.EmptyState
import org.jellyfesh.android.ui.components.JfIcon
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LoadingRow
import org.jellyfesh.android.ui.components.Notice
import org.jellyfesh.android.ui.components.SectionHeader
import org.jellyfesh.android.ui.components.SheetAction
import org.jellyfesh.android.ui.components.bleed
import org.jellyfesh.android.ui.components.PullToRefresh
import org.jellyfesh.android.ui.components.rememberPageRefresh
import org.jellyfesh.logic.core.RefreshPage
import org.jellyfesh.android.ui.components.TrackRow
import org.jellyfesh.android.ui.components.TrackRowWaiting
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.data.rememberPagedSource
import org.jellyfesh.android.ui.data.rememberPageQuery
import org.jellyfesh.android.ui.nav.LocalNav
import org.jellyfesh.android.ui.theme.IconKind
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.rememberSoftFill
import org.jellyfesh.android.ui.theme.fadeUnderTop
import org.jellyfesh.logic.core.CollectionRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.format.Labels
import org.jellyfesh.logic.format.TimeFormat
import org.jellyfesh.logic.images.ArtworkSizes
import org.jellyfesh.logic.library.ArtistMatch
import org.jellyfesh.logic.playlist.PendingMove
import org.jellyfesh.logic.playlist.PlaylistDrag
import org.jellyfesh.logic.playlist.PlaylistReorder
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.tokens.Tokens
import org.jellyfesh.android.ui.theme.rounded
import androidx.compose.foundation.background
import org.jellyfesh.android.ui.motion.glides
import org.jellyfesh.android.ui.motion.makesRoom
import org.jellyfesh.android.ui.motion.rememberRowMoves
import org.jellyfesh.android.ui.motion.LocalFlights
import org.jellyfesh.android.ui.motion.Origin
import org.jellyfesh.android.ui.motion.Perch
import org.jellyfesh.android.ui.motion.cascades
import org.jellyfesh.android.ui.motion.part
import org.jellyfesh.android.ui.motion.perch
import org.jellyfesh.android.ui.motion.rememberCascade
import org.jellyfesh.android.ui.nav.LocalPageKey
import org.jellyfesh.android.ui.theme.jfShadow
import org.jellyfesh.android.ui.motion.underFinger

/** The place of this page's own cover, which the card it was opened from flies to. */
@Composable
internal fun rememberPagePerch(): Perch? {
    val page = LocalPageKey.current
    return remember(page) { page?.let { Perch(it, Perch.OWN) } }
}

/** What the card showed that this page was opened from: the page shows it until it has read its own. */
@Composable
internal fun rememberOrigin(): Origin? {
    val page = LocalPageKey.current
    val flights = LocalFlights.current
    return remember(page) { page?.let { flights?.origin(it) } }
}

/** The large artwork, title and facts at the top of a detail screen. */
@Composable
private fun DetailHeader(art: ArtKey?, title: String, subtitle: String?, facts: String?) {
    Column(
        Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        ArtworkImage(art, title, 220.dp, rounded(Tokens.Artwork.radiusGrid.dp), Modifier.padding(bottom = 10.dp).perch(rememberPagePerch(), art, title, gridRadius()))
        JfText(title, style = JfType.title, textAlign = TextAlign.Center, modifier = Modifier.part(0).semantics { heading() })
        if (subtitle != null) JfText(subtitle, style = JfType.nowPlayingArtist, color = Jf.colors.ink70, textAlign = TextAlign.Center, modifier = Modifier.part(1))
        // Its line is there before it is read, so nothing under it moves when it comes.
        JfText(facts ?: " ", style = JfType.listSecondary, color = Jf.colors.ink70, textAlign = TextAlign.Center, modifier = Modifier.part(1))
    }
}

/** How far a detail screen fades out under its back bar and the status bar. */
@Composable
fun barFade(): androidx.compose.ui.unit.Dp = statusBarInset() + 64.dp

/**
 * An album's header after Apple Music (v0.0.4): large artwork (full width on phones, 240 dp from
 * 600 dp), what it is ([kind], on a source's album or playlist page), the title, the artist in
 * accent text (it opens the artist when [onArtist] is given), then genre, year and the song count,
 * and a [note] under them (a source's "Content from {Service}").
 */
@Composable
fun AlbumHeader(
    art: ArtKey?,
    title: String,
    artist: String?,
    details: String?,
    onArtist: (() -> Unit)?,
    kind: String? = null,
    note: String? = null,
) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val wide = maxWidth >= WIDE_PAGE
        val px = with(LocalDensity.current) { (if (wide) 240.dp else maxWidth).roundToPx() }
        Column(
            // At the page's start in a wide window, where Play, Shuffle and the songs begin too.
            Modifier.fillMaxWidth().padding(horizontal = if (wide) 16.dp else 24.dp, vertical = 8.dp),
            horizontalAlignment = if (wide) Alignment.Start else Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            val cover = Modifier.padding(bottom = 12.dp).perch(rememberPagePerch(), art, title, gridRadius())
            if (wide) ArtworkImage(art, title, 240.dp, rounded(Tokens.Artwork.radiusGrid.dp), cover) else ArtworkFill(art, title, rounded(Tokens.Artwork.radiusGrid.dp), px, cover)
            val align = if (wide) TextAlign.Start else TextAlign.Center
            // What it is, as the Mac writes it: 11 sp bold capitals, spaced a little.
            if (kind != null) JfText(kind.uppercase(), style = JfType.kind, color = Jf.colors.ink70, textAlign = align, modifier = Modifier.part(0))
            JfText(title, style = JfType.title, textAlign = align, modifier = Modifier.part(0).semantics { heading() })
            if (artist != null) {
                // Pressed or pointed at, the name stands on a soft capsule that reaches a little past it.
                val link = if (onArtist == null) {
                    Modifier
                } else {
                    Modifier
                        .offset(x = if (wide) (-10).dp else 0.dp)
                        .clickable(remember { MutableInteractionSource() }, rememberSoftFill(CircleShape), role = Role.Button, onClick = onArtist)
                        .padding(horizontal = 10.dp, vertical = 2.dp)
                }
                JfText(artist, Modifier.part(1).then(link), JfType.nowPlayingArtist, Jf.colors.accentText, textAlign = align)
            }
            if (details != null) JfText(details, style = JfType.listSecondary, color = Jf.colors.ink70, textAlign = align, modifier = Modifier.part(1))
            if (note != null) JfText(note, style = JfType.listSecondary, color = Jf.colors.ink70, textAlign = align, modifier = Modifier.part(1))
        }
    }
}

/** How round a large cover is, in the look's corners. */
@Composable
private fun gridRadius(): androidx.compose.ui.unit.Dp = Tokens.Artwork.radiusGrid.dp * Jf.look.cornerScale

/** The line under a list of songs: "12 songs, 48 minutes" (an album's, a source's album or playlist). */
@Composable
fun SongsFooter(count: Int, totalMs: Long) {
    val (h, m) = TimeFormat.hoursMinutes(totalMs)
    val minutes = pluralStringResource(R.plurals.count_minutes, m.toInt(), m.toInt())
    val length = if (h > 0) stringResource(R.string.length_hours_minutes, pluralStringResource(R.plurals.count_hours, h.toInt(), h.toInt()), minutes) else minutes
    JfText(
        stringResource(R.string.album_footer, pluralStringResource(R.plurals.count_songs, count, count), length),
        style = JfType.listSecondary,
        color = Jf.colors.ink50,
        modifier = Modifier.padding(horizontal = 20.dp, vertical = 16.dp),
    )
}

/** "1 h 12 min" or "48 min" for a total length. */
@Composable
fun totalLength(ms: Long): String {
    val (h, m) = TimeFormat.hoursMinutes(ms)
    return if (h > 0) stringResource(R.string.duration_hours_minutes, h, m) else stringResource(R.string.duration_minutes, m)
}

/** An album: its songs in disc and track order, as the core lists them. */
@Composable
fun AlbumScreen(id: Long, title: String, state: CoreState) {
    val graph = LocalGraph.current
    val nav = LocalNav.current
    val actions = rememberTrackActions()
    // Pull to refresh, or Refresh in More (ADR-0044): the album's songs read again.
    var reloads by remember(id) { mutableIntStateOf(0) }
    val refresh = rememberPageRefresh({ RefreshPage.Album(id) }, reload = { reloads++ })
    val refreshAction = SheetAction(stringResource(R.string.action_refresh), R.drawable.ic_refresh) { refresh.refresh() }
    val tracks by rememberPageQuery("tracks", id, state.library.songs, reloads) { it.albumTracks(id) }
    val listState = rememberLazyListState()
    val headerGone by remember { derivedStateOf { listState.firstVisibleItemIndex > 1 } }
    val playing = state.nowPlaying?.track
    val origin = rememberOrigin()
    val first = rememberCascade(tracks is QueryResult.Ok)
    Box(Modifier.fillMaxSize()) {
        PullToRefresh(refresh.refreshing, onRefresh = refresh::refresh) {
            LazyColumn(state = listState, modifier = Modifier.fillMaxSize().fadeUnderTop(barFade()), contentPadding = listPadding()) {
                item(key = "bar-space") { Box(Modifier.windowInsetsPadding(WindowInsets.statusBars).padding(top = 56.dp)) }
                when (val t = tracks) {
                    // What its card said is there from the first frame, for the cover to fly to.
                    QueryResult.Loading -> if (origin == null) {
                        item(key = "state") { LoadingRow() }
                    } else {
                        item(key = "header") { AlbumHeader(origin.art, title, origin.artist, " ", onArtist = {}) }
                        item(key = "play") { PlayButtons(onPlay = {}, onShuffle = {}, Modifier.part(2)) { JfIconButton(R.drawable.ic_more, stringResource(R.string.action_more), {}, kind = IconKind.Page) } }
                    }
                    is QueryResult.NotAvailable -> item(key = "state") { Notice(stringResource(R.string.not_available_yet)) }
                    is QueryResult.Failed -> item(key = "state") { Notice(stringResource(R.string.query_failed, t.message), warning = true) }
                    is QueryResult.Ok -> {
                        val list = t.value
                        val song = list.firstOrNull()
                        val artist = song?.albumArtist ?: song?.artist
                        item(key = "header") {
                            val details = listOfNotNull(
                                list.firstNotNullOfOrNull { it.genre?.takeIf(String::isNotBlank) },
                                song?.year?.toString(),
                                pluralStringResource(R.plurals.count_songs, list.size, list.size),
                            ).joinToString(" · ")
                            val scope = rememberCoroutineScope()
                            // The album carries the artist's name only: the core's search finds the artist.
                            val openArtist = artist?.let { name ->
                                {
                                    scope.launch {
                                        val found = (graph.query { it.searchLibrary(name, 20) } as? QueryResult.Ok)?.value?.artists.orEmpty()
                                        ArtistMatch.find(name, found)?.let { nav.openArtist(it.id, it.name) }
                                    }
                                    Unit
                                }
                            }
                            AlbumHeader(ArtKey.ofHash(song?.artworkHash), title, artist, details, openArtist)
                        }
                        item(key = "play") {
                            PlayButtons(
                                onPlay = { graph.send(Command.PlayCollection(CollectionRef.Album(id), 0, false)) },
                                onShuffle = { graph.send(Command.PlayCollection(CollectionRef.Album(id), 0, true)) },
                                Modifier.part(2),
                            ) {
                                JfIconButton(R.drawable.ic_more, stringResource(R.string.action_more), {
                                    actions.showForCollection(
                                        title, artist, CollectionRef.Album(id), withPlay = false,
                                        extra = listOf(actions.getInfoAction(ItemRef.Album(id), KnownInfo(title, artist)), refreshAction),
                                    )
                                }, kind = IconKind.Page)
                            }
                        }
                        if (list.isEmpty()) {
                            item(key = "empty") { EmptyState(R.drawable.ic_album, stringResource(R.string.album_empty), null) }
                        }
                        val discs = list.mapNotNull { it.discNo }.distinct().size > 1
                        list.forEachIndexed { index, track ->
                            val disc = track.discNo
                            if (discs && disc != null && (index == 0 || list[index - 1].discNo != disc)) {
                                item(key = "disc-$disc") { SectionHeader(stringResource(R.string.album_disc, disc)) }
                            }
                            item(key = track.id) {
                                val ref = TrackRef.Library(track.id)
                                val artistLine = track.artist?.takeIf { it != artist }
                                val target = TrackTarget(ref, track.title, Labels.artistAlbum(track.artist, track.album), id, title, artist = track.artist)
                                TrackRow(
                                    modifier = Modifier.cascades(first, index),
                                    title = track.title,
                                    subtitle = artistLine,
                                    showArt = false,
                                    number = track.trackNo ?: (index + 1),
                                    durationMs = track.durationMs,
                                    playing = ref == playing,
                                    onClick = { graph.send(Command.PlayCollection(CollectionRef.Album(id), index, false)) },
                                    onMore = { actions.showFor(target) },
                                    // The album's own page leaves the album out, and the artist where it is the album's.
                                    heart = rememberHeart(ref),
                                    returnKey = ReturnFocus.song(ref),
                                    names = rememberNames(actions, target.copy(artist = artistLine), showAlbum = false),
                                )
                            }
                        }
                        if (list.isNotEmpty()) {
                            // "12 songs, 48 minutes".
                            item(key = "footer") { SongsFooter(list.size, list.sumOf { it.durationMs ?: 0L }) }
                        }
                    }
                }
            }
        }
        BackBar(onBack = nav::back, title = title.takeIf { headerGone }, modifier = Modifier.windowInsetsPadding(WindowInsets.statusBars))
    }
}

/** An artist: their albums, and their songs to play or shuffle. */
@Composable
fun ArtistScreen(id: Long, name: String, state: CoreState) {
    val graph = LocalGraph.current
    val nav = LocalNav.current
    val actions = rememberTrackActions()
    // Pull to refresh, or Refresh in More (ADR-0044): the artist's albums read again.
    var reloads by remember(id) { mutableIntStateOf(0) }
    val refresh = rememberPageRefresh({ RefreshPage.Artist(id) }, reload = { reloads++ })
    val refreshAction = SheetAction(stringResource(R.string.action_refresh), R.drawable.ic_refresh) { refresh.refresh() }
    val albums by rememberPageQuery("albums", id, state.library.songs, reloads) { it.artistAlbums(id) }
    val cellPx = with(LocalDensity.current) { 180.dp.roundToPx() }
    val first = rememberCascade(albums is QueryResult.Ok)
    Box(Modifier.fillMaxSize()) {
        PullToRefresh(refresh.refreshing, onRefresh = refresh::refresh) {
            LazyVerticalGrid(
                columns = GridCells.Adaptive(150.dp),
                modifier = Modifier.fillMaxSize().fadeUnderTop(barFade()),
                contentPadding = PaddingValues(start = 12.dp, end = 12.dp, bottom = listPadding().calculateBottomPadding()),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                item(key = "bar-space", span = { GridItemSpan(maxLineSpan) }) { Box(Modifier.windowInsetsPadding(WindowInsets.statusBars).padding(top = 56.dp)) }
                item(key = "header", span = { GridItemSpan(maxLineSpan) }) {
                    Column(Modifier.bleed(12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        JfText(name, style = JfType.title, textAlign = TextAlign.Center, modifier = Modifier.padding(horizontal = 16.dp).semantics { heading() })
                        PlayButtons(
                            onPlay = { graph.send(Command.PlayCollection(CollectionRef.Artist(id), 0, false)) },
                            onShuffle = { graph.send(Command.PlayCollection(CollectionRef.Artist(id), 0, true)) },
                            centred = true,
                        ) {
                            JfIconButton(R.drawable.ic_more, stringResource(R.string.action_more), {
                                actions.showForCollection(
                                    name, null, CollectionRef.Artist(id), withPlay = false,
                                    extra = listOf(actions.getInfoAction(ItemRef.Artist(id), KnownInfo(name)), refreshAction),
                                )
                            }, kind = IconKind.Page)
                        }
                        SectionHeader(stringResource(R.string.section_albums))
                    }
                }
                when (val a = albums) {
                    QueryResult.Loading -> item(key = "state", span = { GridItemSpan(maxLineSpan) }) { LoadingRow() }
                    is QueryResult.NotAvailable -> item(key = "state", span = { GridItemSpan(maxLineSpan) }) { Notice(stringResource(R.string.not_available_yet)) }
                    is QueryResult.Failed -> item(key = "state", span = { GridItemSpan(maxLineSpan) }) { Notice(stringResource(R.string.query_failed, a.message), warning = true) }
                    is QueryResult.Ok -> items(a.value.size, key = { a.value[it].id }) { i ->
                        val album = a.value[i]
                        AlbumCard(
                            modifier = Modifier.cascades(first, i, cover = true),
                            title = album.title,
                            subtitle = album.year?.toString(),
                            artist = album.albumArtist,
                            art = ArtKey.ofHash(album.artworkHash),
                            sizePx = ArtworkSizes.bucket(cellPx),
                            onClick = { nav.openAlbum(album.id, album.title) },
                            returnKey = ReturnFocus.album(album.id),
                            onMenu = { actions.showForAlbum(album.id, album.title, album.albumArtist) },
                            onPlay = { graph.send(Command.PlayCollection(CollectionRef.Album(album.id), 0, false)) },
                        )
                    }
                }
            }
        }
        BackBar(onBack = nav::back, modifier = Modifier.windowInsetsPadding(WindowInsets.statusBars))
    }
}

/**
 * A playlist: its entries in order, with the playlist's own actions. Rows reorder by dragging
 * their handle (docs/ui.md); the drop shows at once and becomes `MovePlaylistEntry`, and the list
 * read after the core's change confirms it ([PlaylistReorder]). TalkBack gets Move up and Move
 * down on each row instead.
 */
@Composable
fun PlaylistScreen(id: Long, name: String, state: CoreState) {
    val graph = LocalGraph.current
    val nav = LocalNav.current
    val actions = rememberTrackActions()
    val playlistActions = rememberPlaylistActions()
    // Pull to refresh, or Refresh in More (ADR-0044): the playlist read again (its rows follow
    // the library's revision).
    var reloads by remember(id) { mutableIntStateOf(0) }
    val refresh = rememberPageRefresh({ RefreshPage.Playlist(id) }, reload = { reloads++ })
    val refreshAction = SheetAction(stringResource(R.string.action_refresh), R.drawable.ic_refresh) { refresh.refresh() }
    val summary by rememberPageQuery("playlist", id, state.library.entries, reloads) { it.playlist(id) }
    val listState = rememberLazyListState()
    val entries = rememberPagedSource(listState, state.library.entries, id, rowOffset = 3, total = { it.playlist(id)?.entryCount ?: 0 }) { core, offset, limit ->
        core.playlistEntries(id, offset, limit).map { PlaylistSong(it.entryId, SongItem.of(it.row)) }
    }
    val headerGone by remember { derivedStateOf { listState.firstVisibleItemIndex > 1 } }
    val playing = state.nowPlaying?.track
    val current = (summary as? QueryResult.Ok)?.value
    val title = current?.name ?: name
    val removeLabel = stringResource(R.string.action_remove_from_playlist)
    val moreLabel = stringResource(R.string.action_more)
    val moveUp = stringResource(R.string.a11y_move_up)
    val moveDown = stringResource(R.string.a11y_move_down)
    val rowPx = with(LocalDensity.current) { PLAYLIST_ROW.toPx() }
    var drag by remember(id) { mutableStateOf<PlaylistDrag?>(null) }
    var pending by remember(id) { mutableStateOf<PendingMove?>(null) }
    // The local order holds until rows read after the core's change arrive.
    val shownPending = PlaylistReorder.stillPending(pending, entries.rowsRevision)
    // Read page by page: what is new as it scrolls is simply there.
    val rows = rememberRowMoves(comes = false)
    val still = underFinger(drag?.entryId)
    val lifted = rounded(Tokens.Radius.rMd.dp)
    val origin = rememberOrigin()
    val first = rememberCascade(entries.count > 0)
    Box(Modifier.fillMaxSize()) {
        PullToRefresh(refresh.refreshing, onRefresh = refresh::refresh) {
            LazyColumn(state = listState, modifier = Modifier.fillMaxSize().fadeUnderTop(barFade()), contentPadding = listPadding()) {
                item(key = "bar-space") { Box(Modifier.windowInsetsPadding(WindowInsets.statusBars).padding(top = 56.dp)) }
                item(key = "header") {
                    val facts = current?.let {
                        listOfNotNull(
                            pluralStringResource(R.plurals.count_songs, it.entryCount, it.entryCount),
                            totalLength(it.durationMs).takeIf { _ -> it.durationMs > 0 },
                        ).joinToString(" · ")
                    }
                    DetailHeader(ArtKey.ofHash(current?.artworkHash) ?: origin?.art.takeIf { current == null }, title, null, facts)
                }
                item(key = "play") {
                    PlayButtons(
                        onPlay = { graph.send(Command.PlayCollection(CollectionRef.Playlist(id), 0, false)) },
                        onShuffle = { graph.send(Command.PlayCollection(CollectionRef.Playlist(id), 0, true)) },
                        Modifier.part(2),
                        centred = true,
                    ) {
                        JfIconButton(R.drawable.ic_more, stringResource(R.string.action_more), {
                            actions.showForCollection(
                                title,
                                null,
                                CollectionRef.Playlist(id),
                                withPlay = false,
                                extra = playlistActions.items(id, title) { nav.back() } + refreshAction,
                            )
                        }, kind = IconKind.Page)
                    }
                }
                pagedStates(entries, R.drawable.ic_playlist, R.string.playlist_empty, R.string.playlist_empty_body)
                val count = entries.count
                items(
                    count,
                    key = { i -> entries.key(PlaylistReorder.rowAt(i, shownPending)) { it.entryId } },
                    contentType = { i -> if (entries[PlaylistReorder.rowAt(i, shownPending)] == null) null else "song" },
                ) { i ->
                    val entry = entries[PlaylistReorder.rowAt(i, shownPending)]
                    if (entry == null) {
                        TrackRowWaiting()
                    } else {
                        val song = entry.song
                        val target = song.target
                        val dragging = drag?.entryId == entry.entryId
                        // The song menu with Remove from Playlist: More, a long press or a right-click.
                        val menu = {
                            actions.showFor(
                                target,
                                extra = listOf(
                                    SheetAction(removeLabel, R.drawable.ic_close, destructive = true) {
                                        graph.send(Command.RemoveFromPlaylist(id, listOf(entry.entryId)))
                                    },
                                ),
                            )
                        }
                        TrackRow(
                            title = target.title,
                            subtitle = target.subtitle,
                            art = song.art,
                            durationMs = song.durationMs,
                            playing = song.track == playing,
                            missing = song.missing,
                            downloaded = target.downloaded,
                            heart = rememberHeart(song.track, known = song.favorite),
                            returnKey = song.returnKey,
                            names = rememberNames(actions, target),
                            modifier = Modifier.cascades(first, i).then(glides(rows, still))
                                .zIndex(if (dragging) 1f else 0f)
                                .makesRoom(i, PlaylistReorder.shift(i, drag, rowPx, count), dragging, rowPx)
                                .then(if (dragging) Modifier.jfShadow(2, lifted).background(Jf.colors.cloud, lifted) else Modifier)
                                .semantics {
                                    customActions = listOfNotNull(
                                        PlaylistReorder.step(id, entry.entryId, i, -1, count)?.let { command ->
                                            CustomAccessibilityAction(moveUp) { graph.send(command) != 0L }
                                        },
                                        PlaylistReorder.step(id, entry.entryId, i, 1, count)?.let { command ->
                                            CustomAccessibilityAction(moveDown) { graph.send(command) != 0L }
                                        },
                                    )
                                },
                            onClick = { graph.send(Command.PlayCollection(CollectionRef.Playlist(id), i, false)) },
                            onMenu = menu,
                            // More, then the handle at the row's end, as in the queue.
                            trailing = {
                                JfIconButton(R.drawable.ic_more, moreLabel, menu)
                                DragHandle(
                                    key = entry.entryId,
                                    onStart = { drag = PlaylistDrag(entry.entryId, i, 0f) },
                                    onDrag = { dy -> drag = drag?.let { it.copy(offsetPx = it.offsetPx + dy) } },
                                    onEnd = {
                                        val held = drag
                                        drag = null
                                        if (held != null) {
                                            PlaylistReorder.drop(id, held, rowPx, count, state.library.entries)?.let { (move, command) ->
                                                pending = move
                                                graph.send(command)
                                            }
                                        }
                                    },
                                )
                            },
                        )
                    }
                }
            }
        }
        BackBar(onBack = nav::back, title = title.takeIf { headerGone }, modifier = Modifier.windowInsetsPadding(WindowInsets.statusBars))
    }
}

/** A song of a playlist: an entry, for the same song can be in it twice. */
@Immutable
private class PlaylistSong(val entryId: Long, val song: SongItem)

/** A playlist row's height (a [TrackRow]: the 52 dp row with its 8 dp of padding). */
private val PLAYLIST_ROW = (Tokens.Player.rowHeight + 8).dp

/**
 * The handle a row is dragged by: 48 dp, labelled for TalkBack (which uses Move up and Move down).
 * The gesture outlives recompositions, so it calls the latest callbacks (a row's index changes
 * after a move while its key stays). A press on it is the handle's own ([keepPresses]).
 */
@Composable
internal fun DragHandle(key: Long, onStart: () -> Unit, onDrag: (Float) -> Unit, onEnd: () -> Unit) {
    val label = stringResource(R.string.a11y_drag)
    val start by rememberUpdatedState(onStart)
    val move by rememberUpdatedState(onDrag)
    val end by rememberUpdatedState(onEnd)
    Box(
        Modifier
            .size(48.dp)
            .semantics { contentDescription = label }
            .pointerInput(key) {
                detectVerticalDragGestures(
                    onDragStart = { start() },
                    onDragEnd = { end() },
                    onDragCancel = { end() },
                    onVerticalDrag = { change, dy ->
                        change.consume()
                        move(dy)
                    },
                )
            }
            .keepPresses(),
        contentAlignment = Alignment.Center,
    ) {
        JfIcon(R.drawable.ic_drag, Jf.colors.ink50, size = 20.dp)
    }
}

/**
 * A drag handle keeps its presses from the row around it: a tap on it does not play the row, and
 * holding it still before dragging does not open the row's menu (a long press elsewhere does). The
 * drag itself still starts, as drag gestures take presses whoever saw them first.
 */
internal fun Modifier.keepPresses(): Modifier = pointerInput(Unit) {
    awaitEachGesture { awaitFirstDown(requireUnconsumed = false).consume() }
}
