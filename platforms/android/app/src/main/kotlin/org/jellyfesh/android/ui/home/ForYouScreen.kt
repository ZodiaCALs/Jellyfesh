package org.jellyfesh.android.ui.home

import android.text.format.DateUtils
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import org.jellyfesh.android.ui.components.PullToRefresh
import org.jellyfesh.android.ui.components.rememberPageRefresh
import org.jellyfesh.logic.core.RefreshPage
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.LocalChromePadding
import org.jellyfesh.android.ui.components.EmptyState
import org.jellyfesh.android.ui.components.JfIcon
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.Notice
import org.jellyfesh.android.ui.components.ScreenTitle
import org.jellyfesh.android.ui.components.SectionHeader
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.sources.PluginIcon
import org.jellyfesh.android.ui.sources.ShelfContent
import org.jellyfesh.android.ui.sources.ShelfPlaceholders
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.statusBarFade
import org.jellyfesh.logic.core.RadioSnapshot
import org.jellyfesh.logic.core.Shelf
import org.jellyfesh.logic.core.ShelfStyle
import org.jellyfesh.logic.player.RadioModel
import org.jellyfesh.logic.sources.ForYouModel
import org.jellyfesh.logic.sources.ForYouShelf
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.android.ui.motion.Loads
import org.jellyfesh.android.ui.motion.MoveClock
import org.jellyfesh.android.ui.motion.cascades
import org.jellyfesh.android.ui.motion.rememberCascade
import org.jellyfesh.android.ui.sources.SHELF_STEP

/**
 * For You (docs/ui.md, "For You", v0.0.10): the sidebar's place after Home on wide windows. The
 * same shelves are a section of Home on phones ([forYouShelves]).
 */
@Composable
fun ForYouScreen(state: CoreState) {
    RefreshForYouOnShow()
    val chrome = LocalChromePadding.current
    // Pull to refresh (ADR-0044): every shelf and Because You Played, however new.
    val refresh = rememberPageRefresh({ RefreshPage.ForYou })
    val first = rememberCascade(ForYouModel.shelves(state.forYou).isNotEmpty())
    PullToRefresh(refresh.refreshing, onRefresh = refresh::refresh) {
        LazyColumn(
            modifier = Modifier.fillMaxSize().statusBarFade(),
            contentPadding = PaddingValues(bottom = chrome.calculateBottomPadding() + 16.dp),
        ) {
            item(key = "title") {
                ScreenTitle(stringResource(R.string.discover_for_you), modifier = Modifier.windowInsetsPadding(WindowInsets.statusBars))
            }
            forYouShelves(state, first)
        }
    }
}

/**
 * Asks the core for For You's shelves as the page or Home's section shows, and when the app comes
 * back to it: the core answers with what it kept at once, then refreshes what is stale.
 */
@Composable
fun RefreshForYouOnShow() {
    val graph = LocalGraph.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle, graph) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) { graph.send(ForYouModel.refresh()) }
    }
}

/**
 * For You's shelves ([ForYouModel]): each recommending source under its name and icon with
 * "Updated {time} ago" (and "Content from {Service}" where its terms ask), its placeholder while
 * it loads, or its reason with Try Again; then Because You Played; or "Nothing for You Yet". Items
 * play and open as on Discover. [nested] on Home, under its For You heading: the shelves' titles
 * are a step below it, 16/600 (type-roles.now-playing-artist) instead of the section's 20/700. The page's
 * [first] shelves come in one after another.
 */
