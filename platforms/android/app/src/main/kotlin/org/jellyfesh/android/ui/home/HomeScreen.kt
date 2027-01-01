package org.jellyfesh.android.ui.home

import androidx.compose.foundation.layout.padding
import org.jellyfesh.android.ui.components.PullToRefresh
import org.jellyfesh.android.ui.components.rememberPageRefresh
import org.jellyfesh.logic.core.RefreshPage
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.logic.nav.ReturnFocus
import org.jellyfesh.logic.theme.LookPlaces
import org.jellyfesh.logic.core.HomeSection
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.QueryResult
import org.jellyfesh.android.R
import org.jellyfesh.android.images.ArtKey
import org.jellyfesh.android.ui.LocalChromePadding
import org.jellyfesh.android.ui.actions.TrackActions
import org.jellyfesh.android.ui.actions.TrackTarget
import org.jellyfesh.android.ui.actions.rememberHeart
import org.jellyfesh.android.ui.actions.rememberNames
import org.jellyfesh.android.ui.actions.rememberTrackActions
import org.jellyfesh.android.ui.components.AlbumCard
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.EmptyState
import org.jellyfesh.android.ui.components.Notice
import org.jellyfesh.android.ui.components.Panel
import org.jellyfesh.android.ui.components.ScreenTitle
import org.jellyfesh.android.ui.components.SectionHeader
import org.jellyfesh.android.ui.components.TrackRow
import org.jellyfesh.android.ui.data.rememberPageQuery
import org.jellyfesh.android.ui.library.LibraryAccessButtons
import org.jellyfesh.android.ui.nav.LocalNav
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.statusBarFade
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.logic.core.Album
import org.jellyfesh.logic.core.AlbumSort
import org.jellyfesh.logic.core.CollectionRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.HomeLayout
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.core.TrackRow as CoreTrackRow
import org.jellyfesh.logic.format.Labels
import org.jellyfesh.logic.images.ArtworkSizes
import org.jellyfesh.logic.library.CompactGrid
import org.jellyfesh.logic.library.HomeModel
import org.jellyfesh.logic.nav.Tab
import org.jellyfesh.logic.state.CoreState
import androidx.compose.foundation.lazy.itemsIndexed
import org.jellyfesh.android.ui.motion.MoveClock
import org.jellyfesh.android.ui.motion.cascades
import org.jellyfesh.android.ui.motion.rememberCascade

private const val SHELF_ALBUMS = 12
private const val RECENT_ROWS = 10

/**
 * Home (docs/ui.md): the library's size ("1,204 songs · 96 albums · 41 artists"), then Recently
 * Added (albums), Recently Played and Most Played; with nothing in the library and no source
 * signed in, a welcome with Add Music Folder… and Add a Source instead (and Allow Access to Music
 * while Jellyfesh may not read the music on this phone). In the Compact layout every section is
 * columns of small rows ([CompactSection]).
 */
