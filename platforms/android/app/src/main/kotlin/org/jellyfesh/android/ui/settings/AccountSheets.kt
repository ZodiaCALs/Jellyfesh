package org.jellyfesh.android.ui.settings

import android.text.format.DateUtils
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
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.platform.LocalAutofillManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import java.time.ZoneId
import org.jellyfesh.android.AppGraph
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.Overlays
import org.jellyfesh.android.ui.components.WrapRow
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.motion.Switch
import org.jellyfesh.android.ui.theme.ButtonKind
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.IconKind
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfTextField
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.logic.core.AccountDevice
import org.jellyfesh.logic.core.AccountError
import org.jellyfesh.logic.core.AccountState
import org.jellyfesh.logic.core.AccountTask
import org.jellyfesh.logic.core.CodeProblem
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ProSnapshot
import org.jellyfesh.logic.motion.Side
import org.jellyfesh.logic.settings.AccountCode
import org.jellyfesh.logic.settings.AccountForm
import org.jellyfesh.logic.settings.AccountForms
import org.jellyfesh.logic.settings.AccountLine
import org.jellyfesh.logic.settings.AccountModel
import org.jellyfesh.logic.settings.AccountStep

// Accounts for Jellyfesh Pro (ADR-0057; docs/ui.md, "Accounts"; docs/accounts.md): signing in with a name and a password,
// making an account, and the account this device is in. Every rule is the core's: these show what the Pro slice says and send
// what the person asks. What is typed is the sheet's alone, and goes with it.

/** The sheets of a Jellyfesh Pro account. */
@Stable
class AccountSheets internal constructor(private val overlays: Overlays, private val context: android.content.Context, private val graph: AppGraph, private val codes: ProSheets) {
    /** Sign In to Jellyfesh Pro, and Make an Account in its place. */
    fun signIn() = show { dismiss -> SignInContent(dismiss) { codes.enterCode() } }

    /** Your Account: its devices, its password, and deleting it. */
    fun yours() = show { dismiss -> YourAccountContent(dismiss, DEVICES_OF_IT) { codes.enterCode() } }

    /** Change Password alone, for a password that somebody else made. */
    fun password() = show { dismiss -> YourAccountContent(dismiss, PASSWORD) { codes.enterCode() } }

    /** Sign Out…, which asks first. It works offline too. */
    fun signOut(name: String) = overlays.confirm(
        context.getString(R.string.account_sign_out_title, name),
        context.getString(R.string.account_sign_out_body),
        context.getString(R.string.action_sign_out),
        destructive = true,
    ) { graph.send(Command.LeaveAccount) }

    /** A sheet that has its title in it, as its forms have one each. What went wrong in it is not said in the next one. */
    private fun show(content: @Composable (dismiss: () -> Unit) -> Unit) =
        overlays.showSheet(null, onClose = { graph.send(Command.ForgetAccountError) }) { dismiss -> content(dismiss) }
}

@Composable
internal fun rememberAccountSheets(codes: ProSheets): AccountSheets {
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val graph = LocalGraph.current
    return remember(overlays, context, graph, codes) { AccountSheets(overlays, context, graph, codes) }
}

