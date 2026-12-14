package org.jellyfesh.android.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.ChoiceRow
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.Overlays
import org.jellyfesh.android.ui.components.SettingRow
import org.jellyfesh.android.ui.settings.TagCheckRow
import org.jellyfesh.android.ui.settings.downloadQualityName
import org.jellyfesh.android.ui.settings.downloadTagName
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfSwitch
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.DownloadQuality
import org.jellyfesh.logic.library.DownloadSheet
import org.jellyfesh.logic.settings.DownloadSettingsModel

/**
 * The Download sheet (docs/ui.md, "Download"; ADR-0041): "Download “{name}”" with the folder
 * (Music/Jellyfesh: Android saves there, ADR-0025 §2, so it has no Change…), the Quality, What to Include
 * (Add Missing Tags, the tags written, greyed while they change nothing, Save .lrc Files and Save Cover
 * Image), the File Names preview, Use These Settings Next Time and Don't Ask Again, then Cancel and
 * Download, which sends through [send] (the storage gate on Android 8 and 9). The rules are
 * [DownloadSheet]'s.
 */
fun showDownloadSheet(
    overlays: Overlays,
    title: String,
    first: DownloadSheet,
    folder: String,
    preview: String?,
    send: (Command) -> Unit,
) {
    overlays.showSheet(title) { dismiss ->
        var sheet by remember { mutableStateOf(first) }
        DownloadSheetContent(
            sheet = sheet,
            folder = folder,
            preview = preview,
            onChange = { sheet = it },
            onCancel = dismiss,
            onDownload = {
                val command = sheet.command()
                dismiss()
                send(command)
            },
        )
    }
}

@Composable
private fun DownloadSheetContent(
    sheet: DownloadSheet,
    folder: String,
    preview: String?,
    onChange: (DownloadSheet) -> Unit,
    onCancel: () -> Unit,
    onDownload: () -> Unit,
) {
    val colors = Jf.colors
    val choices = sheet.choices
    fun change(edit: (org.jellyfesh.logic.core.DownloadChoices) -> org.jellyfesh.logic.core.DownloadChoices) =
        onChange(sheet.copy(choices = edit(sheet.choices)))
    Column(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
        if (folder.isNotBlank()) {
            Heading(stringResource(R.string.download_folder))
            SettingRow(folder)
        }

        Heading(stringResource(R.string.download_quality))
        Column(Modifier.selectableGroup()) {
            DownloadQuality.entries.forEachIndexed { i, quality ->
                if (i > 0) Divider()
                ChoiceRow(stringResource(downloadQualityName(quality)), quality == choices.quality, { change { it.copy(quality = quality) } }, inset = 16.dp)
            }
        }
        if (choices.quality == DownloadQuality.Original) {
            Note(stringResource(R.string.download_original_desc))
        }

        Heading(stringResource(R.string.download_what_to_include))
        Note(stringResource(R.string.download_tags_desc))
        SettingRow(stringResource(R.string.download_add_missing), description = stringResource(R.string.download_add_missing_desc)) {
            JfSwitch(choices.addMissingTags, { on -> change { it.copy(addMissingTags = on) } })
        }
        Divider()
        DownloadSettingsModel.TAGS.forEach { tag ->
            TagCheckRow(downloadTagName(tag.key), tag.of(choices.tags), enabled = sheet.tagsApply) { on ->
                change { it.copy(tags = tag.with(it.tags, on)) }
            }
        }
        Divider()
        SettingRow(stringResource(R.string.download_lrc_files), description = stringResource(R.string.download_lrc_files_desc)) {
            JfSwitch(choices.saveLrcFiles, { on -> change { it.copy(saveLrcFiles = on) } })
        }
        Divider()
        SettingRow(stringResource(R.string.download_cover_image), description = stringResource(R.string.download_cover_image_desc)) {
            JfSwitch(choices.saveCoverImage, { on -> change { it.copy(saveCoverImage = on) } })
        }

        if (!preview.isNullOrBlank()) {
            Heading(stringResource(R.string.download_file_names))
            Note(stringResource(R.string.download_preview, preview), color = colors.ink90)
        }

        Divider(Modifier.padding(top = 8.dp))
        TagCheckRow(stringResource(R.string.download_use_next_time), sheet.useNextTimeTicked, enabled = sheet.useNextTimeFree) { on ->
            change { it.copy(useNextTime = on) }
        }
        TagCheckRow(stringResource(R.string.download_dont_ask_again), choices.dontAskAgain, enabled = true) { on ->
            change { it.copy(dontAskAgain = on) }
        }
        if (sheet.showsDontAskNote) Note(stringResource(R.string.download_dont_ask_note))

        Row(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
        ) {
            JfButton(stringResource(R.string.action_cancel), onCancel, style = ButtonStyle.Quiet)
            JfButton(stringResource(R.string.action_download), onDownload, style = ButtonStyle.Accent)
        }
    }
}

/** A group's heading in the sheet. */
@Composable
private fun Heading(text: String) {
    JfText(
        text,
        Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 4.dp),
        style = JfType.small,
        color = Jf.colors.ink70,
    )
}

/** A line of small print under a row. */
@Composable
private fun Note(text: String, color: androidx.compose.ui.graphics.Color = Jf.colors.ink70) {
    JfText(text, Modifier.padding(horizontal = 16.dp, vertical = 4.dp), style = JfType.small, color = color)
}
