package org.jellyfesh.android.ui.library

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.PlaylistImportUpdate
import org.jellyfesh.logic.playlist.PlaylistImportSheet
import org.jellyfesh.logic.playlist.PlaylistImports
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.launch
import org.jellyfesh.android.AppGraph
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.Overlays
import org.jellyfesh.android.ui.components.SheetAction
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.playlist.PlaylistFiles
import androidx.compose.ui.res.stringResource
import org.jellyfesh.logic.playlist.PlaylistFormat

/**
 * Import Playlist… and Export Playlist… (M3U8 or CSV, v0.0.10) through the system's document
 * picker: a picked file goes to the core's `ImportPlaylist`, and `export_playlist` writes the file
 * the person created, in the format chosen first (docs/ui.md, "Playlists" and "CSV playlists"; the
 * copying is in [org.jellyfesh.android.library.LibraryAccess]).
 */
@Stable
class PlaylistTransfer internal constructor(
    /** Opens the picker for an M3U or M3U8 file to import. */
    val import: () -> Unit,
    /** Opens the picker to create the M3U8 file for playlist `id`, named after it. */
    val export: (id: Long, name: String) -> Unit,
)

@Composable
fun rememberPlaylistTransfer(): PlaylistTransfer {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    // The playlist being exported while the picker is open (kept if the activity is recreated).
    var exportingId by rememberSaveable { mutableStateOf<Long?>(null) }
    var exportingName by rememberSaveable { mutableStateOf<String?>(null) }
    val importer = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            val sent = graph.library.importPlaylist(uri)
            // The core then reports the new playlist (PlaylistCreated) or why it failed.
            overlays.toast(context.getString(if (sent) R.string.toast_playlist_importing else R.string.toast_playlist_import_failed))
        }
    }
    // The format chosen first (Android's save dialog has no file types to choose from, docs/ui.md).
    var exportingFormat by rememberSaveable { mutableStateOf(PlaylistFormat.M3u8) }
    val onCreated: (android.net.Uri?) -> Unit = created@{ uri ->
        val id = exportingId
        val name = exportingName.orEmpty()
        val format = exportingFormat
        exportingId = null
        exportingName = null
        if (uri == null || id == null) return@created
        scope.launch {
            val failure = graph.library.exportPlaylist(id, uri, format)
            overlays.toast(
                if (failure == null) {
                    context.getString(R.string.toast_playlist_exported, name)
                } else {
                    context.getString(R.string.toast_playlist_export_failed, failure)
                },
            )
        }
    }
    val m3u8 = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(PlaylistFormat.M3u8.mimeType), onCreated)
    val csv = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(PlaylistFormat.Csv.mimeType), onCreated)
    val m3u8Label = stringResource(R.string.export_format_m3u8)
    val csvLabel = stringResource(R.string.export_format_csv)
    return remember(importer, m3u8, csv) {
        PlaylistTransfer(
            import = { importer.launch(PlaylistFiles.IMPORT_TYPES.toTypedArray()) },
            export = { id, name ->
                fun start(format: PlaylistFormat) {
                    exportingId = id
                    exportingName = name
                    exportingFormat = format
                    (if (format == PlaylistFormat.Csv) csv else m3u8).launch(PlaylistFiles.exportName(name, format))
                }
                // M3U8 or CSV first, as Jellyfesh Web asks (docs/ui.md, "CSV playlists").
                overlays.showActions(
                    context.getString(R.string.action_export_playlist),
                    name,
                    listOf(
                        SheetAction(m3u8Label, R.drawable.ic_export) { start(PlaylistFormat.M3u8) },
                        SheetAction(csvLabel, R.drawable.ic_export) { start(PlaylistFormat.Csv) },
                    ),
                )
            },
        )
    }
}

/**
 * A playlist's own items in its More menu, after the ones every collection has: Rename…, Export
 * Playlist… and Delete Playlist…, which asks first (docs/ui.md, "Steps that ask first").
 */
