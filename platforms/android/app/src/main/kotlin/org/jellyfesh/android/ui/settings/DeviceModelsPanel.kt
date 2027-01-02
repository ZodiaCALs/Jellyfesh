package org.jellyfesh.android.ui.settings

import android.text.format.Formatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import java.util.Locale
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.BesideOrUnder
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.Panel
import org.jellyfesh.android.ui.components.SectionHeader
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.RadioMark
import org.jellyfesh.logic.core.ModelNote
import org.jellyfesh.logic.settings.DeviceModel
import org.jellyfesh.logic.settings.DeviceModels
import org.jellyfesh.logic.settings.ModelChoice
import org.jellyfesh.logic.settings.ModelKind
import org.jellyfesh.logic.settings.ModelStatus

/**
 * On-Device Models (docs/models.md): the speech models of AI Lyrics, or the text models of AI Sorting, the quickest first. The
 * list is also the choice: the row with the round mark is what the plugin works with. What the device can run, what suits it
 * and what is used is the core's; without a model it can run there is no heading either.
 */
internal fun LazyListScope.deviceModels(kind: ModelKind, models: List<DeviceModel>) {
    if (models.isEmpty()) return
    item(key = "models-h") { SectionHeader(stringResource(R.string.ai_models)) }
    item(key = "models-about") {
        JfText(
            stringResource(if (kind == ModelKind.Speech) R.string.ai_models_speech else R.string.ai_models_text),
            Modifier.padding(start = 16.dp, end = 16.dp, bottom = 8.dp),
            JfType.settingHelp,
            Jf.colors.ink70,
        )
    }
    item(key = "models") {
        val marked = DeviceModels.areChosen(models)
        Panel {
            Column(if (marked) Modifier.selectableGroup() else Modifier) {
                models.forEachIndexed { i, model ->
                    if (i > 0) Divider()
                    DeviceModelRow(kind, model, models, marked)
                }
            }
        }
    }
}

/** One model: its mark, its name and size, what it is good at and what it takes, and its download beside that, or under it where there is no room. */
@Composable
private fun DeviceModelRow(kind: ModelKind, model: DeviceModel, models: List<DeviceModel>, marked: Boolean) {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val colors = Jf.colors
    val size = Formatter.formatShortFileSize(context, model.bytes)
    val choose = { graph.send(kind.choose(model.id)) }
    fun chosen() {
        when (val choice = DeviceModels.choice(model, models)) {
            ModelChoice.Nothing -> Unit
            ModelChoice.Chosen -> choose()
            is ModelChoice.Asks -> overlays.confirm(
                context.getString(R.string.model_download_title, model.name),
                choice.meanwhile?.let { context.getString(R.string.model_download_meanwhile, size, it) } ?: context.getString(R.string.model_download_once, size),
                context.getString(R.string.ai_model_download),
            ) { choose() }
        }
    }
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 60.dp)
            .then(if (marked) Modifier.selectable(model.facts.inUse, role = Role.RadioButton) { chosen() } else Modifier)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        if (marked) RadioMark(model.facts.inUse, Modifier.padding(top = 1.dp))
        BesideOrUnder(Modifier.weight(1f), under = true) {
            Column(Modifier.padding(end = 12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                JfText("${model.name} · $size", style = JfType.settingTitle)
                if (model.facts.recommended) JfText(stringResource(R.string.model_recommended), style = JfType.label, color = colors.accentText)
                model.facts.note?.let { JfText(stringResource(noteText(it)), style = JfType.settingHelp, color = colors.ink70) }
                takes(model)?.let { JfText(it, style = JfType.caption, color = colors.ink50) }
                stands(model)?.let { JfText(it, style = JfType.settingHelp, color = if (model.status.let { s -> s is ModelStatus.Away && s.failed != null }) colors.danger else colors.ink70) }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                when (model.status) {
                    is ModelStatus.Away -> JfButton(stringResource(R.string.ai_model_download), { graph.send(kind.download(model.id)) })
                    is ModelStatus.Downloading -> JfButton(stringResource(R.string.action_cancel), { graph.send(kind.cancel(model.id)) })
                    ModelStatus.Ready -> Unit
                }
                if (DeviceModels.canDelete(model)) {
                    JfButton(stringResource(R.string.ai_model_delete_ask), {
                        overlays.confirm(context.getString(R.string.ai_model_delete_title, model.name), context.getString(R.string.ai_model_delete_body), context.getString(R.string.action_delete), destructive = true) {
                            graph.send(kind.delete(model.id))
                        }
                    }, style = ButtonStyle.Danger)
                }
            }
        }
    }
}

/** "99 languages · needs 650 MB of memory", or the one language it understands. */
@Composable
private fun takes(model: DeviceModel): String? {
    val facts = model.facts
    if (facts.memoryBytes <= 0) return null
    val memory = Formatter.formatShortFileSize(LocalContext.current, facts.memoryBytes)
    val locale = Locale.getDefault()
    return facts.language?.let { stringResource(R.string.model_language, Locale.forLanguageTag(it).getDisplayLanguage(locale), memory) }
        ?: stringResource(R.string.model_languages, facts.languages.toString(), memory)
}

/** How it stands: its download, that it is here, or why it is not; and that it is used once it is. */
@Composable
private fun stands(model: DeviceModel): String? {
    val said = when (val status = model.status) {
        is ModelStatus.Away -> status.failed?.let { stringResource(R.string.ai_model_failed, it) } ?: status.stoppedAt?.let { stringResource(R.string.model_stopped, it) }
        is ModelStatus.Downloading -> stringResource(R.string.ai_model_downloading, (status.fraction * 100).toInt())
        ModelStatus.Ready -> stringResource(R.string.ai_model_ready)
    }
    return listOfNotNull(said, if (model.facts.next) stringResource(R.string.model_next) else null).takeIf { it.isNotEmpty() }?.joinToString(" · ")
}

private fun noteText(note: ModelNote): Int = when (note) {
    ModelNote.Quickest -> R.string.model_note_quickest
    ModelNote.Quick -> R.string.model_note_quick
    ModelNote.QuickEnglish -> R.string.model_note_quick_english
    ModelNote.Light -> R.string.model_note_light
    ModelNote.Balanced -> R.string.model_note_balanced
    ModelNote.Exact -> R.string.model_note_exact
    ModelNote.ExactQuick -> R.string.model_note_exact_quick
    ModelNote.ExactFull -> R.string.model_note_exact_full
    ModelNote.MostExactLight -> R.string.model_note_most_exact_light
    ModelNote.MostExact -> R.string.model_note_most_exact
    ModelNote.Texts -> R.string.model_note_texts
}
