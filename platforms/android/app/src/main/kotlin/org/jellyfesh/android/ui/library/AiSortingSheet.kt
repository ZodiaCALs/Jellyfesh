package org.jellyfesh.android.ui.library

import android.content.Context
import android.text.format.Formatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.background
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.util.Locale
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.Overlays
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.settings.ProSheets
import org.jellyfesh.android.ui.settings.rememberProSheets
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.SegmentedControl
import org.jellyfesh.logic.core.CollectionRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.GroupBy
import org.jellyfesh.logic.core.Grouping
import org.jellyfesh.logic.core.GroupingState
import org.jellyfesh.logic.core.SongGroup
import org.jellyfesh.logic.library.AiSorting
import org.jellyfesh.logic.library.GroupWord
import org.jellyfesh.logic.library.KnownGroup
import org.jellyfesh.logic.library.SortStep

/**
 * AI Sorting's sheet (docs/ui.md, "AI Sorting"; ADR-0030), "Sort “{name}”", from Sort… in the More
 * menu of a Jellyfesh playlist or a source playlist: Group By (Language, Singer, Style, Mood; a
 * grouping that needs Pro opens the Pro sheet), the text model's download the first time a
 * grouping needs it, "Sorting… 42%" with Cancel, then the groups with Sort Playlist and Make a
 * Playlist for Each Group. Closing the sheet while it groups cancels the grouping. The core
 * groups; the sheet words the groups.
 */
@Stable
class SortSheets internal constructor(private val overlays: Overlays, private val context: Context, private val pro: ProSheets) {
    fun open(collection: CollectionRef, name: String) {
        overlays.showSheet(context.getString(R.string.ai_sort_title, name)) { _ -> SortContent(collection, name, pro) }
    }
}

@Composable
fun rememberSortSheets(): SortSheets {
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val pro = rememberProSheets()
    return remember(overlays, context, pro) { SortSheets(overlays, context, pro) }
}

@Composable
private fun SortContent(collection: CollectionRef, playlist: String, pro: ProSheets) {
    val graph = LocalGraph.current
    val context = LocalContext.current
    val colors = Jf.colors
    val state by graph.store.state.collectAsState()
    val snapshot = state.aiSorting
    // The grouping kept for this playlist shows again; else Group By waits for a choice.
    var by by remember(collection) { mutableStateOf(AiSorting.grouping(snapshot, collection)?.by) }
    val step = AiSorting.step(snapshot, collection, by)
    // Nothing needed first (or the text model just arrived): ask the core to group.
    LaunchedEffect(step, by) {
        val chosen = by
        if (step == SortStep.Ready && chosen != null) graph.send(Command.GroupSongs(collection, chosen))
    }
    // Closing the sheet while it groups cancels the grouping (docs/ui.md, "AI Sorting").
    DisposableEffect(collection) {
        onDispose {
            val running = AiSorting.grouping(graph.store.state.value.aiSorting, collection)?.state is GroupingState.Running
            if (running) graph.send(Command.CancelGrouping)
        }
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        val groupBy = stringResource(R.string.sort_group_by)
        JfText(groupBy, style = JfType.label, color = colors.ink70)
        SegmentedControl(
            options = GroupBy.entries,
            selected = by,
            label = { stringResource(groupByLabel(it)) },
            onSelect = { choice -> if (AiSorting.needsPro(snapshot, choice)) pro.open() else by = choice },
            description = groupBy,
        )
        when (step) {
            SortStep.Choose -> Unit
            SortStep.Ready -> Progress(stringResource(R.string.sort_running, 0), 0f) { graph.send(Command.CancelGrouping) }
            is SortStep.Model -> {
                val size = Formatter.formatShortFileSize(context, step.bytes)
                when (val fraction = step.downloading) {
                    null -> {
                        JfText(stringResource(R.string.sort_model_download, step.name, size), style = JfType.body)
                        step.failed?.let { JfText(stringResource(R.string.ai_model_failed, it), style = JfType.small, color = colors.ink70) }
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                            JfButton(stringResource(R.string.ai_model_download), { graph.send(Command.DownloadTextModel(step.id)) }, style = ButtonStyle.Accent)
                        }
                    }
                    else -> Progress(stringResource(R.string.sort_model_downloading, step.name, (fraction * 100).toInt()), fraction) {
                        graph.send(Command.CancelTextModelDownload(step.id))
                    }
                }
            }
            is SortStep.Unavailable -> JfText(step.reason, style = JfType.body, color = colors.ink70)
            is SortStep.Running -> {
                Progress(stringResource(R.string.sort_running, (step.progress * 100).toInt()), step.progress) { graph.send(Command.CancelGrouping) }
                Groups(step.grouping)
            }
            is SortStep.Failed -> {
                JfText(stringResource(R.string.sort_failed, step.message), style = JfType.body, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    JfButton(stringResource(R.string.action_retry), { by?.let { graph.send(Command.GroupSongs(collection, it)) } })
                }
            }
            is SortStep.Done -> {
                Groups(step.grouping)
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                    AiSorting.sortPlaylist(step.grouping)?.let { sort ->
                        JfButton(stringResource(R.string.sort_playlist), { graph.send(sort) })
                    }
                    if (step.grouping.canMakePlaylists) {
                        JfButton(stringResource(R.string.sort_make_playlists), {
                            graph.send(Command.MakeGroupPlaylists(AiSorting.groupNames(step.grouping, playlist) { groupText(context, step.grouping.by, it) }))
                        }, style = ButtonStyle.Accent)
                    }
                }
            }
        }
    }
}