/** One form of a sheet under its title. */
@Composable
private fun Form(title: String, content: @Composable () -> Unit) {
    Column(Modifier.fillMaxWidth().semantics { paneTitle = title }.padding(horizontal = 20.dp, vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        JfText(title, Modifier.semantics { heading() }, JfType.heading, maxLines = 2)
        content()
    }
}

/** What went wrong, over the buttons. */
@Composable
private fun Failure(text: String?) {
    if (text != null) JfText(text, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, JfType.small, Jf.colors.danger)
}

@Composable
private fun SignInContent(dismiss: () -> Unit, enterCode: () -> Unit) {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val moves = Jf.effects.moves
    val state by graph.store.state.collectAsState()
    val pro = state.pro
    // Signed out from elsewhere, the name is there already.
    var form by remember { mutableStateOf(AccountForm(name = pro.account?.name.orEmpty())) }
    // Who makes accounts is asked as the sheet opens; nothing waits for it.
    LaunchedEffect(Unit) { graph.sendQuietly(Command.LookForAccounts) }
    val step = AccountForms.step(form, pro)
    val autofill = LocalAutofillManager.current
    val line = pro.account?.let { accountLineText(AccountModel.line(it, System.currentTimeMillis(), ZoneId.systemDefault())) }
    LaunchedEffect(step) {
        if (step != AccountStep.Done) return@LaunchedEffect
        // The password manager may keep what was typed now that it is right.
        autofill?.commit()
        dismiss()
        overlays.toast(if (pro.active) context.getString(R.string.pro_is_on) else line.orEmpty())
    }
    fun type(next: AccountForm) {
        form = next
        if (pro.accountError != null) graph.send(Command.ForgetAccountError)
    }
    fun send() {
        if (AccountForms.isReady(form, pro)) graph.sendQuietly(AccountForms.send(form))
    }
    // The devices last seen stay while the form goes.
    var devices by remember { mutableStateOf<List<AccountDevice>>(emptyList()) }
    if (step == AccountStep.Devices) pro.accountDevices?.let { devices = it }
    val page = if (step == AccountStep.Devices) DEVICES else if (form.making) MAKING else SIGNING
    Switch(page, { from, to -> moves.section(if (to > from) Side.End else Side.Start) }, Modifier.fillMaxWidth()) { shown ->
        when (shown) {
            SIGNING -> Form(stringResource(R.string.account_sign_in_title)) {
                JfText(stringResource(R.string.account_sign_in_intro), style = JfType.small, color = Jf.colors.ink70)
                JfTextField(form.name, { type(form.copy(name = it)) }, stringResource(R.string.account_name), autoCorrect = false, next = true, fills = ContentType.Username)
                PasswordField(form.password, { type(form.copy(password = it)) }, stringResource(R.string.account_password), ContentType.Password, onGo = ::send)
                JfText(stringResource(R.string.account_sent), style = JfType.small, color = Jf.colors.ink70)
                Failure(pro.accountError?.let { accountErrorWords(it, pro) })
                val busy = pro.accountTask == AccountTask.SigningIn
                JfButton(stringResource(if (busy) R.string.sign_in_device_running else R.string.action_sign_in), ::send, Modifier.fillMaxWidth(), style = ButtonStyle.Accent, enabled = AccountForms.isReady(form, pro))
                if (AccountModel.makesAccounts(pro)) JfButton(stringResource(R.string.account_make_ask), { type(form.copy(making = true)) }, Modifier.fillMaxWidth(), enabled = !AccountForms.isBusy(pro))
                if (pro.codes) {
                    JfButton(stringResource(R.string.account_code_instead), {
                        dismiss()
                        enterCode()
                    }, Modifier.fillMaxWidth(), enabled = !AccountForms.isBusy(pro))
                }
            }
            MAKING -> Form(stringResource(R.string.account_make)) {
                JfTextField(
                    form.name, { type(form.copy(name = it)) }, stringResource(R.string.account_name),
                    supporting = stringResource(R.string.account_name_rule), autoCorrect = false, next = true, fills = ContentType.NewUsername,
                )
                val code = AccountModel.code(pro)
                val last = code == AccountCode.Kept
                PasswordField(form.password, { type(form.copy(password = it)) }, stringResource(R.string.account_password), ContentType.NewPassword, stringResource(R.string.account_password_rule), onGo = if (last) ::send else null)
                if (!last) {
                    JfTextField(
                        form.code, { type(form.copy(code = it)) }, stringResource(if (code == AccountCode.Needed) R.string.code_field else R.string.account_code_optional),
                        placeholder = "XXXXX-XXXXX-XXXXX-XXXXX", autoCorrect = false, onGo = ::send,
                    )
                }
                JfText(stringResource(if (code == AccountCode.Optional) R.string.account_code_later else R.string.account_code_joins), style = JfType.small, color = Jf.colors.ink70)
                JfText(stringResource(R.string.account_sent), style = JfType.small, color = Jf.colors.ink70)
                Failure(pro.accountError?.let { accountErrorWords(it, pro) })
                JfButton(stringResource(if (pro.accountTask == AccountTask.Making) R.string.account_making else R.string.account_make), ::send, Modifier.fillMaxWidth(), style = ButtonStyle.Accent, enabled = AccountForms.isReady(form, pro))
                JfButton(stringResource(R.string.action_back), { type(form.copy(making = false)) }, Modifier.fillMaxWidth(), enabled = !AccountForms.isBusy(pro))
            }
            else -> Form(stringResource(R.string.account_sign_in_title)) {
                JfText(stringResource(R.string.account_limit, devices.size.toString()), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, JfType.small, Jf.colors.ink90)
                val busy = AccountForms.isBusy(pro)
                devices.forEachIndexed { i, device ->
                    if (i > 0) Divider()
                    DeviceText(device)
                    JfButton(
                        stringResource(if (busy && form.insteadOf == device.id) R.string.sign_in_device_running else R.string.account_instead_of),
                        {
                            val (chosen, command) = AccountForms.instead(form, device)
                            form = chosen
                            graph.sendQuietly(command)
                        },
                        kind = ButtonKind.Small,
                        enabled = !busy,
                    )
                }
                JfButton(stringResource(R.string.action_back), { type(form.copy(making = false, insteadOf = null)) }, Modifier.fillMaxWidth(), enabled = !busy)
            }
        }
    }
}

private const val SIGNING = 0
private const val MAKING = 1
private const val DEVICES = 2

/** A password, with an eye that shows what was typed. */
@Composable
private fun PasswordField(value: String, onValue: (String) -> Unit, label: String, fills: ContentType, supporting: String? = null, onGo: (() -> Unit)? = null) {
    var shown by remember { mutableStateOf(false) }
    JfTextField(
        value, onValue, label,
        secret = !shown, keyboard = KeyboardType.Password, supporting = supporting, next = onGo == null, onGo = onGo, fills = fills,
        trailing = {
            JfIconButton(if (shown) R.drawable.ic_eye_off else R.drawable.ic_eye, stringResource(if (shown) R.string.account_password_hide else R.string.account_password_show), { shown = !shown }, kind = IconKind.Row)
        },
    )
}

/** A device's model and system, and when it was last used with which Jellyfesh. */
@Composable
private fun DeviceText(device: AccountDevice, modifier: Modifier = Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        JfText(AccountModel.deviceName(device), style = JfType.listTitle)
        val used = DateUtils.getRelativeTimeSpanString(device.lastMs, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString()
        JfText(stringResource(R.string.account_device_used, device.app, used), style = JfType.small, color = Jf.colors.ink70)
    }
}

@Composable
private fun YourAccountContent(dismiss: () -> Unit, first: Int, enterCode: () -> Unit) {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val moves = Jf.effects.moves
    val state by graph.store.state.collectAsState()
    val pro = state.pro
    LaunchedEffect(Unit) { graph.sendQuietly(Command.LoadAccountDevices) }
    // Deleted, or signed out from elsewhere: Settings says so.
    LaunchedEffect(AccountModel.isIn(pro)) { if (!AccountModel.isIn(pro)) dismiss() }
    var shown by remember { mutableStateOf(pro.account) }
    pro.account?.let { shown = it }
    val account = shown ?: return
    var page by remember { mutableStateOf(first) }
    fun go(to: Int) {
        if (pro.accountError != null) graph.send(Command.ForgetAccountError)
        page = to
    }
    val error = pro.accountError?.let { accountErrorWords(it, pro) }
    val busy = pro.accountTask != null && pro.accountTask != AccountTask.LookingUp
    Switch(page, { from, to -> moves.section(if (to > from) Side.End else Side.Start) }, Modifier.fillMaxWidth()) { at ->
        when (at) {
            DEVICES_OF_IT -> Form(stringResource(R.string.account_yours)) {
                JfText(accountLineText(AccountModel.line(account, System.currentTimeMillis(), ZoneId.systemDefault())), style = JfType.small, color = Jf.colors.ink90)
                val limit = account.limit
                val title = if (limit == null) stringResource(R.string.remote_devices) else stringResource(R.string.account_devices, account.devices.toString(), limit.toString())
                JfText(title, Modifier.padding(top = 4.dp).semantics { heading() }, JfType.settingTitle)
                val devices = AccountModel.devices(pro).orEmpty()
                devices.forEachIndexed { i, device ->
                    if (i > 0) Divider()
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        DeviceText(device, Modifier.weight(1f))
                        if (device.thisDevice) {
                            JfText(stringResource(R.string.account_this_device), style = JfType.small, color = Jf.colors.accentText)
                        } else {
                            JfButton(stringResource(R.string.action_sign_out), { graph.sendQuietly(Command.SignOutAccountDevices(device.id)) }, kind = ButtonKind.Small, enabled = !busy)
                        }
                    }
                }
                Failure(error)
                if (devices.count { !it.thisDevice } > 1) JfButton(stringResource(R.string.account_sign_out_others), { graph.sendQuietly(Command.SignOutAccountDevices(null)) }, Modifier.fillMaxWidth(), enabled = !busy)
                JfButton(stringResource(R.string.account_change_password_ask), { go(PASSWORD) }, Modifier.fillMaxWidth())
                if (!pro.active && pro.codes) {
                    JfButton(stringResource(R.string.account_add_code), {
                        dismiss()
                        enterCode()
                    }, Modifier.fillMaxWidth())
                }
                JfButton(stringResource(R.string.account_delete_ask), { go(DELETING) }, Modifier.fillMaxWidth(), style = ButtonStyle.Danger)
            }
            PASSWORD -> ChangePassword(pro, error) { changed ->
                if (first == PASSWORD) dismiss() else go(DEVICES_OF_IT)
                if (changed != null) overlays.toast(changed)
            }
            else -> Form(stringResource(R.string.account_delete_title, account.name)) {
                var password by remember { mutableStateOf("") }
                fun send() {
                    if (password.isNotEmpty() && !busy) graph.sendQuietly(Command.DeleteAccount(password))
                }
                JfText(stringResource(R.string.account_delete_body), style = JfType.small, color = Jf.colors.ink90)
                PasswordField(password, {
                    password = it
                    if (pro.accountError != null) graph.send(Command.ForgetAccountError)
                }, stringResource(R.string.account_password), ContentType.Password, onGo = ::send)
                Failure(error)
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                    JfButton(stringResource(R.string.action_cancel), { go(DEVICES_OF_IT) })
                    JfButton(stringResource(R.string.account_delete), ::send, style = ButtonStyle.Danger, enabled = password.isNotEmpty() && !busy)
                }
            }
        }
    }
}

