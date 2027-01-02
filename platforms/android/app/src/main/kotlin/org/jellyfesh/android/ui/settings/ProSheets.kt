package org.jellyfesh.android.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.BuildConfig
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.Overlays
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.findActivity
import org.jellyfesh.android.ui.signals.describeFailure
import org.jellyfesh.android.ui.theme.ButtonKind
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfTextField
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.CodeError
import org.jellyfesh.logic.core.ProSnapshot
import org.jellyfesh.logic.settings.AboutInfo
import org.jellyfesh.logic.settings.AccountModel
import org.jellyfesh.logic.settings.CodeAnswer
import org.jellyfesh.logic.settings.CodeEntries
import org.jellyfesh.logic.settings.CodeEntry
import org.jellyfesh.logic.settings.ProModel
import org.jellyfesh.logic.settings.ProSent
import org.jellyfesh.logic.settings.SignInDeviceModel

/**
 * Jellyfesh Pro's sheets (docs/ui.md "The Pro sheet", ADR-0021, ADR-0032): the Pro sheet any Pro
 * action opens while Pro is inactive, Enter Code and Remove Code…. The core decides whether Pro is
 * on and checks codes against the owner's list; these send what the person asks (`EnterCode`,
 * `RemoveCode`, `CheckCode`) or start the store's purchase.
 */
@Stable
class ProSheets internal constructor(private val overlays: Overlays, private val context: android.content.Context) {
    /** The Pro sheet. */
    fun open() {
        overlays.showSheet(context.getString(R.string.pro_title)) { dismiss -> ProSheetContent(this@ProSheets, dismiss) }
    }

    /** Enter Code: the code, Cancel and Activate, and the core's answer. */
    fun enterCode() {
        overlays.showSheet(context.getString(R.string.code_title)) { dismiss -> CodeEntryContent(dismiss) }
    }

    /** Remove Code…, which asks first. */
    fun removeCode(send: (Command) -> Unit) {
        overlays.confirm(
            context.getString(R.string.pro_remove_code_title),
            context.getString(R.string.pro_remove_code_body),
            context.getString(R.string.pro_remove_code),
            destructive = true,
        ) { send(Command.RemoveCode) }
    }

    /** For a Pro action: true when Pro is on and the action can go ahead; otherwise the Pro sheet opens. */
    fun require(pro: ProSnapshot): Boolean {
        if (ProModel.allows(pro)) return true
        open()
        return false
    }
}

@Composable
fun rememberProSheets(): ProSheets {
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    return remember(overlays, context) { ProSheets(overlays, context) }
}

/**
 * The ways to get Pro, for the Pro group and the Pro sheet, the first of them suggested: Sign In This Device…
 * while there is that to offer (ADR-0054), Sign In… where this build has accounts (ADR-0057), Enter Code… where
 * codes work, and Buy Jellyfesh Pro – {price} and Restore Purchases where its store sells it. [beforeCode] runs
 * before a sheet or dialog opens (the Pro sheet closes first).
 */
@Composable
internal fun ProOffers(pro: ProSnapshot, sheets: ProSheets, modifier: Modifier = Modifier, beforeCode: () -> Unit = {}) {
    val purchases = LocalGraph.current.purchases
    val context = LocalContext.current
    val sells = purchases != null && ProModel.sellsIn(pro, purchases.store)
    val codes = ProModel.takesCodes(pro)
    val signsIn = pro.signIn != null
    val accounts = AccountModel.offersSignIn(pro)
    if (!sells && !codes && !signsIn && !accounts) return
    Column(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        fun style(first: Boolean) = if (first) ButtonStyle.Accent else ButtonStyle.Plain
        if (signsIn) {
            val signIn = rememberSignInDevice()
            JfButton(
                stringResource(R.string.sign_in_device_ask),
                {
                    beforeCode()
                    signIn.open()
                },
                Modifier.fillMaxWidth(),
                style = ButtonStyle.Accent,
            )
        }
        if (accounts) {
            val account = rememberAccountSheets(sheets)
            JfButton(
                stringResource(R.string.account_sign_in_ask),
                {
                    beforeCode()
                    account.signIn()
                },
                Modifier.fillMaxWidth(),
                style = style(!signsIn),
            )
        }
        if (codes) {
            JfButton(
                stringResource(R.string.pro_enter_code),
                {
                    beforeCode()
                    sheets.enterCode()
                },
                Modifier.fillMaxWidth(),
                style = style(!signsIn && !accounts && !sells),
                icon = R.drawable.ic_key,
            )
        }
        if (sells && purchases != null) {
            val price by purchases.price.collectAsState()
            JfButton(
                price?.let { stringResource(R.string.pro_buy, it) } ?: stringResource(R.string.pro_buy_plain),
                { context.findActivity()?.let(purchases::buy) },
                Modifier.fillMaxWidth(),
                style = style(!signsIn && !accounts),
            )
            JfButton(stringResource(R.string.pro_restore), purchases::restore, Modifier.fillMaxWidth())
        }
    }
}

