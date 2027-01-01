package org.jellyfesh.android.ui.settings

import android.text.format.Formatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import java.text.DateFormat
import java.time.ZoneId
import java.util.Date
import org.jellyfesh.android.BuildConfig
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.BackBar
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.EmptyState
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.NavRow
import org.jellyfesh.android.ui.components.Notice
import org.jellyfesh.android.ui.components.Panel
import org.jellyfesh.android.ui.components.SectionHeader
import org.jellyfesh.android.ui.components.SettingRow
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.library.barFade
import org.jellyfesh.android.ui.library.listPadding
import org.jellyfesh.android.ui.nav.LocalNav
import org.jellyfesh.android.ui.sources.PluginIcon
import org.jellyfesh.android.ui.sources.PluginSettingsPanel
import org.jellyfesh.android.ui.sources.rememberPluginInstaller
import org.jellyfesh.android.ui.sources.rememberSignIn
import org.jellyfesh.android.ui.sources.signInLabel
import org.jellyfesh.android.ui.theme.Badge
import org.jellyfesh.android.ui.theme.ButtonKind
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfSwitch
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.fadeUnderTop
import org.jellyfesh.logic.core.AuthMethod
import org.jellyfesh.logic.core.CodeProblem
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.TextModelStatus
import org.jellyfesh.logic.core.TextModelState
import org.jellyfesh.logic.core.PluginBadge
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.SpeechModel
import org.jellyfesh.logic.core.SpeechModelStatus
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.settings.AboutInfo
import org.jellyfesh.logic.settings.AccountModel
import org.jellyfesh.logic.settings.Extensions
import org.jellyfesh.logic.settings.ProLine
import org.jellyfesh.logic.settings.ProModel
import org.jellyfesh.logic.settings.TrialModel
import org.jellyfesh.logic.settings.SignInDeviceModel
import org.jellyfesh.logic.sources.UnofficialPlugins
import org.jellyfesh.logic.state.CoreState

// ---- Settings › Extensions (docs/ui.md; ADR-0019, ADR-0020, ADR-0021, ADR-0032) ------------------

/**
 * Jellyfesh Pro (ADR-0032): the account this device is in (ADR-0057) with what can be done with it; where Pro
 * comes from (Pro Preview, a purchase, a code) or what the code's checks said, with Check Again and Remove
 * Code… for a code, or what Pro holds; the ways to get it; then the Licence Agreement, the Privacy Policy and
 * the Terms of Sale. A code may be kept beside an account without Pro: both say how they stand.
 */
internal fun LazyListScope.jellyfeshPro(state: CoreState) {
    item(key = "pro") {
        val graph = LocalGraph.current
        val sheets = rememberProSheets()
        val pro = state.pro
        val line = ProModel.line(pro, System.currentTimeMillis(), ZoneId.systemDefault())
        SettingsCard(stringResource(R.string.pro_title)) {
            Column {
                AccountStatus(pro, sheets)
                if (pro.account != null && pro.code != null) Divider()
                if (pro.account == null || line != ProLine.Offer) SettingRow(proLineText(line)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (ProModel.canCheckAgain(pro)) {
                            val checking = ProModel.isChecking(pro)
                            JfButton(
                                stringResource(if (checking) R.string.pro_checking else R.string.pro_check_again),
                                { graph.send(Command.CheckCode) },
                                enabled = !checking,
                            )
                        }
                        if (ProModel.canRemoveCode(pro)) {
                            JfButton(stringResource(R.string.pro_remove_code_ask), { sheets.removeCode(graph::send) }, style = ButtonStyle.Danger)
                        }
                    }
                }
                // Until when Pro stays on unless this device signs in (ADR-0054).
                SignInDeviceModel.byMs(pro)?.let { ProNote(stringResource(R.string.pro_sign_in_by, mediumDate(it))) }
                // The code's expiry, and what entering a code sends (ADR-0043).
                ProModel.expiryLastMs(pro)?.let { lastMs ->
                    ProNote(stringResource(R.string.pro_code_works_until, mediumDate(lastMs)))
                }
                // Not under an account that has Pro: nobody enters a code there.
                ProModel.sent(pro)?.takeUnless { AccountModel.isIn(pro) && pro.active && pro.code == null }?.let { sent ->
                    ProNote(stringResource(codeSentText(sent)))
                }
                if (!pro.active || pro.signIn != null) {
                    ProOffers(pro, sheets, Modifier.padding(start = 16.dp, end = 16.dp, bottom = 12.dp))
                }
            }
        }
    }
    item(key = "pro-links") {
        val context = LocalContext.current
        val links = remember { AboutInfo.links(BuildConfig.WEBSITE) } ?: return@item
        SettingsCard(null) {
            LinkRow(stringResource(R.string.about_licence_agreement)) { openLink(context, links.licenceAgreement) }
            Divider()
            LinkRow(stringResource(R.string.about_privacy_policy)) { openLink(context, links.privacyPolicy) }
            Divider()
            LinkRow(stringResource(R.string.about_terms_of_sale)) { openLink(context, links.termsOfSale) }
        }
    }
}