private const val DEVICES_OF_IT = 0
private const val PASSWORD = 1
private const val DELETING = 2

/** Change Password: [onDone] hears that it is changed, in the words to say, or null when the person went back. */
@Composable
private fun ChangePassword(pro: ProSnapshot, error: String?, onDone: (String?) -> Unit) {
    val graph = LocalGraph.current
    var current by remember { mutableStateOf("") }
    var new by remember { mutableStateOf("") }
    var sentAt by remember { mutableStateOf<Long?>(null) }
    val changed = stringResource(R.string.account_password_changed)
    val autofill = LocalAutofillManager.current
    LaunchedEffect(AccountForms.isDone(sentAt, pro)) {
        if (!AccountForms.isDone(sentAt, pro)) return@LaunchedEffect
        autofill?.commit()
        onDone(changed)
    }
    val busy = pro.accountTask == AccountTask.ChangingPassword
    val ready = current.isNotEmpty() && new.isNotEmpty() && !busy
    fun send() {
        if (!ready) return
        sentAt = pro.version
        graph.sendQuietly(Command.ChangeAccountPassword(current, new))
    }
    fun typed() {
        sentAt = null
        if (pro.accountError != null) graph.send(Command.ForgetAccountError)
    }
    Form(stringResource(R.string.account_change_password)) {
        PasswordField(current, { current = it; typed() }, stringResource(R.string.account_password_current), ContentType.Password)
        PasswordField(new, { new = it; typed() }, stringResource(R.string.account_password_new), ContentType.NewPassword, stringResource(R.string.account_password_rule), onGo = ::send)
        Failure(error)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
            JfButton(stringResource(R.string.action_cancel), { onDone(null) })
            JfButton(stringResource(R.string.account_change_password), ::send, style = ButtonStyle.Accent, enabled = ready)
        }
    }
}

