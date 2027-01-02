package org.jellyfesh.android.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.findActivity
import org.jellyfesh.android.ui.motion.Opens
import org.jellyfesh.android.ui.theme.ButtonKind
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.GlassGrade
import org.jellyfesh.android.ui.theme.GlassSurface
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.TrialSnapshot
import org.jellyfesh.logic.settings.TrialModel
import org.jellyfesh.tokens.Tokens

/**
 * The bar Settings › Appearance and Customize's page show while new looks are tried (ADR-0046):
 * "Trying a new look." with Undo and Keep, on top of the player and the tab bar, where it stays while
 * the page scrolls: a part of the window's floating chrome (AppRoot), so the page fades out above it.
 * Keep saves the trial, or opens the Pro sheet when it tries a Pro look while Pro is off (the core
 * keeps it once a code turns Pro on). Hidden while nothing is tried.
 */
@Composable
fun TrialBar(trial: TrialSnapshot, modifier: Modifier = Modifier) {
    val note = TrialModel.note(trial)
    // What it says as it goes is what it said.
    val last = remember { arrayOf(note) }
    if (note != null) last[0] = note
    Opens(note != null, Jf.effects.moves.notice, modifier) {
        val graph = LocalGraph.current
        val sheets = rememberProSheets()
        val colors = Jf.colors
        val shape = rounded(Tokens.Radius.rXl.dp)
        val title = stringResource(R.string.trial_title)
        GlassSurface(
            Modifier.readingWidth().fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp).semantics { paneTitle = title },
            grade = GlassGrade.Veil,
            shape = shape,
            blur = false,
            floating = true,
        ) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .clip(shape)
                    .background(colors.accentSoft)
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Column(Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    JfText(title, style = JfType.label, color = colors.ink90)
                    JfText(
                        stringResource(if (last[0] == TrialModel.Note.NeedsPro) R.string.trial_needs_pro else R.string.trial_keep_or_undo),
                        style = JfType.small,
                        color = colors.ink70,
                    )
                }
                JfButton(stringResource(R.string.trial_undo), { graph.send(Command.UndoTrial) }, kind = ButtonKind.Small)
                JfButton(stringResource(R.string.trial_keep), {
                    if (TrialModel.keep(trial) == TrialModel.Keep.ProSheet) sheets.open()
                    graph.send(Command.KeepTrial)
                }, style = ButtonStyle.Accent, kind = ButtonKind.Small)
            }
        }
    }
}

/**
 * Undoes a trial that was not kept when the page that started it goes ([key]: the page; another
 * Settings section, another screen). The Pro sheet over the page leaves it, and so does turning
 * the phone (the activity is not made again then, and a remade one keeps the trial).
 */
@Composable
fun UndoTrialWhenLeft(key: Any, trial: TrialSnapshot) {
    val graph = LocalGraph.current
    val activity = LocalContext.current.findActivity()
    val current by rememberUpdatedState(trial)
    DisposableEffect(key) {
        onDispose {
            if (activity?.isChangingConfigurations != true && TrialModel.undoOnLeaving(current)) graph.send(Command.UndoTrial)
        }
    }
}