/** The Pro group's line in the words every app uses (docs/ui.md, ADR-0032 §5). */
@Composable
private fun proLineText(line: ProLine): String = when (line) {
    ProLine.Preview -> stringResource(R.string.pro_preview)
    ProLine.Purchased -> stringResource(R.string.pro_purchased)
    is ProLine.On -> when {
        line.signedIn && line.today -> stringResource(R.string.pro_code_signed_in_today, line.suffix)
        line.signedIn -> stringResource(R.string.pro_code_signed_in, line.suffix, mediumDate(line.checkedAtMs))
        line.today -> stringResource(R.string.pro_code_on_today, line.suffix)
        else -> stringResource(R.string.pro_code_on, line.suffix, mediumDate(line.checkedAtMs))
    }
    ProLine.Checking -> stringResource(R.string.pro_code_checking)
    is ProLine.Unchecked -> stringResource(R.string.pro_code_unchecked, mediumDate(line.untilMs))
    is ProLine.Paused -> stringResource(
        when (line.problem) {
            CodeProblem.Offline -> R.string.pro_paused_offline
            CodeProblem.Unavailable -> R.string.pro_paused_unavailable
            CodeProblem.Invalid -> R.string.pro_paused_invalid
        },
    )
    ProLine.SignInNeeded -> stringResource(R.string.pro_paused_sign_in)
    ProLine.Removed -> stringResource(R.string.pro_code_removed)
    is ProLine.Expired -> stringResource(R.string.pro_code_expired, mediumDate(line.lastMs))
    ProLine.SignedOut -> stringResource(R.string.pro_code_signed_out)
    ProLine.Offer -> stringResource(R.string.pro_offer)
}

/** A quieter line in the Pro group: the code's expiry, or what entering a code sends. */
@Composable
private fun ProNote(text: String) {
    JfText(text, Modifier.padding(start = 16.dp, end = 16.dp, bottom = 12.dp), style = JfType.small, color = Jf.colors.ink70)
}

/** A date as the device's locale writes it (medium style). */
internal fun mediumDate(ms: Long): String = DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(ms))

/**
 * The installed extensions, each opening its page, with Install from File… in the heading where
 * the build installs plugins. An extension that needs Pro carries the Pro badge while Pro is
 * inactive.
 */
internal fun LazyListScope.installedExtensions(state: CoreState) {
    item(key = "ext") {
        val nav = LocalNav.current
        val extensions = Extensions.list(state.sources.plugins)
        val install = if (state.sources.canInstallPlugins) rememberPluginInstaller() else null
        SettingsCard(
            stringResource(R.string.sources_installed),
            action = install?.let { { JfButton(stringResource(R.string.action_install_plugin), it, kind = ButtonKind.Small, icon = R.drawable.ic_add) } },
        ) {
            if (extensions.isEmpty()) SettingRow(stringResource(R.string.extensions_empty))
            extensions.forEachIndexed { i, plugin ->
                if (i > 0) Divider()
                NavRow(
                    title = plugin.name,
                    subtitle = extensionStatus(plugin),
                    onClick = { nav.push(Screen.Extension(plugin.id)) },
                    leading = { PluginIcon(plugin.name, plugin.icon) },
                    badge = stringResource(R.string.pro_badge).takeIf { Extensions.showsProBadge(plugin, state.pro) },
                )
            }
        }
    }
}

/** An extension's line: its badge, and Off while it is off. */
@Composable
private fun extensionStatus(plugin: PluginSummary): String {
    val badge = stringResource(if (plugin.badge == PluginBadge.Official) R.string.badge_official else R.string.badge_community)
    return if (plugin.enabled) badge else listOf(badge, stringResource(R.string.source_disabled)).joinToString(" · ")
}

/** Appearance › Customize…: opens Extensions › Customize, with the Pro badge while Pro is inactive. */
internal fun LazyListScope.customize(state: CoreState) {
    val plugin = Extensions.customize(state.sources.plugins, state.look) ?: return
    item(key = "customize") {
        val nav = LocalNav.current
        SettingsCard(null) {
            NavRow(
                title = stringResource(R.string.customize_row),
                subtitle = stringResource(R.string.customize_row_desc),
                onClick = { nav.push(Screen.Extension(plugin.id)) },
                badge = stringResource(R.string.pro_badge).takeIf { Extensions.showsProBadge(plugin, state.pro) },
            )
        }
    }
}