/** The account in the Pro group: who is signed in, how its Pro stands, and what can be done with it. */
@Composable
internal fun AccountStatus(pro: ProSnapshot, codes: ProSheets) {
    val account = pro.account ?: return
    val graph = LocalGraph.current
    val sheets = rememberAccountSheets(codes)
    val inIt = AccountModel.isIn(pro)
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        JfText(accountLineText(AccountModel.line(account, System.currentTimeMillis(), ZoneId.systemDefault())), style = JfType.settingTitle)
        AccountModel.worksUntilMs(account)?.let { JfText(stringResource(R.string.account_works_until, mediumDate(it)), style = JfType.small, color = Jf.colors.ink70) }
        AccountModel.failedCheck(account)?.let { JfText(accountErrorWords(it, pro), style = JfType.small, color = Jf.colors.ink70) }
        if (account.temporaryPassword && inIt) JfText(stringResource(R.string.account_temporary), style = JfType.small, color = Jf.colors.ink90)
        WrapRow(Modifier.fillMaxWidth()) {
            if (account.temporaryPassword && inIt) JfButton(stringResource(R.string.account_change_password_ask), sheets::password, style = ButtonStyle.Accent)
            if (inIt) JfButton(stringResource(R.string.account_yours_ask), sheets::yours)
            if (AccountModel.canCheckAgain(pro)) {
                val checking = AccountModel.isChecking(pro)
                JfButton(stringResource(if (checking) R.string.pro_checking else R.string.pro_check_again), { graph.send(Command.CheckCode) }, enabled = !checking)
            }
            JfButton(stringResource(R.string.account_sign_out_ask), { sheets.signOut(account.name) }, style = ButtonStyle.Danger)
        }
    }
}

