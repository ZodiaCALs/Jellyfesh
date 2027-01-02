package org.jellyfesh.android.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfTextField
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.SegmentedControl
import org.jellyfesh.logic.core.ProxyMode
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.sources.ProxyForm

/**
 * Proxy (docs/proxy.md): System, None, or one of the person's own with its address and, where it wants them, a name
 * and a password. A field is sent when it is left ([ProxyForm]), and shows what the core made of it.
 */
@Composable
internal fun ProxyCard(settings: Settings) {
    val graph = LocalGraph.current
    val proxy = settings.proxy
    var form by remember { mutableStateOf(ProxyForm.of(proxy)) }
    LaunchedEffect(proxy) { form = ProxyForm.of(proxy) }
    val leave = {
        // The newest settings, whatever else was changed while this was typed.
        val latest = graph.store.state.value.settings
        form.commands(latest).forEach(graph::send)
        form = form.sent()
    }
    val title = stringResource(R.string.proxy_title)
    val optional = stringResource(R.string.sign_in_optional)
    SettingsCard(title) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            SegmentedControl(
                options = ProxyMode.entries,
                selected = proxy.mode,
                label = {
                    stringResource(
                        when (it) {
                            ProxyMode.System -> R.string.appearance_system
                            ProxyMode.None -> R.string.proxy_none
                            ProxyMode.Custom -> R.string.proxy_custom
                        },
                    )
                },
                onSelect = { mode -> ProxyForm.choose(settings, mode)?.let(graph::send) },
                description = title,
            )
            if (proxy.mode == ProxyMode.Custom) {
                val wrong = form.wrongAddress { address -> graph.client?.proxyAddressOk(address) ?: true }
                JfTextField(
                    form.address,
                    { form = form.copy(address = it) },
                    stringResource(R.string.proxy_address),
                    placeholder = EXAMPLE,
                    keyboard = KeyboardType.Uri,
                    error = if (wrong) stringResource(R.string.proxy_address_wrong) else null,
                    onLeave = leave,
                )
                JfTextField(form.name, { form = form.copy(name = it) }, stringResource(R.string.proxy_user_name), labelNote = optional, autoCorrect = false, onLeave = leave)
                JfTextField(form.shownPassword, { form = form.typePassword(it) }, stringResource(R.string.proxy_password), labelNote = optional, secret = true, onLeave = leave)
            }
            JfText(stringResource(R.string.proxy_desc), style = JfType.settingHelp, color = Jf.colors.ink70)
        }
    }
}

/** An address as the field wants it (docs/proxy.md). */
private const val EXAMPLE = "http://127.0.0.1:7890"
