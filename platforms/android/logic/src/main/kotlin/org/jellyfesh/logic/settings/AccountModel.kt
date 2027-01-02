package org.jellyfesh.logic.settings

import java.time.ZoneId
import org.jellyfesh.logic.core.AccountDevice
import org.jellyfesh.logic.core.AccountError
import org.jellyfesh.logic.core.AccountState
import org.jellyfesh.logic.core.AccountTask
import org.jellyfesh.logic.core.CodeProblem
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ProAccount
import org.jellyfesh.logic.core.ProSnapshot
import org.jellyfesh.logic.core.SignUp

/** The line for the account this device is signed in to (docs/accounts.md). */
sealed interface AccountLine {
    /** "Signed in as {name} · Pro is on · checked today", or "· checked {date}" when not [today]. */
    data class On(val name: String, val today: Boolean, val checkedAtMs: Long) : AccountLine

    /** "Signed in as {name}. This account has no Pro yet." */
    data class NoPro(val name: String) : AccountLine

    /** "Checking your account…" */
    data object Checking : AccountLine

    /** "Couldn't check your account; Pro stays on until {date}." */
    data class Unchecked(val untilMs: Long) : AccountLine

    /** "Pro is paused: …", saying why. */
    data class Paused(val problem: CodeProblem) : AccountLine

    /** "Signed in as {name}. Pro of this account ended on {date}.", the date of [lastMs], the last moment it worked. */
    data class Expired(val name: String, val lastMs: Long) : AccountLine

    /** "This device was signed out of {name}, so Pro is off. Sign in again to use it here." */
    data class SignedOut(val name: String) : AccountLine
}

/** The code's field of Make an Account. */
enum class AccountCode {
    /** No field: the code this device has goes along. */
    Kept,

    /** The server makes no account without one. */
    Needed,

    /** Anyone may make an account; with a code it has Pro at once. */
    Optional,
}

/**
 * Accounts for Jellyfesh Pro as the app shows them (ADR-0057, docs/accounts.md): the core signs in, keeps what there is to
 * keep and checks it; this only reads the Pro slice.
 */
object AccountModel {
    /** The line at [nowMs]: "today" is the calendar day in [zone]. */
    fun line(account: ProAccount, nowMs: Long, zone: ZoneId): AccountLine = when (account.state) {
        AccountState.On -> AccountLine.On(account.name, ProModel.sameDay(account.checkedAtMs, nowMs, zone), account.checkedAtMs)
        AccountState.NoPro -> AccountLine.NoPro(account.name)
        AccountState.Checking -> AccountLine.Checking
        AccountState.Unchecked -> AccountLine.Unchecked(account.untilMs ?: account.checkedAtMs)
        AccountState.Paused -> AccountLine.Paused(account.problem ?: CodeProblem.Offline)
        AccountState.Expired -> AccountLine.Expired(account.name, (account.expiresMs ?: (account.checkedAtMs + 1)) - 1)
        AccountState.SignedOut -> AccountLine.SignedOut(account.name)
    }

    /** "Pro of this account works until {date}.": the last moment it does, or null while that is not to be said. */
    fun worksUntilMs(account: ProAccount): Long? =
        account.expiresMs?.takeIf { account.state == AccountState.On || account.state == AccountState.Unchecked }?.minus(1)

    /** Why the last check failed where the line says something else: of an account without Pro, or whose Pro ended. */
    fun failedCheck(account: ProAccount): AccountError? = account.problem?.takeIf { account.state == AccountState.NoPro || account.state == AccountState.Expired }?.let {
        when (it) {
            CodeProblem.Offline -> AccountError.Offline
            CodeProblem.Unavailable -> AccountError.Unavailable
            CodeProblem.Invalid -> AccountError.Invalid
        }
    }

    /** This device is in an account now, whether that has Pro or not. */
    fun isIn(pro: ProSnapshot): Boolean = pro.account != null && pro.account.state != AccountState.SignedOut

    /** Sign In…: while Pro is not on and nobody is signed in, in builds with accounts. */
    fun offersSignIn(pro: ProSnapshot): Boolean = pro.accounts && !isIn(pro) && !pro.active