/** The account's line in the words every app uses. */
@Composable
internal fun accountLineText(line: AccountLine): String = when (line) {
    is AccountLine.On -> if (line.today) stringResource(R.string.account_on_today, line.name) else stringResource(R.string.account_on, line.name, mediumDate(line.checkedAtMs))
    is AccountLine.NoPro -> stringResource(R.string.account_no_pro, line.name)
    AccountLine.Checking -> stringResource(R.string.account_checking)
    is AccountLine.Unchecked -> stringResource(R.string.account_unchecked, mediumDate(line.untilMs))
    is AccountLine.Paused -> stringResource(
        when (line.problem) {
            CodeProblem.Offline -> R.string.account_paused_offline
            CodeProblem.Unavailable -> R.string.account_paused_unavailable
            CodeProblem.Invalid -> R.string.account_paused_invalid
        },
    )
    is AccountLine.Expired -> stringResource(R.string.account_expired, line.name, mediumDate(line.lastMs))
    is AccountLine.SignedOut -> stringResource(R.string.account_signed_out, line.name)
}

/** Why something with an account failed, in the words every app uses (docs/accounts.md). */
@Composable
internal fun accountErrorWords(error: AccountError, pro: ProSnapshot): String = when (error) {
    AccountError.Name -> stringResource(R.string.account_error_name)
    AccountError.Password -> stringResource(R.string.account_error_password)
    AccountError.Wrong -> stringResource(R.string.account_error_wrong)
    AccountError.Taken -> stringResource(R.string.account_error_taken)
    AccountError.Closed -> stringResource(R.string.account_error_closed)
    AccountError.CodeNeeded -> stringResource(R.string.account_error_code_needed)
    AccountError.CodeInvalid -> stringResource(R.string.account_error_code_invalid)
    AccountError.CodeTaken -> stringResource(R.string.account_error_code_taken)
    AccountError.Limit -> stringResource(R.string.account_limit, pro.accountDevices.orEmpty().size.toString())
    AccountError.Blocked -> stringResource(R.string.account_error_blocked)
    AccountError.TooManyTries -> AccountModel.waitMinutes(pro).toInt().let { pluralStringResource(R.plurals.account_error_tries, it, it) }
    AccountError.Full -> stringResource(R.string.account_error_full)
    AccountError.NoServer -> stringResource(R.string.account_error_no_server)
    AccountError.Offline -> stringResource(R.string.account_error_offline)
    AccountError.Unavailable -> stringResource(R.string.account_error_unavailable)
    AccountError.Invalid -> stringResource(R.string.account_error_invalid)
}