@Stable
class PlaylistActions internal constructor(
    private val graph: AppGraph,
    private val overlays: Overlays,
    private val transfer: PlaylistTransfer,
    private val context: android.content.Context,
) {
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** New Playlist…: asks for the name first, then creates it. */
    fun create() {
        overlays.prompt(s(R.string.playlist_new_title), s(R.string.playlist_name), "", s(R.string.action_create)) { name ->
            graph.send(Command.CreatePlaylist(name, emptyList()))
        }
    }

    /** [afterDelete] runs once the person confirmed (a playlist's page goes back). */
    fun items(id: Long, name: String, afterDelete: () -> Unit = {}): List<SheetAction> = listOf(
        SheetAction(s(R.string.action_rename_ask), R.drawable.ic_edit) {
            overlays.prompt(s(R.string.playlist_rename_title), s(R.string.playlist_name), name, s(R.string.action_rename)) {
                graph.send(Command.RenamePlaylist(id, it))
            }
        },
        SheetAction(s(R.string.action_export_playlist), R.drawable.ic_export) { transfer.export(id, name) },
        SheetAction(s(R.string.action_delete_playlist_ask), R.drawable.ic_trash, destructive = true) {
            overlays.confirm(s(R.string.playlist_delete_title, name), s(R.string.playlist_delete_body), s(R.string.action_delete_playlist), destructive = true) {
                graph.send(Command.DeletePlaylist(id))
                afterDelete()
            }
        },
    )
}

@Composable
fun rememberPlaylistActions(transfer: PlaylistTransfer = rememberPlaylistTransfer()): PlaylistActions {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    return remember(graph, overlays, transfer, context) { PlaylistActions(graph, overlays, transfer, context) }
}

/**
 * A CSV import's sheets (docs/ui.md, "CSV playlists", v0.0.10), as the core reports it
 * (`PlaylistImport`): "Finding Songs… {done} of {total}" with Cancel, which keeps the songs found so
 * far and goes on to the result; then "{n} of {m} songs found", the songs not found by title and
 * artist, and Done. Closed with Back or a tap outside while it searches, it is Cancel, and the
 * result opens again ([PlaylistImportSheet]). One per window, from the main UI.
 */
@Composable
fun PlaylistImportSheets() {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    var current by remember { mutableStateOf<PlaylistImportUpdate?>(null) }
    val sheet = remember { PlaylistImportSheet() }
    LaunchedEffect(graph, overlays) {
        graph.store.signals.collect { event ->
            if (event !is CoreEvent.PlaylistImport) return@collect
            val update = event.update
            current = update
            if (sheet.opens(update)) {
                overlays.showSheet(update.name, onClose = { current?.let(sheet::closed)?.let(graph::send) }) { dismiss ->
                    current?.let { ImportProgress(it, graph::send, dismiss) }
                }
            }
        }
    }
}

@Composable
private fun ImportProgress(update: PlaylistImportUpdate, send: (Command) -> Long, dismiss: () -> Unit) {
    val colors = Jf.colors
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (!update.finished) {
            JfText(
                stringResource(R.string.import_finding, update.done, update.total),
                style = JfType.body,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
            ImportBar(PlaylistImports.fraction(update))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                JfButton(stringResource(R.string.action_cancel), { send(PlaylistImports.cancel(update)) }, style = ButtonStyle.Quiet)
            }
        } else {
            JfText(
                stringResource(R.string.import_found, update.found, update.total),
                style = JfType.heading,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
            update.missing.forEach { song ->
                JfText(PlaylistImports.missingLine(song), style = JfType.small, color = colors.ink70, maxLines = 2)
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                JfButton(stringResource(R.string.action_done), dismiss, style = ButtonStyle.Accent)
            }
        }
    }
}

/** The search's progress: a quiet track with the accent's fill. */
@Composable
private fun ImportBar(fraction: Float) {
    val colors = Jf.colors
    Box(Modifier.fillMaxWidth().height(4.dp).clip(RoundedCornerShape(2.dp)).background(colors.ink06)) {
        Box(Modifier.fillMaxWidth(fraction).height(4.dp).background(colors.accent))
    }
}
