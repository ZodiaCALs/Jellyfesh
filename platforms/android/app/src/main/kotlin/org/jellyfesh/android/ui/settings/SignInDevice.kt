package org.jellyfesh.android.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.AppGraph
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.DialogActions
import org.jellyfesh.android.ui.components.DialogControls
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.Overlays
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.fadeOutAbove
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ProSignIn
import org.jellyfesh.logic.settings.SignInDeviceModel

/**
 * Sign In This Device (ADR-0054; docs/sign-in-this-device.md): the dialog that offers to sign this device in
 * with the Jellyfesh Pro server, saying why, what is kept there and until when Pro stays on without it.
 * Nothing is sent before the person agrees; closing it in any way is Not Now. It opens once by itself
 * (AppRoot), and again from Settings › Extensions and the Pro sheet.
 */
@Stable
class SignInDevice internal constructor(
    private val overlays: Overlays,
    private val context: android.content.Context,
    private val graph: AppGraph,
    private val sheets: ProSheets,
) {
    /** [onClose] hears that it is gone, however that came. */
    fun open(onClose: () -> Unit = {}) {
        overlays.showDialog(context.getString(R.string.sign_in_device), onClose = {
            graph.send(Command.PutOffSignIn)
            onClose()
        }) { dialog ->
            OfferContent(dialog, enterCode = {
                dialog.close()
                sheets.enterCode()
            })
        }
    }
}

@Composable
fun rememberSignInDevice(): SignInDevice {
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val graph = LocalGraph.current
    val sheets = rememberProSheets()
    return remember(overlays, context, graph, sheets) { SignInDevice(overlays, context, graph, sheets) }
}

@Composable
private fun ColumnScope.OfferContent(dialog: DialogControls, enterCode: () -> Unit) {
    val graph = LocalGraph.current
    val colors = Jf.colors
    val state by graph.store.state.collectAsState()
    var asked by remember { mutableStateOf(false) }
    // The offer last seen stays while the dialog goes.
    var offer by remember { mutableStateOf<ProSignIn?>(null) }
    state.pro.signIn?.let { offer = it }
    when (SignInDeviceModel.step(state.pro, asked)) {
        SignInDeviceModel.Step.Show -> Unit
        SignInDeviceModel.Step.Close -> LaunchedEffect(Unit) { dialog.finish() }
        SignInDeviceModel.Step.EnterCode -> LaunchedEffect(Unit) { enterCode() }
    }
    val shown = offer ?: return
    // More of it than the window holds scrolls, and fades out where it goes on.
    val scroll = rememberScrollState()
    Column(
        Modifier.weight(1f, fill = false).then(if (scroll.canScrollForward) Modifier.fadeOutAbove(0.dp, 28.dp) else Modifier).verticalScroll(scroll),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        JfText(stringResource(R.string.sign_in_device_why), style = JfType.small, color = colors.ink90)
        JfText(stringResource(R.string.sign_in_device_kept), style = JfType.small, color = colors.ink70)
        JfText(
            if (shown.needed) stringResource(R.string.sign_in_device_needed) else stringResource(R.string.sign_in_device_until, mediumDate(shown.untilMs)),
            style = JfType.small,
            color = colors.ink90,
        )
    }
    // Why the last try failed, in Enter Code's words, over the buttons.
    shown.error?.takeUnless { shown.signingIn }?.let { error ->
        JfText(codeErrorWords(error, shown.devicesInUse), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, JfType.small, colors.danger)
    }
    DialogActions {
        JfButton(stringResource(R.string.pro_not_now), dialog::close)
        JfButton(
            stringResource(if (shown.signingIn) R.string.sign_in_device_running else R.string.sign_in_device),
            {
                asked = true
                // The slice says why it failed, so no message says it too.
                SignInDeviceModel.press(shown)?.let(graph::sendQuietly)
            },
            style = ButtonStyle.Accent,
            enabled = !shown.signingIn,
        )
    }
}
