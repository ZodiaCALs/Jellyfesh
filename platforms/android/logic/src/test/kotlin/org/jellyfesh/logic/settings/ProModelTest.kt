package org.jellyfesh.logic.settings

import java.time.ZoneId
import java.time.ZoneOffset
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.AiLyricsSnapshot
import org.jellyfesh.logic.core.AudioConsent
import org.jellyfesh.logic.core.CodeError
import org.jellyfesh.logic.core.CodeProblem
import org.jellyfesh.logic.core.CodeState
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.LookSnapshot
import org.jellyfesh.logic.core.PluginBadge
import org.jellyfesh.logic.core.PluginKind
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.ProCodeStatus
import org.jellyfesh.logic.core.ProSnapshot
import org.jellyfesh.logic.core.ProSource
import org.jellyfesh.logic.core.Store

class ProModelTest {
    private val inactive = ProSnapshot.Inactive.copy(version = 3)
    private val googlePlay = inactive.copy(stores = listOf(Store.GooglePlay), codes = false)

    /** 2026-12-08T00:00:00Z. */
    private val day = 1_796_688_000_000L
    private val utc: ZoneId = ZoneOffset.UTC

    private fun withCode(state: CodeState, problem: CodeProblem? = null): ProSnapshot {
        val active = state == CodeState.On || state == CodeState.Unchecked
        return inactive.copy(
            active = active,
            source = if (active) ProSource.Code("ABCDE") else ProSource.None,
            code = ProCodeStatus("ABCDE", state, day, if (state == CodeState.Unchecked) day + 14 * 86_400_000L else null, problem, true),
        )
    }

    @Test
    fun theProGroupSaysWhereProComesFromAndWhatTheChecksSaid() {
        val morning = day + 10 * 3_600_000L
        assertEquals(ProLine.Offer, ProModel.line(inactive, morning, utc))
        assertEquals(ProLine.Preview, ProModel.line(withCode(CodeState.On).copy(source = ProSource.Preview, preview = true), morning, utc))
        assertEquals(ProLine.Purchased, ProModel.line(inactive.copy(active = true, source = ProSource.Purchased(Store.GooglePlay)), morning, utc))
        assertEquals(ProLine.On("ABCDE", today = true, checkedAtMs = day), ProModel.line(withCode(CodeState.On), morning, utc))
        assertEquals(ProLine.On("ABCDE", today = false, checkedAtMs = day), ProModel.line(withCode(CodeState.On), morning + 86_400_000L, utc))
        assertEquals(ProLine.Checking, ProModel.line(withCode(CodeState.Checking), morning, utc))
        assertEquals(ProLine.Unchecked(day + 14 * 86_400_000L), ProModel.line(withCode(CodeState.Unchecked, CodeProblem.Offline), morning, utc))
        assertEquals(ProLine.Paused(CodeProblem.Invalid), ProModel.line(withCode(CodeState.Paused, CodeProblem.Invalid), morning, utc))
        assertEquals(ProLine.Removed, ProModel.line(withCode(CodeState.Removed), morning, utc))
    }

    @Test
    fun theProServersLinesFollowTheSlice() {
        val morning = day + 10 * 3_600_000L
        val expires = day + 30 * 86_400_000L
        val signedIn = withCode(CodeState.On).let { it.copy(signsIn = true, code = it.code!!.copy(signedIn = true, expiresMs = expires)) }
        assertEquals(ProLine.On("ABCDE", today = true, checkedAtMs = day, signedIn = true), ProModel.line(signedIn, morning, utc))
        assertEquals(expires - 1, ProModel.expiryLastMs(signedIn), "the last moment it works")
        assertEquals(ProSent.Server, ProModel.sent(signedIn))
        assertEquals(ProSent.List, ProModel.sent(withCode(CodeState.On)))
        assertNull(ProModel.sent(googlePlay), "store builds take no codes and send nothing")
        assertNull(ProModel.sent(inactive.copy(preview = true, source = ProSource.Preview)))
        assertNull(ProModel.expiryLastMs(withCode(CodeState.On)))
        // Expired: its own line, Check Again (an extension brings it back), Enter Code….
        val expired = withCode(CodeState.Expired).let { it.copy(code = it.code!!.copy(expiresMs = expires)) }
        assertEquals(ProLine.Expired(expires - 1), ProModel.line(expired, morning, utc))
        assertNull(ProModel.expiryLastMs(expired))
        assertTrue(ProModel.canCheckAgain(expired) && ProModel.takesCodes(expired) && ProModel.canRemoveCode(expired))
        // Signed out by the owner: nothing to check; Enter Code… signs it back in.
        val out = withCode(CodeState.SignedOut)
        assertEquals(ProLine.SignedOut, ProModel.line(out, morning, utc))
        assertFalse(ProModel.canCheckAgain(out))
        assertTrue(ProModel.takesCodes(out) && ProModel.canRemoveCode(out))
        // A full code is refused with the count the slice gives.
        val sent = CodeEntries.send(inactive, "7K3QF-9XH2M-R4TWZ-0CBND")!!.first
        val refused = inactive.copy(version = 4, codeError = CodeError.Limit, devicesInUse = 3)
        assertEquals(CodeAnswer.Refused(CodeError.Limit), CodeEntries.answer(sent, refused))
        assertEquals(3L, refused.devicesInUse)
    }

