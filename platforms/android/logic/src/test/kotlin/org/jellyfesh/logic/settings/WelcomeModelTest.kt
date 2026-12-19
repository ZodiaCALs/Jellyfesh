package org.jellyfesh.logic.settings

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ProSnapshot
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.Store
import org.jellyfesh.logic.settings.WelcomeModel.CodeCheck
import org.jellyfesh.logic.settings.WelcomeModel.ProLine
import org.jellyfesh.logic.state.CoreState

class WelcomeModelTest {
    private val direct = ProSnapshot.Inactive.copy(version = 2)

    @Test
    fun theGuideOpensOnceTheCoresSettingsAreInUntilItIsSeen() {
        assertFalse(WelcomeModel.due(CoreState()), "not before the core's settings arrive")
        assertTrue(WelcomeModel.due(CoreState(ready = true)))
        assertFalse(WelcomeModel.due(CoreState(ready = true, settings = Settings(welcomeSeen = true))))
    }

    @Test
    fun proIsUnlockedAsTheBuildAllows() {
        assertEquals(listOf(ProLine.Code, ProLine.StoreCopies), WelcomeModel.proLines(direct))
        val googlePlay = direct.copy(stores = listOf(Store.GooglePlay), codes = false)
        assertEquals(listOf(ProLine.Store), WelcomeModel.proLines(googlePlay))
        val microsoftStore = direct.copy(stores = listOf(Store.MicrosoftStore))
        assertEquals(listOf(ProLine.Code, ProLine.Store), WelcomeModel.proLines(microsoftStore))
        assertEquals(listOf(ProLine.Preview), WelcomeModel.proLines(direct.copy(preview = true)))
    }

    @Test
    fun thePrivacySentenceSaysWhatACodeSendsInThisBuild() {
        assertEquals(CodeCheck.List, WelcomeModel.codeCheck(direct), "no Pro server: the public list")
        assertEquals(CodeCheck.Server, WelcomeModel.codeCheck(direct.copy(signsIn = true)), "made with a Pro server")
    }

    @Test
    fun closingTheGuideSendsItSeenOnce() {
        val settings = Settings(showTranslation = false)
        val sent = WelcomeModel.closed(settings)
        assertEquals(Command.SetSettings(settings.copy(welcomeSeen = true)), sent)
        assertNull(WelcomeModel.closed(settings.copy(welcomeSeen = true)), "already seen: nothing to send")
    }
}
