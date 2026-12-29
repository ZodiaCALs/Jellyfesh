package org.jellyfesh.logic.settings

import java.time.ZoneOffset
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.CodeError
import org.jellyfesh.logic.core.CodeProblem
import org.jellyfesh.logic.core.CodeState
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ProCodeStatus
import org.jellyfesh.logic.core.ProSignIn
import org.jellyfesh.logic.core.ProSnapshot
import org.jellyfesh.logic.core.ProSource
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.settings.SignInDeviceModel.Step
import org.jellyfesh.logic.state.CoreState

/** Sign In This Device (docs/sign-in-this-device.md; ADR-0054). */
class SignInDeviceModelTest {
    private val until = 1_797_897_600_000L
    private val first = ProSignIn(until, needed = false, prompt = true, signingIn = false, error = null, devicesInUse = null, codeNeeded = false)
    private val on = ProSnapshot.Inactive.copy(
        version = 7, active = true, source = ProSource.Code("ABCDE"),
        code = ProCodeStatus("ABCDE", CodeState.On, 1_796_688_000_000L, null, null, true), signIn = first,
    )
    private val paused = on.copy(
        active = false, source = ProSource.None,
        code = on.code!!.copy(state = CodeState.Paused, problem = CodeProblem.Offline), signIn = first.copy(needed = true),
    )
    private val seen = Settings(welcomeSeen = true, pluginGuideSeen = true)

    @Test
    fun itOpensByItselfOnceAfterTheGuides() {
        assertTrue(SignInDeviceModel.due(CoreState(ready = true, settings = seen, pro = on)))
        assertTrue(SignInDeviceModel.due(CoreState(ready = true, settings = seen, pro = paused)))
        assertFalse(SignInDeviceModel.due(CoreState(ready = true, settings = seen.copy(pluginGuideSeen = false), pro = on)), "the plugin guide first")
        assertFalse(SignInDeviceModel.due(CoreState(ready = true, pro = on)), "the welcome guide first")
        assertFalse(SignInDeviceModel.due(CoreState(settings = seen, pro = on)), "not before the core's settings")
        // Seen, or nothing to offer.
        assertFalse(SignInDeviceModel.due(CoreState(ready = true, settings = seen, pro = on.copy(signIn = first.copy(prompt = false)))))
        assertFalse(SignInDeviceModel.due(CoreState(ready = true, settings = seen, pro = on.copy(signIn = null))))
    }

    @Test
    fun closedItWaitsForTheCoresWordInsteadOfOpeningAgain() {
        val state = CoreState(ready = true, settings = seen, pro = on)
        assertFalse(SignInDeviceModel.due(state, closedAt = 7))
        // A code entered later that signs devices in is a new offer.
        assertTrue(SignInDeviceModel.due(state.copy(pro = paused.copy(version = 9)), closedAt = 7))
    }

    @Test
    fun theDialogStaysForARunAndAFailureAndGoesOnceThereIsNothingToOffer() {
        assertEquals(Step.Show, SignInDeviceModel.step(on, asked = false))
        assertEquals(Step.Show, SignInDeviceModel.step(on.copy(signIn = first.copy(signingIn = true)), asked = true))
        assertEquals(Step.Show, SignInDeviceModel.step(on.copy(signIn = first.copy(error = CodeError.Limit, devicesInUse = 3)), asked = true))
        assertEquals(Step.Close, SignInDeviceModel.step(on.copy(signIn = null), asked = true))
        // The code is not in the keystore any more: Enter Code, once the person asked to sign in.
        val gone = on.copy(signIn = first.copy(codeNeeded = true))
        assertEquals(Step.Show, SignInDeviceModel.step(gone, asked = false))
        assertEquals(Step.EnterCode, SignInDeviceModel.step(gone, asked = true))
        assertNull(SignInDeviceModel.press(gone.signIn!!))
        assertNull(SignInDeviceModel.press(first.copy(signingIn = true)))
        assertEquals(Command.SignInDevice, SignInDeviceModel.press(first))
    }

    @Test
    fun settingsSayUntilWhenProStaysOnAndWhatItWaitsFor() {
        assertEquals(until, SignInDeviceModel.byMs(on))
        assertEquals(ProLine.On("ABCDE", today = true, checkedAtMs = 1_796_688_000_000L), ProModel.line(on, 1_796_688_000_000L, ZoneOffset.UTC))
        // Paused for it: that line, whatever the check's problem was, and no Check Again, which changes nothing.
        assertNull(SignInDeviceModel.byMs(paused))
        assertEquals(ProLine.SignInNeeded, ProModel.line(paused, 1_796_688_000_000L, ZoneOffset.UTC))
        assertFalse(ProModel.canCheckAgain(paused))
        assertTrue(ProModel.canCheckAgain(paused.copy(signIn = null)))
        // The code can still be entered again, or removed.
        assertTrue(ProModel.takesCodes(paused) && ProModel.canRemoveCode(paused))
    }
}