    /** Check Again asks about the account and the code. */
    fun canCheckAgain(pro: ProSnapshot): Boolean = pro.account?.let { it.state != AccountState.On && it.state != AccountState.SignedOut } == true

    fun isChecking(pro: ProSnapshot): Boolean = pro.account?.state == AccountState.Checking

    /** Make an Account… is there unless the server said that only the seller makes them. */
    fun makesAccounts(pro: ProSnapshot): Boolean = pro.signUp != SignUp.Closed

    fun code(pro: ProSnapshot): AccountCode = when {
        pro.code != null -> AccountCode.Kept
        pro.signUp == SignUp.WithCode -> AccountCode.Needed
        else -> AccountCode.Optional
    }

    /** "Try again in {count} minutes.": rounded up, and never none. */
    fun waitMinutes(pro: ProSnapshot): Long = (((pro.accountWaitMs ?: 0) + 59_999) / 60_000).coerceAtLeast(1)

    /** The account's devices, this one first and the others by when they were last used. */
    fun devices(pro: ProSnapshot): List<AccountDevice>? = pro.accountDevices?.sortedBy { !it.thisDevice }

    /** "Google Pixel 9 · Android 16": what is known of it; empty when nothing is. */
    fun deviceName(device: AccountDevice): String = listOf(device.model, device.os).map { it.trim() }.filter { it.isNotEmpty() }.joinToString(" · ")
}

/**
 * The sheet that signs in or makes an account: what was typed, which stays until the sheet closes, and which of its
 * forms is shown.
 *
 * @property insteadOf the device chosen to make room for this one, while that runs.
 */
data class AccountForm(
    val making: Boolean = false,
    val name: String = "",
    val password: String = "",
    val code: String = "",
    val insteadOf: String? = null,
) {
    /** Nothing of it that is typed ends up in a log. */
    override fun toString(): String = "AccountForm(making=$making, insteadOf=$insteadOf)"
}

/** What the sheet shows. */
enum class AccountStep {
    /** The two fields, or those for a new account. */
    Form,

    /** The account is on as many devices as it allows: one of them has to go. */
    Devices,

    /** Signed in: the sheet closes. */
    Done,
}

object AccountForms {
    fun step(form: AccountForm, pro: ProSnapshot): AccountStep = when {
        pro.accountTask == null && pro.accountError == null && AccountModel.isIn(pro) -> AccountStep.Done
        pro.accountDevices != null && (pro.accountError == AccountError.Limit || form.insteadOf != null && isBusy(pro)) -> AccountStep.Devices
        else -> AccountStep.Form
    }

    /** It waits for the server's answer: nothing more is sent, and its button says so. */
    fun isBusy(pro: ProSnapshot): Boolean = pro.accountTask == AccountTask.SigningIn || pro.accountTask == AccountTask.Making

    /** Whether the suggested button has something to send. What may be a name or a password is the core's to say. */
    fun isReady(form: AccountForm, pro: ProSnapshot): Boolean =
        !isBusy(pro) && form.name.isNotBlank() && form.password.isNotEmpty() &&
            !(form.making && AccountModel.code(pro) == AccountCode.Needed && form.code.isBlank())

    /** Sign In, or Make an Account. */
    fun send(form: AccountForm): Command =
        if (form.making) Command.MakeAccount(form.name, form.password, form.code.trim().ifEmpty { null }) else Command.SignInAccount(form.name, form.password)

    /** What was sent when the slice had the version [sentAt] is done, and nothing went wrong with it. */
    fun isDone(sentAt: Long?, pro: ProSnapshot): Boolean = sentAt != null && pro.version > sentAt && pro.accountTask == null && pro.accountError == null

    /**
     * Sign Out and Sign In Here. After Make an Account too: the account was made then, and only this device is not in it
     * yet, so it is signed in to and not made again.
     */
    fun instead(form: AccountForm, device: AccountDevice): Pair<AccountForm, Command> =
        form.copy(insteadOf = device.id) to Command.SignInAccount(form.name, form.password, device.id)
}