    @Test
    fun theDeviceIsItsSystemAndModelNeverItsName() {
        assertEquals("Android 15", ProDevice.os("15"))
        assertEquals("Google Pixel 9", ProDevice.model("Google", "Pixel 9"))
        assertEquals("samsung SM-S921B", ProDevice.model("samsung", "SM-S921B"))
        assertEquals("OnePlus 12", ProDevice.model("OnePlus", "OnePlus 12"))
        assertEquals("Fairphone", ProDevice.model("Fairphone", ""))
    }

    @Test
    fun todayIsTheDevicesCalendarDay() {
        // 01:00 UTC on the 8th is still the 7th in Los Angeles.
        assertTrue(ProModel.sameDay(day + 3_600_000L, day + 10 * 3_600_000L, utc))
        assertFalse(ProModel.sameDay(day + 3_600_000L, day + 10 * 3_600_000L, ZoneId.of("America/Los_Angeles")))
    }

    @Test
    fun storeBuildsSellThroughTheStoreAndGooglePlayTakesNoCodes() {
        // Google Play: Buy and Restore Purchases, no Enter Code….
        assertTrue(ProModel.sellsIn(googlePlay, Store.GooglePlay))
        assertFalse(ProModel.takesCodes(googlePlay))
        // The direct download: codes only.
        assertFalse(ProModel.sellsIn(inactive, null))
        assertFalse(ProModel.sellsIn(inactive, Store.GooglePlay))
        assertTrue(ProModel.takesCodes(inactive))
        // Nothing to buy or enter once Pro is on.
        val on = googlePlay.copy(active = true, source = ProSource.Purchased(Store.GooglePlay))
        assertFalse(ProModel.sellsIn(on, Store.GooglePlay))
        assertFalse(ProModel.takesCodes(on.copy(codes = true)))
        assertTrue(ProModel.allows(on))
        assertFalse(ProModel.allows(googlePlay))
    }

    @Test
    fun aKeptCodeCanBeRemovedAndCheckedAgainWhenItsCheckFailed() {
        assertFalse(ProModel.canRemoveCode(inactive))
        assertTrue(ProModel.canRemoveCode(withCode(CodeState.On)))
        assertFalse(ProModel.canCheckAgain(withCode(CodeState.On)))
        assertTrue(ProModel.canCheckAgain(withCode(CodeState.Unchecked, CodeProblem.Offline)))
        assertTrue(ProModel.canCheckAgain(withCode(CodeState.Paused, CodeProblem.Unavailable)))
        assertTrue(ProModel.isChecking(withCode(CodeState.Checking)))
        assertFalse(ProModel.canCheckAgain(withCode(CodeState.Removed)))
        assertTrue(ProModel.takesCodes(withCode(CodeState.Removed)))
        // A purchase or Preview says so: the code is not checked from here.
        assertFalse(ProModel.canCheckAgain(withCode(CodeState.Paused).copy(active = true, source = ProSource.Purchased(Store.GooglePlay))))
        assertFalse(ProModel.canRemoveCode(withCode(CodeState.On).copy(codes = false)))
    }