@Composable
fun HomeScreen(state: CoreState) {
    val graph = LocalGraph.current
    val nav = LocalNav.current
    val actions = rememberTrackActions()
    // A song played reads its own two lists again, and nothing else here.
    val library = state.library
    // Home's layout (ADR-0050): shelves and lists, or columns of small rows, which a wide window has room
    // for more of.
    val compact = state.settings.homeLayout == HomeLayout.Compact
    val shelf = if (compact) CompactGrid.ENTRIES_MAX else SHELF_ALBUMS
    val list = if (compact) CompactGrid.ENTRIES_MAX else RECENT_ROWS
    val stats by rememberPageQuery("stats", library.songs) { it.stats() }
    val added by rememberPageQuery("added", library.songs, shelf) { it.albumsSorted(AlbumSort.Added, true, 0, shelf) }
    val played by rememberPageQuery("played", library.played, list) { it.recentlyPlayed(list) }
    val most by rememberPageQuery("most", library.played, list) { it.mostPlayed(list) }
    // Home's sections in the look's order (ADR-0020); Luminous's while not customized.
    val look = Jf.look
    val sections = look.home
    val summaryUnderTitle = LookPlaces.summaryUnderTitle(look)
    val favourites by rememberPageQuery("favourites", library.rows, HomeSection.Favourites in sections, list) {
        if (HomeSection.Favourites in sections) it.favorites(0, list) else emptyList()
    }
    val listState = rememberLazyListState()
    // The first time Home shows, its shelves come in one after another.
    val first = rememberCascade(listOf(added, played, most).none { it is QueryResult.Loading })
    val cardPx = with(LocalDensity.current) { 148.dp.roundToPx() }
    // Phones: For You is a section of Home, after the library's size (v0.0.10); wider windows have its place.
    val forYouHere = !org.jellyfesh.logic.nav.Layout.isWide(org.jellyfesh.android.ui.LocalWindowWidthDp.current)
    if (forYouHere) RefreshForYouOnShow()
    val playingUid = state.nowPlaying?.track
    val chrome = LocalChromePadding.current
    val statusInset = WindowInsets.statusBars

    // Pull to refresh (ADR-0044): the library's rows follow it; on a phone, For You's shelves reload.
    val refresh = rememberPageRefresh({ RefreshPage.Home(forYou = forYouHere) })
    PullToRefresh(refresh.refreshing, onRefresh = refresh::refresh) {
        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize().statusBarFade(),
            contentPadding = PaddingValues(bottom = chrome.calculateBottomPadding() + 16.dp),
        ) {
            item(key = "title") {
                ScreenTitle(
                    stringResource(R.string.tab_home),
                    modifier = Modifier.windowInsetsPadding(statusInset),
                    subtitle = if (summaryUnderTitle) librarySummary((stats as? QueryResult.Ok)?.value) else null,
                )
            }
            // Android 17: sources on the home network need Local Network access.
            item(key = "local-network") { org.jellyfesh.android.ui.sources.LocalNetworkNotice(state.sources.plugins) }
            if (HomeModel.showsWelcome((stats as? QueryResult.Ok)?.value, state.scanning, state.sources)) {
                item(key = "welcome") {
                    EmptyState(
                        icon = R.drawable.ic_library,
                        title = stringResource(R.string.home_welcome_title),
                        body = stringResource(R.string.home_welcome_body),
                    ) { LibraryAccessButtons(onAddSource = { nav.select(Tab.Sources) }) }
                }
            }
            if (stats is QueryResult.Failed) {
                item(key = "failed") { Notice(stringResource(R.string.query_failed, (stats as QueryResult.Failed).message), warning = true) }
            }
            // The library's size is under the title, or a section of its own (For You follows it there).
            if (forYouHere && (summaryUnderTitle || HomeSection.Summary !in sections)) forYouSection(state, first)
            sections.forEachIndexed { at, section ->
                when (section) {
                    // The library's size, here when the look moves it from under the title.
                    HomeSection.Summary -> if (!summaryUnderTitle) {
                        item(key = "summary") {
                            librarySummary((stats as? QueryResult.Ok)?.value)?.let {
                                JfText(it, style = JfType.small, color = Jf.colors.ink70, modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp))
                            }
                        }
                        if (forYouHere) forYouSection(state, first)
                    }
                    HomeSection.RecentlyAdded -> {
                        val albums = (added as? QueryResult.Ok)?.value.orEmpty()
                        if (albums.isNotEmpty()) {
                            item(key = "added-h") { SectionHeader(stringResource(R.string.home_recently_added), Modifier.cascades(first, at * SECTION_STEP)) }
                            item(key = if (compact) "added-compact" else "added") {
                                val open = { album: Album -> nav.openAlbum(album.id, album.title) }
                                val menu = { album: Album -> actions.showForAlbum(album.id, album.title, album.albumArtist) }
                                val play = { album: Album ->
                                    graph.send(Command.PlayCollection(CollectionRef.Album(album.id), 0, false))
                                    Unit
                                }
                                if (compact) {
                                    CompactSection(albums.size, Modifier.cascades(first, at * SECTION_STEP + 1)) { i ->
                                        val album = albums[i]
                                        CompactRow(
                                            title = album.title,
                                            subtitle = album.albumArtist,
                                            art = ArtKey.ofHash(album.artworkHash),
                                            onClick = { open(album) },
                                            onMenu = { menu(album) },
                                            onPlay = { play(album) },
                                            returnKey = ReturnFocus.album(album.id),
                                        )
                                    }
                                } else {
                                    LazyRow(contentPadding = PaddingValues(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                        itemsIndexed(albums, key = { _, it -> it.id }) { i, album ->
                                            AlbumCard(
                                                title = album.title,
                                                subtitle = album.albumArtist,
                                                art = ArtKey.ofHash(album.artworkHash),
                                                sizePx = ArtworkSizes.bucket(cardPx),
                                                onClick = { open(album) },
                                                returnKey = ReturnFocus.album(album.id),
                                                modifier = Modifier.width(148.dp).cascades(first, at * SECTION_STEP + 1 + i, cover = true),
                                                artist = album.albumArtist,
                                                onMenu = { menu(album) },
                                                onPlay = { play(album) },
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                    HomeSection.RecentlyPlayed -> trackSection("played", played, R.string.home_recently_played, compact, playingUid, graph::send, actions, first, at)
                    HomeSection.MostPlayed -> trackSection("most", most, R.string.home_most_played, compact, playingUid, graph::send, actions, first, at)
                    HomeSection.Favourites -> trackSection("favourites", favourites, R.string.section_favourites, compact, playingUid, graph::send, actions, first, at)
                }
            }
        }
    }
}

/** How much later a section of Home comes in than the one above it, in rows of the cascade: its heading, and what is under it. */
private const val SECTION_STEP = 3

/** "1,204 songs · 96 albums · 41 artists", or null for an empty library. */
@Composable
private fun librarySummary(stats: org.jellyfesh.logic.core.LibraryStats?): String? = stats?.takeIf { it.tracks > 0 }?.let {
    listOf(
        pluralStringResource(R.plurals.count_songs, it.tracks.toInt(), it.tracks.toInt()),
        pluralStringResource(R.plurals.count_albums, it.albums.toInt(), it.albums.toInt()),
        pluralStringResource(R.plurals.count_artists, it.artists.toInt(), it.artists.toInt()),
    ).joinToString(" · ")
}

/**
 * A titled list of rows on one grouped surface (Luminous: the Mist tint, edge and shadow-1; at
 * most [RECENT_ROWS] rows, so they are laid out at once), or [compact] rows in columns; tapping one
 * plays the list from there.
 */
private fun androidx.compose.foundation.lazy.LazyListScope.trackSection(
    key: String,
    result: QueryResult<List<CoreTrackRow>>,
    title: Int,
    compact: Boolean,
    playing: TrackRef?,
    send: (Command) -> Long,
    actions: TrackActions,
    first: MoveClock,
    at: Int,
) {
    val rows = (result as? QueryResult.Ok)?.value.orEmpty()
    if (rows.isEmpty()) return
    item(key = "$key-h") { SectionHeader(stringResource(title), Modifier.cascades(first, at * SECTION_STEP)) }
    val refs = rows.map { it.track }
    if (compact) {
        item(key = "$key-compact") {
            CompactSection(rows.size, Modifier.cascades(first, at * SECTION_STEP + 1)) { i ->
                val row = rows[i]
                CompactRow(
                    title = row.title,
                    subtitle = row.artist,
                    art = ArtKey.ofHash(row.artworkHash) ?: ArtKey.of(row.artwork),
                    onClick = { send(Command.PlayCollection(CollectionRef.Tracks(refs), i, false)) },
                    onMenu = { actions.showFor(TrackTarget.ofRow(row, Labels.artistAlbum(row.artist, row.album))) },
                    durationMs = row.durationMs,
                    playing = row.track == playing,
                    missing = row.missing,
                    returnKey = ReturnFocus.song(row.track),
                )
            }
        }
        return
    }
    item(key = key) {
        Panel(Modifier.cascades(first, at * SECTION_STEP + 1)) {
            rows.forEachIndexed { index, row ->
                if (index > 0) Divider()
                val target = TrackTarget.ofRow(row, Labels.artistAlbum(row.artist, row.album))
                TrackRow(
                    title = row.title,
                    subtitle = target.subtitle,
                    art = ArtKey.ofHash(row.artworkHash) ?: ArtKey.of(row.artwork),
                    durationMs = row.durationMs,
                    playing = row.track == playing,
                    missing = row.missing,
                    downloaded = row.downloaded,
                    onClick = { send(Command.PlayCollection(CollectionRef.Tracks(refs), index, false)) },
                    onMore = { actions.showFor(target) },
                    heart = rememberHeart(row.track, known = row.favorite),
                    returnKey = ReturnFocus.song(row.track),
                    names = rememberNames(actions, target),
                )
            }
        }
    }
}