/** A line of progress with its bar and Cancel. */
@Composable
private fun Progress(text: String, fraction: Float, onCancel: () -> Unit) {
    val colors = Jf.colors
    JfText(text, style = JfType.body, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    Box(Modifier.fillMaxWidth().height(4.dp).clip(RoundedCornerShape(2.dp)).background(colors.ink06)) {
        Box(Modifier.fillMaxWidth(fraction.coerceIn(0f, 1f)).height(4.dp).background(colors.accent))
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
        JfButton(stringResource(R.string.action_cancel), onCancel, style = ButtonStyle.Quiet)
    }
}

/** The groups: each worded, with its number of songs. */
@Composable
private fun Groups(grouping: Grouping) {
    val context = LocalContext.current
    val colors = Jf.colors
    Column {
        grouping.groups.forEachIndexed { i, group ->
            if (i > 0) Divider()
            Row(Modifier.fillMaxWidth().padding(vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                JfText(groupText(context, grouping.by, group), style = JfType.listTitle, maxLines = 1, modifier = Modifier.weight(1f))
                JfText(pluralStringResource(R.plurals.count_songs, group.songs.size, group.songs.size), style = JfType.small, color = colors.ink70)
            }
            // Why they were not sorted (ADR-0035).
            val word = AiSorting.word(grouping.by, group)
            if (word is GroupWord.NotSorted) {
                JfText(stringResource(R.string.group_not_sorted_reason, word.sources), style = JfType.small, color = colors.ink70, modifier = Modifier.padding(bottom = 10.dp))
            }
        }
    }
}

private fun groupByLabel(by: GroupBy): Int = when (by) {
    GroupBy.Language -> R.string.sort_by_language
    GroupBy.Singer -> R.string.sort_by_singer
    GroupBy.Style -> R.string.sort_by_style
    GroupBy.Mood -> R.string.sort_by_mood
}

/** A group's words: the app's, the platform's name of a language, or the core's name. */
fun groupText(context: Context, by: GroupBy, group: SongGroup): String = when (val word = AiSorting.word(by, group)) {
    is GroupWord.Known -> context.getString(knownGroup(word.word))
    is GroupWord.Name -> word.text
    is GroupWord.NotSorted -> context.getString(R.string.group_not_sorted)
    is GroupWord.Language -> {
        val locale = context.resources.configuration.locales[0] ?: Locale.getDefault()
        Locale.forLanguageTag(word.tag).getDisplayName(locale)
            .takeIf { it.isNotBlank() && it != word.tag }
            ?.replaceFirstChar { if (it.isLowerCase()) it.titlecase(locale) else it.toString() }
            ?: word.tag
    }
}

private fun knownGroup(word: KnownGroup): Int = when (word) {
    KnownGroup.Cantonese -> R.string.group_cantonese
    KnownGroup.Instrumental -> R.string.group_instrumental
    KnownGroup.UnknownLanguage -> R.string.group_unknown_language
    KnownGroup.UnknownSinger -> R.string.group_unknown_singer
    KnownGroup.UnknownStyle -> R.string.group_unknown_style
    KnownGroup.Pop -> R.string.group_pop
    KnownGroup.Rock -> R.string.group_rock
    KnownGroup.Metal -> R.string.group_metal
    KnownGroup.HipHop -> R.string.group_hip_hop
    KnownGroup.RnbSoul -> R.string.group_rnb_soul
    KnownGroup.Electronic -> R.string.group_electronic
    KnownGroup.Jazz -> R.string.group_jazz
    KnownGroup.Blues -> R.string.group_blues
    KnownGroup.Classical -> R.string.group_classical
    KnownGroup.Folk -> R.string.group_folk
    KnownGroup.Country -> R.string.group_country
    KnownGroup.Latin -> R.string.group_latin
    KnownGroup.Reggae -> R.string.group_reggae
    KnownGroup.Soundtrack -> R.string.group_soundtrack
    KnownGroup.World -> R.string.group_world
    KnownGroup.EasyListening -> R.string.group_easy_listening
    KnownGroup.Calm -> R.string.group_calm
    KnownGroup.Upbeat -> R.string.group_upbeat
    KnownGroup.Sad -> R.string.group_sad
    KnownGroup.Romantic -> R.string.group_romantic
    KnownGroup.Unclear -> R.string.group_unclear
    KnownGroup.NoLyrics -> R.string.group_no_lyrics
}