/**
 * An extension's page: its name and badge; "Part of Jellyfesh Pro." with Learn More… while Pro
 * is inactive; Enabled; its account (AI Lyrics' online mode: Sign In, or "API Key Added" and Sign
 * Out); its settings by group, with Reset to Defaults for an appearance plugin; for AI Lyrics the
 * On-Device Models and Sending Audio; and "Version 1.2.0 · Author". An appearance plugin's settings
 * (Customize) are tried on the whole app as they change (ADR-0046), with the floating trial bar;
 * leaving the page undoes what was not kept.
 */
@Composable
fun ExtensionScreen(pluginId: String, state: CoreState) {
    val graph = LocalGraph.current
    val nav = LocalNav.current
    val sheets = rememberProSheets()
    val plugin = state.sources.plugins.firstOrNull { it.id == pluginId }
    val tries = plugin != null && TrialModel.triesSettings(plugin)
    if (tries) UndoTrialWhenLeft(pluginId, state.trial)
    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize().fadeUnderTop(barFade()), contentPadding = listPadding()) {
            item(key = "bar-space") { Box(Modifier.windowInsetsPadding(WindowInsets.statusBars).padding(top = 56.dp)) }
            if (plugin == null) {
                item(key = "gone") { EmptyState(R.drawable.ic_sparkle, stringResource(R.string.source_gone), null) }
                return@LazyColumn
            }
            val needsPro = Extensions.showsProBadge(plugin, state.pro)
            item(key = "header") {
                Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    JfText(plugin.name, style = JfType.title)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Badge(
                            stringResource(if (plugin.badge == PluginBadge.Official) R.string.badge_official else R.string.badge_community),
                            warning = plugin.badge == PluginBadge.Community,
                        )
                        if (needsPro) org.jellyfesh.android.ui.theme.ProBadge()
                    }
                }
            }
            if (needsPro) {
                item(key = "pro") { Notice(stringResource(R.string.pro_part_of), action = stringResource(R.string.pro_learn_more) to sheets::open) }
            }
            item(key = "enable") {
                Panel {
                    SettingRow(stringResource(R.string.source_enabled)) {
                        // An unofficial extension follows Allow Unofficial Plugins and asks nothing (ADR-0033).
                        JfSwitch(
                            plugin.enabled,
                            { on -> graph.send(Command.SetPluginEnabled(plugin.id, on)) },
                            enabled = UnofficialPlugins.canSwitch(plugin, state.sources),
                        )
                    }
                }
            }
            if (plugin.authMethods.isNotEmpty()) {
                item(key = "account-h") { SectionHeader(stringResource(R.string.source_account)) }
                item(key = "account") { ExtensionAccount(plugin) }
            }
            item(key = "settings") { PluginSettingsPanel(plugin, resetToDefaults = Extensions.changesTheLook(plugin), trial = state.trial) }
            if (Extensions.makesLyrics(plugin) && Extensions.aiLyrics(state.sources.plugins, state.aiLyrics)?.id == plugin.id) {
                val models = state.aiLyrics.models
                if (models.isNotEmpty()) {
                    item(key = "models-h") { SectionHeader(stringResource(R.string.ai_models)) }
                    item(key = "models") {
                        Panel {
                            models.forEachIndexed { i, model ->
                                if (i > 0) Divider()
                                SpeechModelRow(model)
                            }
                        }
                    }
                }
                val consents = Extensions.consents(state.aiLyrics, plugin.id)
                if (consents.isNotEmpty()) {
                    item(key = "sending-h") { SectionHeader(stringResource(R.string.ai_sending_audio)) }
                    item(key = "sending") {
                        Panel {
                            consents.forEachIndexed { i, consent ->
                                if (i > 0) Divider()
                                SettingRow(consent.origin) {
                                    JfButton(stringResource(R.string.ai_stop_allowing), {
                                        graph.send(Command.RevokeAudioUpload(consent.plugin, consent.origin))
                                    })
                                }
                            }
                        }
                    }
                }
            }
            // AI Sorting (v0.0.10, ADR-0030): its text model, as AI Lyrics shows its models, and Clear Sorting Results.
            if (plugin.id == state.aiSorting.plugin) {
                val models = state.aiSorting.models
                if (models.isNotEmpty()) {
                    item(key = "text-models-h") { SectionHeader(stringResource(R.string.ai_models)) }
                    item(key = "text-models") {
                        Panel {
                            models.forEachIndexed { i, model ->
                                if (i > 0) Divider()
                                TextModelRow(model)
                            }
                        }
                    }
                }
                item(key = "clear-sorting") {
                    Panel {
                        SettingRow(stringResource(R.string.sort_clear_results)) {
                            JfButton(stringResource(R.string.sort_clear_results), { graph.send(Command.ClearSortingResults) })
                        }
                    }
                }
            }
            item(key = "version") {
                JfText(
                    stringResource(R.string.source_version, plugin.version, plugin.author),
                    style = JfType.caption,
                    color = Jf.colors.ink50,
                    modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 16.dp),
                )
            }
        }
        BackBar(onBack = nav::back, title = plugin?.name, modifier = Modifier.windowInsetsPadding(WindowInsets.statusBars))
    }
}