@Composable
private fun ProSheetContent(sheets: ProSheets, dismiss: () -> Unit) {
    val graph = LocalGraph.current
    val context = LocalContext.current
    val state by graph.store.state.collectAsState()
    val pro = state.pro
    // Bought or activated while the sheet is open: nothing left to offer.
    LaunchedEffect(pro.active) { if (pro.active) dismiss() }
    val links = remember { AboutInfo.links(BuildConfig.WEBSITE) }
    Column(Modifier.padding(horizontal = 20.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        JfText(stringResource(R.string.pro_pitch), style = JfType.body, color = Jf.colors.ink90)
        if (SignInDeviceModel.needed(pro)) JfText(stringResource(R.string.pro_paused_sign_in), style = JfType.settingTitle, color = Jf.colors.ink90)
        ProOffers(pro, sheets, beforeCode = dismiss)
        JfButton(stringResource(R.string.pro_not_now), dismiss, Modifier.fillMaxWidth())
        if (links != null) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally)) {
                JfButton(stringResource(R.string.about_licence_agreement), { openLink(context, links.licenceAgreement) }, kind = ButtonKind.Small)
                JfButton(stringResource(R.string.about_privacy_policy), { openLink(context, links.privacyPolicy) }, kind = ButtonKind.Small)
            }
        }
    }
}

/**
 * Enter Code: the code goes to the core as typed; the sheet stays while the core reads the code
 * list (Activate reads "Checking…"), closing once the code is kept, or saying why it was refused.
 */
@Composable
private fun CodeEntryContent(dismiss: () -> Unit) {
    val graph = LocalGraph.current
    val context = LocalContext.current
    val state by graph.store.state.collectAsState()
    var code by remember { mutableStateOf("") }
    var entry by remember { mutableStateOf(CodeEntry()) }
    val answer = CodeEntries.answer(entry, state.pro)
    LaunchedEffect(Unit) {
        graph.store.signals.collect { event ->
            if (event is CoreEvent.CommandFailed) entry = CodeEntries.failed(entry, event.id, describeFailure(context, event.error))
        }
    }
    val overlays = LocalOverlays.current
    LaunchedEffect(answer) {
        if (answer != CodeAnswer.Accepted) return@LaunchedEffect
        dismiss()
        // A code that signs devices in is kept while Pro still waits for that: its own dialog comes then.
        if (state.pro.active) overlays.toast(context.getString(R.string.pro_is_on))
    }
    val error = when (answer) {
        is CodeAnswer.Refused -> codeErrorWords(answer.error, state.pro.devicesInUse)
        is CodeAnswer.Failed -> answer.message
        else -> null
    }
    val waiting = answer == CodeAnswer.Waiting
    Column(Modifier.padding(horizontal = 20.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        JfTextField(
            value = code,
            onValueChange = {
                code = it
                // A new code: the last one's answer no longer applies.
                if (!waiting) entry = CodeEntry()
            },
            label = stringResource(R.string.code_field),
            placeholder = "XXXXX-XXXXX-XXXXX-XXXXX",
            error = error,
        )
        if (AccountModel.isIn(state.pro)) JfText(stringResource(R.string.account_code_joins), style = JfType.small, color = Jf.colors.ink70)
        // What entering a code sends, read before one is entered.
        ProModel.sent(state.pro)?.let { JfText(stringResource(codeSentText(it)), style = JfType.small, color = Jf.colors.ink70) }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
            JfButton(stringResource(R.string.action_cancel), dismiss)
            JfButton(stringResource(if (waiting) R.string.code_checking else R.string.code_activate), {
                CodeEntries.send(state.pro, code)?.let { (sent, command) ->
                    entry = sent
                    entry = CodeEntries.sent(entry, graph.sendQuietly(command))
                }
            }, style = ButtonStyle.Accent, enabled = code.isNotBlank() && !waiting)
        }
    }
}

/** What entering a code sends, by the slice each time: the list of codes can name a server while the app runs. */
internal fun codeSentText(sent: ProSent): Int = if (sent == ProSent.Server) R.string.pro_sent_server else R.string.pro_sent_list

/** Why a code was refused, or a sign-in with it; for a full code with the [devicesInUse]. */
@Composable
internal fun codeErrorWords(error: CodeError, devicesInUse: Long?): String =
    if (error == CodeError.Limit) stringResource(R.string.code_limit, (devicesInUse ?: 0L).toString()) else stringResource(codeErrorText(error))

/** Why a code was refused, in the words every app uses (docs/ui.md). */
private fun codeErrorText(error: CodeError): Int = when (error) {
    CodeError.Malformed -> R.string.code_malformed
    CodeError.NotListed -> R.string.code_not_listed
    CodeError.Taken -> R.string.account_error_code_taken
    CodeError.Offline -> R.string.code_offline
    CodeError.Unavailable -> R.string.code_unavailable
    CodeError.Invalid -> R.string.code_invalid
    CodeError.Limit -> R.string.code_limit
    CodeError.Expired -> R.string.code_expired
}
