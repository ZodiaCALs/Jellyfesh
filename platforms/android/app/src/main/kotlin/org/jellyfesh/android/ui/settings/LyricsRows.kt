package org.jellyfesh.android.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfSlider
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.logic.lyrics.LyricsLook

// The rows of the lyrics' look (ADR-0059), in Settings › Appearance › Lyrics.

/** Lyrics Size: the value beside the title, and the slider between a small and a large A. Every step is shown at once. */
@Composable
internal fun LyricsSizeRow(scale: Float, onScale: (Float) -> Unit) {
    val colors = Jf.colors
    // The slider tries each size while it moves; the slice's echo does not move it meanwhile.
    var percent by remember { mutableStateOf(LyricsLook.percent(scale).toFloat()) }
    var dragging by remember { mutableStateOf(false) }
    LaunchedEffect(scale) { if (!dragging) percent = LyricsLook.percent(scale).toFloat() }
    val title = stringResource(R.string.lyrics_size)
    val value = stringResource(R.string.transparency_value, percent.toInt())
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            JfText(title, style = JfType.settingTitle, modifier = Modifier.weight(1f))
            JfText(value, style = JfType.time, color = colors.ink70)
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            LetterA(13f)
            JfSlider(
                value = percent,
                range = LyricsLook.SIZES.first.toFloat()..LyricsLook.SIZES.last.toFloat(),
                step = LyricsLook.SIZE_STEP.toFloat(),
                onChange = {
                    dragging = true
                    if (it != percent) onScale(LyricsLook.scale(it))
                    percent = it
                },
                onChangeFinished = { dragging = false },
                description = title,
                valueText = value,
                modifier = Modifier.weight(1f),
            )
            LetterA(22f)
        }
    }
}

/** The small and the large A at the slider's ends. */
@Composable
private fun LetterA(size: Float) =
    JfText("A", Modifier.clearAndSetSemantics {}, JfType.settingTitle.copy(fontSize = size.sp, fontWeight = FontWeight.SemiBold), Jf.colors.ink50, maxLines = 1)