    @Test
    fun aCodeIsSentAsTypedAndTheSliceAfterTheListAnswersIt() {
        assertNull(CodeEntries.send(inactive, "   "))
        val (entry, command) = CodeEntries.send(inactive, "  abcde-fghjk-mnpqr-stvwx ")!!
        assertEquals(Command.EnterCode("abcde-fghjk-mnpqr-stvwx"), command)
        val sent = CodeEntries.sent(entry, 41)
        assertEquals(CodeAnswer.Idle, CodeEntries.answer(CodeEntry(), inactive))
        assertEquals(CodeAnswer.Waiting, CodeEntries.answer(sent, inactive))
        // The core reads the list first.
        assertEquals(CodeAnswer.Waiting, CodeEntries.answer(sent, inactive.copy(version = 4, entering = true)))
        assertEquals(CodeAnswer.Accepted, CodeEntries.answer(sent, withCode(CodeState.On).copy(version = 5)))
        assertEquals(
            CodeAnswer.Refused(CodeError.NotListed),
            CodeEntries.answer(sent, inactive.copy(version = 5, codeError = CodeError.NotListed)),
        )
        // A newer slice that says nothing about the code: still waiting.
        assertEquals(CodeAnswer.Waiting, CodeEntries.answer(sent, inactive.copy(version = 5)))
        // Joined to the account this device is in: the code is kept nowhere, and the account gives Pro.
        assertEquals(CodeAnswer.Accepted, CodeEntries.answer(sent, inactive.copy(version = 5, active = true, source = ProSource.Account("yuki"))))
    }

    @Test
    fun aFailedCommandIsTheCodesOnlyWhenItIsItsCommand() {
        val sent = CodeEntries.sent(CodeEntries.send(inactive, "ABCDE-FGHJK-MNPQR-STVWX")!!.first, 41)
        assertEquals(sent, CodeEntries.failed(sent, 40, "not yet"))
        val failed = CodeEntries.failed(sent, 41, "Codes are not taken in this build.")
        assertEquals(CodeAnswer.Failed("Codes are not taken in this build."), CodeEntries.answer(failed, inactive))
        // A refusal the slice words wins over the command's message.
        assertEquals(
            CodeAnswer.Refused(CodeError.Malformed),
            CodeEntries.answer(failed, inactive.copy(version = 4, codeError = CodeError.Malformed)),
        )
    }
}

class ExtensionsTest {
    private fun plugin(id: String, capabilities: List<String>, kind: PluginKind = PluginKind.Extension, requiresPro: Boolean = true) = PluginSummary(
        id = id,
        name = id,
        version = "0.0.7",
        author = "Jellyfesh",
        badge = PluginBadge.Official,
        vendorPlayback = false,
        capabilities = capabilities,
        authMethods = emptyList(),
        enabled = true,
        account = null,
        settingsSchemaJson = "{}",
        settingsJson = "{}",
        icon = null,
        kind = kind,
        requiresPro = requiresPro,
    )

    private val subsonic = plugin("org.jellyfesh.subsonic", listOf("auth", "search", "browse"), PluginKind.Source, requiresPro = false)
    private val aiLyrics = plugin("org.jellyfesh.ai-lyrics", listOf("auth", "make_lyrics"))
    private val customize = plugin("org.jellyfesh.customize", listOf("appearance"))
    private val plugins = listOf(subsonic, aiLyrics, customize)

    @Test
    fun extensionsAreThePluginsThatOfferNoMusic() {
        assertEquals(listOf(aiLyrics, customize), Extensions.list(plugins))
        assertTrue(Extensions.makesLyrics(aiLyrics))
        assertTrue(Extensions.changesTheLook(customize))
        assertFalse(Extensions.changesTheLook(aiLyrics))
    }

    @Test
    fun customizeAndAiLyricsAreTheSlicesOrTheFirstInstalled() {
        assertEquals(customize, Extensions.customize(plugins, LookSnapshot.Default))
        val other = plugin("org.example.look", listOf("appearance"))
        assertEquals(other, Extensions.customize(plugins + other, LookSnapshot.Default.copy(plugin = "org.example.look")))
        assertNull(Extensions.customize(listOf(subsonic), LookSnapshot.Default))
        assertEquals(aiLyrics, Extensions.aiLyrics(plugins, AiLyricsSnapshot.Empty))
        assertEquals(aiLyrics, Extensions.aiLyrics(plugins, AiLyricsSnapshot.Empty.copy(plugin = "org.jellyfesh.ai-lyrics")))
    }

    @Test
    fun theProBadgeShowsWhileProIsInactive() {
        assertTrue(Extensions.showsProBadge(customize, ProSnapshot.Inactive))
        assertFalse(Extensions.showsProBadge(customize, ProSnapshot.Inactive.copy(active = true, source = ProSource.Preview)))
        assertFalse(Extensions.showsProBadge(subsonic, ProSnapshot.Inactive))
    }

    @Test
    fun sendingAudioListsThisPluginsOrigins() {
        val ai = AiLyricsSnapshot.Empty.copy(
            consents = listOf(AudioConsent("org.jellyfesh.ai-lyrics", "https://api.openai.com"), AudioConsent("org.example.other", "https://x.example")),
        )
        assertEquals(listOf("https://api.openai.com"), Extensions.consents(ai, "org.jellyfesh.ai-lyrics").map { it.origin })
    }
}