internal fun LazyListScope.forYouShelves(state: CoreState, first: MoveClock, nested: Boolean = false) {
    val titleStyle = if (nested) JfType.nowPlayingArtist else JfType.section
    // Radio's card comes first (v0.1.0, ADR-0035).
    item(key = "fy-radio") { RadioCard(state.radio, titleStyle) }
    val shelves = ForYouModel.shelves(state.forYou)
    if (shelves.isEmpty()) {
        item(key = "fy-empty") {
            EmptyState(R.drawable.ic_sparkle, stringResource(R.string.for_you_empty_title), stringResource(R.string.for_you_empty_body))
        }
        return
    }
    shelves.forEachIndexed { at, shelf ->
        val from = at * SHELF_STEP
        when (shelf) {
            is ForYouShelf.Source -> {
                item(key = "${shelf.key}-h") { Box(Modifier.cascades(first, from)) { SourceShelfHeader(shelf, state, titleStyle) } }
                item(key = shelf.key) {
                    val failed = shelf.failed
                    Loads(shelf.placeholder, { ShelfPlaceholders(shelves = 1) }) {
                        if (failed != null) {
                            val graph = LocalGraph.current
                            Notice(failed, warning = true, action = stringResource(R.string.action_retry) to { graph.send(ForYouModel.retry(shelf.source)) })
                        } else {
                            ShelfContent(Shelf(shelf.key, shelf.source.name, ShelfStyle.Row, shelf.source.items, null), state, first, from + 1)
                        }
                    }
                }
            }
            is ForYouShelf.Because -> {
                item(key = "${shelf.key}-h") { SectionHeader(stringResource(R.string.for_you_because, shelf.because.artist), Modifier.cascades(first, from), style = titleStyle) }
                item(key = shelf.key) { ShelfContent(Shelf(shelf.key, shelf.because.artist, ShelfStyle.Row, shelf.because.items, null), state, first, from + 1) }
            }
            is ForYouShelf.BecausePlaceholder -> item(key = shelf.key) { ShelfPlaceholders(shelves = 1) }
        }
    }
}

/**
 * Radio's card (docs/ui.md, "Radio"; [RadioModel]): its glyph, "Radio" in [titleStyle], a line,
 * and Start Radio, or Stop Radio while it plays; with nothing to start from, "Like a few songs,
 * then start Radio." and no button.
 */
@Composable
private fun RadioCard(radio: RadioSnapshot, titleStyle: TextStyle) {
    val graph = LocalGraph.current
    val colors = Jf.colors
    val card = RadioModel.card(radio)
    Row(
        Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        JfIcon(R.drawable.ic_radio, colors.accent)
        Column(Modifier.weight(1f)) {
            JfText(stringResource(R.string.radio), style = titleStyle, maxLines = 1, modifier = Modifier.semantics { heading() })
            val line = when (card.text) {
                RadioModel.CardText.Playing -> R.string.radio_playing
                RadioModel.CardText.About -> R.string.radio_about
                RadioModel.CardText.LikeFirst -> R.string.radio_like_first
            }
            JfText(stringResource(line), style = JfType.small, color = colors.ink70)
        }
        val command = RadioModel.command(card.action)
        if (command != null) {
            val label = if (card.action == RadioModel.CardAction.Stop) R.string.radio_stop else R.string.radio_start
            val style = if (card.action == RadioModel.CardAction.Stop) ButtonStyle.Plain else ButtonStyle.Accent
            JfButton(stringResource(label), { graph.send(command) }, style = style)
        }
    }
}

/** A source's shelf heading: its icon and name (in [titleStyle]), then when it was updated and its credit. */
@Composable
private fun SourceShelfHeader(shelf: ForYouShelf.Source, state: CoreState, titleStyle: TextStyle) {
    val source = shelf.source
    val colors = Jf.colors
    val icon = state.sources.plugins.firstOrNull { it.id == source.plugin }?.icon
    Row(
        Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 20.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        PluginIcon(source.name, icon)
        Column(Modifier.weight(1f)) {
            JfText(source.name, style = titleStyle, maxLines = 1, modifier = Modifier.semantics { heading() })
            val updated = source.refreshedAtMs?.let {
                stringResource(R.string.source_library_updated, DateUtils.getRelativeTimeSpanString(it, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString())
            }
            val credit = source.attribution?.takeIf { it.isNotBlank() }?.let { stringResource(R.string.source_attribution, it) }
            listOfNotNull(updated, credit).forEach { JfText(it, style = JfType.caption, color = colors.ink50, maxLines = 1) }
        }
    }
}

/** Home's For You section on phones (v0.0.10): its heading, then the shelves, titled a step below it. */
internal fun LazyListScope.forYouSection(state: CoreState, first: MoveClock) {
    item(key = "fy-section") { Box { SectionHeader(stringResource(R.string.discover_for_you)) } }
    forYouShelves(state, first, nested = true)
}
