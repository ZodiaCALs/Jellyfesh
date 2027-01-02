package org.jellyfesh.logic.settings

import java.time.ZoneId
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.AccountDevice
import org.jellyfesh.logic.core.AccountError
import org.jellyfesh.logic.core.AccountState
import org.jellyfesh.logic.core.AccountTask
import org.jellyfesh.logic.core.CodeProblem
import org.jellyfesh.logic.core.CodeState
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ProAccount
import org.jellyfesh.logic.core.ProCodeStatus
import org.jellyfesh.logic.core.ProSnapshot
import org.jellyfesh.logic.core.ProSource
import org.jellyfesh.logic.core.SignUp

class AccountModelTest {
    private val day = 86_400_000L
    private val now = 20_000 * day + 1_000
    private val zone = ZoneId.of("UTC")
    private val out = ProSnapshot.Inactive.copy(accounts = true)

    private fun account(state: AccountState, expires: Long? = null, until: Long? = null, problem: CodeProblem? = null) =
        ProAccount("yuki", state, now - 2 * day, until, problem, expires, 2, 3, fromCode = false, temporaryPassword = false)

    private fun signedIn(state: AccountState = AccountState.On) = out.copy(active = state == AccountState.On, source = if (state == AccountState.On) ProSource.Account("yuki") else ProSource.None, account = account(state))

    private fun device(id: String, here: Boolean = false) = AccountDevice(id, "android", "Android 16", "Google Pixel 9", "0.2.0", 0, 0, here)

    @Test
    fun everyStateHasItsLine() {
        fun line(account: ProAccount) = AccountModel.line(account, now, zone)
        assertEquals(AccountLine.On("yuki", false, now - 2 * day), line(account(AccountState.On)))
        assertEquals(AccountLine.On("yuki", true, now - 900), line(account(AccountState.On).copy(checkedAtMs = now - 900)))
        assertEquals(AccountLine.NoPro("yuki"), line(account(AccountState.NoPro)))
        assertEquals(AccountLine.Checking, line(account(AccountState.Checking)))
        assertEquals(AccountLine.Unchecked(now + day), line(account(AccountState.Unchecked, until = now + day)))
        assertEquals(AccountLine.Paused(CodeProblem.Invalid), line(account(AccountState.Paused, problem = CodeProblem.Invalid)))
        // The day of the last moment it worked.
        assertEquals(AccountLine.Expired("yuki", 20_000 * day - 1), line(account(AccountState.Expired, expires = 20_000 * day)))
        assertEquals(AccountLine.SignedOut("yuki"), line(account(AccountState.SignedOut)))
    }

    @Test
    fun theEndOfItsProIsSaidWhileItWorks() {
        for (state in AccountState.entries) {
            val until = AccountModel.worksUntilMs(account(state, expires = now + day))
            if (state == AccountState.On || state == AccountState.Unchecked) assertEquals(now + day - 1, until) else assertNull(until)
        }
        assertNull(AccountModel.worksUntilMs(account(AccountState.On)))
    }

    @Test
    fun aFailedCheckIsSaidWhereTheLineDoesNotSayIt() {
        assertEquals(AccountError.Offline, AccountModel.failedCheck(account(AccountState.NoPro, problem = CodeProblem.Offline)))
        assertEquals(AccountError.Invalid, AccountModel.failedCheck(account(AccountState.Expired, problem = CodeProblem.Invalid)))
        assertNull(AccountModel.failedCheck(account(AccountState.Paused, problem = CodeProblem.Offline)))
        assertNull(AccountModel.failedCheck(account(AccountState.NoPro)))
    }

    @Test
    fun whatIsOfferedFollowsTheAccount() {
        assertTrue(AccountModel.offersSignIn(out))
        assertFalse(AccountModel.offersSignIn(ProSnapshot.Inactive), "a store's build has none")
        assertFalse(AccountModel.offersSignIn(signedIn()))
        assertFalse(AccountModel.offersSignIn(signedIn(AccountState.NoPro)), "it is signed in")
        assertTrue(AccountModel.offersSignIn(signedIn(AccountState.SignedOut)))
        for (state in AccountState.entries) assertEquals(state != AccountState.On && state != AccountState.SignedOut, AccountModel.canCheckAgain(signedIn(state)), "$state")
        assertFalse(AccountModel.canCheckAgain(out))
        assertTrue(AccountModel.makesAccounts(out), "nobody said who makes them yet")
        assertTrue(AccountModel.makesAccounts(out.copy(signUp = SignUp.WithCode)) && AccountModel.makesAccounts(out.copy(signUp = SignUp.Open)))
        assertFalse(AccountModel.makesAccounts(out.copy(signUp = SignUp.Closed)))
    }

    @Test
    fun theCodesFieldIsTheServersChoiceUnlessOneIsKept() {
        assertEquals(AccountCode.Optional, AccountModel.code(out))
        assertEquals(AccountCode.Optional, AccountModel.code(out.copy(signUp = SignUp.Open)))
        assertEquals(AccountCode.Needed, AccountModel.code(out.copy(signUp = SignUp.WithCode)))
        val kept = ProCodeStatus("7KQ2M", CodeState.On, now, null, null, true)
        assertEquals(AccountCode.Kept, AccountModel.code(out.copy(signUp = SignUp.WithCode, code = kept)))
    }