/**
 * An extension's sign-in. A key-only sign-in (AI Lyrics' online mode) is Sign In, then "API Key
 * Added" with Sign Out; others say who is signed in, as sources do.
 */
@Composable
private fun ExtensionAccount(plugin: PluginSummary) {
    val graph = LocalGraph.current
    val signIn = rememberSignIn()
    val keyOnly = plugin.authMethods == listOf(AuthMethod.ApiKey)
    Panel {
        val account = plugin.account
        when {
            account != null -> SettingRow(if (keyOnly) stringResource(R.string.ai_api_key_added) else stringResource(R.string.source_signed_in, account)) {
                JfButton(stringResource(R.string.action_sign_out), { graph.send(Command.Logout(plugin.id)) }, icon = R.drawable.ic_logout)
            }
            keyOnly -> SettingRow(stringResource(R.string.sign_in_submit), onClick = { signIn.start(plugin, AuthMethod.ApiKey) })
            else -> plugin.authMethods.forEachIndexed { i, method ->
                if (i > 0) Divider()
                SettingRow(stringResource(signInLabel(method)), onClick = { signIn.start(plugin, method) })
            }
        }
    }
}

/** AI Sorting's text model: "Name · Size" with Download, "Downloading… 35%" with Cancel, or "Ready" with Delete…. */
@Composable
private fun TextModelRow(model: TextModelState) {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val title = "${model.name} · ${Formatter.formatShortFileSize(context, model.bytes)}"
    val deleteTitle = stringResource(R.string.ai_model_delete_title, model.name)
    val deleteBody = stringResource(R.string.ai_model_delete_body)
    val deleteLabel = stringResource(R.string.action_delete)
    when (val status = model.state) {
        TextModelStatus.NotDownloaded -> SettingRow(title) {
            JfButton(stringResource(R.string.ai_model_download), { graph.send(Command.DownloadTextModel(model.id)) })
        }
        is TextModelStatus.Downloading -> SettingRow(title, description = stringResource(R.string.ai_model_downloading, (status.fraction.coerceIn(0f, 1f) * 100).toInt())) {
            JfButton(stringResource(R.string.action_cancel), { graph.send(Command.CancelTextModelDownload(model.id)) })
        }
        TextModelStatus.Ready -> SettingRow(title, description = stringResource(R.string.ai_model_ready)) {
            JfButton(stringResource(R.string.ai_model_delete_ask), {
                overlays.confirm(deleteTitle, deleteBody, deleteLabel, destructive = true) { graph.send(Command.DeleteTextModel(model.id)) }
            }, style = ButtonStyle.Danger)
        }
        is TextModelStatus.Failed -> SettingRow(title, description = stringResource(R.string.ai_model_failed, status.message)) {
            JfButton(stringResource(R.string.ai_model_download), { graph.send(Command.DownloadTextModel(model.id)) })
        }
    }
}

/** An on-device model: "Name · Size" with Download, "Downloading… 35%" with Cancel, or "Ready" with Delete…. */
@Composable
private fun SpeechModelRow(model: SpeechModel) {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val title = "${model.name} · ${Formatter.formatShortFileSize(context, model.bytes)}"
    val deleteTitle = stringResource(R.string.ai_model_delete_title, model.name)
    val deleteBody = stringResource(R.string.ai_model_delete_body)
    val deleteLabel = stringResource(R.string.action_delete)
    when (val status = model.state) {
        SpeechModelStatus.NotDownloaded -> SettingRow(title) {
            JfButton(stringResource(R.string.ai_model_download), { graph.send(Command.DownloadSpeechModel(model.id)) })
        }
        is SpeechModelStatus.Downloading -> SettingRow(title, description = stringResource(R.string.ai_model_downloading, (status.fraction.coerceIn(0f, 1f) * 100).toInt())) {
            JfButton(stringResource(R.string.action_cancel), { graph.send(Command.CancelSpeechModelDownload(model.id)) })
        }
        SpeechModelStatus.Ready -> SettingRow(title, description = stringResource(R.string.ai_model_ready)) {
            JfButton(stringResource(R.string.ai_model_delete_ask), {
                overlays.confirm(deleteTitle, deleteBody, deleteLabel, destructive = true) { graph.send(Command.DeleteSpeechModel(model.id)) }
            }, style = ButtonStyle.Danger)
        }
        is SpeechModelStatus.Failed -> SettingRow(title, description = stringResource(R.string.ai_model_failed, status.message)) {
            JfButton(stringResource(R.string.ai_model_download), { graph.send(Command.DownloadSpeechModel(model.id)) })
        }
    }
}