    @Test
    fun theWaitIsRoundedUp() {
        fun minutes(ms: Long?) = AccountModel.waitMinutes(out.copy(accountWaitMs = ms))
        assertEquals(listOf(1L, 1L, 1L, 2L, 15L), listOf(null, 1L, 60_000L, 60_001L, 900_000L).map(::minutes))
    }

    @Test
    fun thisDeviceComesFirst() {
        val devices = AccountModel.devices(signedIn().copy(accountDevices = listOf(device("a"), device("b"), device("c", here = true))))
        assertEquals(listOf("c", "a", "b"), devices?.map { it.id })
        assertEquals("Google Pixel 9 · Android 16", AccountModel.deviceName(device("a")))
        assertEquals("Android 16", AccountModel.deviceName(device("a").copy(model = " ")))
    }

    @Test
    fun theSheetKeepsWhatWasTypedAndClosesOnceSignedIn() {
        val form = AccountForm(name = "yuki", password = "correct horse")
        assertEquals(AccountStep.Form, AccountForms.step(form, out))
        assertTrue(AccountForms.isReady(form, out))
        assertFalse(AccountForms.isReady(form.copy(name = " "), out) || AccountForms.isReady(form.copy(password = ""), out))
        assertEquals(Command.SignInAccount("yuki", "correct horse"), AccountForms.send(form))
        val running = out.copy(accountTask = AccountTask.SigningIn)
        assertTrue(AccountForms.isBusy(running))
        assertFalse(AccountForms.isReady(form, running))
        assertEquals(AccountStep.Form, AccountForms.step(form, out.copy(accountError = AccountError.Wrong)))
        // Signed in, but what follows still runs.
        assertEquals(AccountStep.Form, AccountForms.step(form, signedIn().copy(accountTask = AccountTask.SigningIn)))
        assertEquals(AccountStep.Done, AccountForms.step(form, signedIn()))
        assertEquals(AccountStep.Done, AccountForms.step(form, signedIn(AccountState.NoPro)))
        // One that was signed out before the sheet opened is not signed in yet.
        assertEquals(AccountStep.Form, AccountForms.step(form, signedIn(AccountState.SignedOut)))
    }

    @Test
    fun withTooManyDevicesOneMakesRoomInBothForms() {
        val full = out.copy(accountError = AccountError.Limit, accountDevices = listOf(device("a"), device("b")))
        for (making in listOf(false, true)) {
            val form = AccountForm(making, "yuki", "correct horse", "7KQ2M-00000-00000-00000")
            assertEquals(AccountStep.Devices, AccountForms.step(form, full))
            val (chosen, command) = AccountForms.instead(form, device("b"))
            // The account is there by then: it is signed in to, never made again.
            assertEquals(Command.SignInAccount("yuki", "correct horse", "b"), command)
            assertEquals(AccountStep.Devices, AccountForms.step(chosen, full.copy(accountError = null, accountTask = AccountTask.SigningIn)))
            assertEquals(AccountStep.Form, AccountForms.step(chosen, full.copy(accountError = AccountError.Offline)))
        }
    }

    @Test
    fun anAccountIsMadeWithTheCodeThatWasTyped() {
        val form = AccountForm(making = true, name = "yuki", password = "correct horse", code = " 7KQ2M-00000-00000-00000 ")
        assertEquals(Command.MakeAccount("yuki", "correct horse", "7KQ2M-00000-00000-00000"), AccountForms.send(form))
        assertEquals(Command.MakeAccount("yuki", "correct horse", null), AccountForms.send(form.copy(code = " ")))
        val needed = out.copy(signUp = SignUp.WithCode)
        assertFalse(AccountForms.isReady(form.copy(code = ""), needed))
        assertTrue(AccountForms.isReady(form.copy(code = ""), out.copy(signUp = SignUp.Open)) && AccountForms.isReady(form, needed))
    }

    @Test
    fun aChangedPasswordIsDoneOnceTheSliceSaysSo() {
        val account = signedIn().copy(version = 7)
        assertFalse(AccountForms.isDone(null, account))
        assertFalse(AccountForms.isDone(7, account), "nothing has begun")
        assertFalse(AccountForms.isDone(7, account.copy(version = 8, accountTask = AccountTask.ChangingPassword)))
        assertFalse(AccountForms.isDone(7, account.copy(version = 9, accountError = AccountError.Wrong)))
        assertTrue(AccountForms.isDone(7, account.copy(version = 9)))
    }

    @Test
    fun whatIsTypedIsInNoText() {
        val form = AccountForm(name = "yuki", password = "correct horse", code = "7KQ2M")
        assertFalse("horse" in form.toString() || "7KQ2M" in form.toString())
        assertFalse("horse" in AccountForms.send(form).toString())
    }
}
