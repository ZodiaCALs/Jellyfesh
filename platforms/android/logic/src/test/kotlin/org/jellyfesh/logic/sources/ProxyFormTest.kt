package org.jellyfesh.logic.sources

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ProxyMode
import org.jellyfesh.logic.core.ProxySettings
import org.jellyfesh.logic.core.Settings

class ProxyFormTest {
    private val custom = ProxySettings(ProxyMode.Custom, "http://127.0.0.1:7890", "ada", hasPassword = true)
    private val settings = Settings(proxy = custom)

    @Test
    fun leavingAFieldSendsWhatChangedAndThePasswordAfterIt() {
        val form = ProxyForm.of(custom)
        assertEquals(emptyList(), form.commands(settings))
        val typed = form.copy(address = "socks5://127.0.0.1:1080").typePassword("")
        assertEquals(
            listOf(Command.SetSettings(settings.copy(proxy = custom.copy(address = "socks5://127.0.0.1:1080"))), Command.SetProxyPassword("")),
            typed.commands(settings),
        )
        assertEquals(listOf(Command.SetProxyPassword("word")), form.typePassword("word").commands(settings))
    }

    @Test
    fun aKeptPasswordFillsItsFieldAndIsNeverShown() {
        val form = ProxyForm.of(custom)
        assertEquals(ProxyForm.KEPT, form.shownPassword)
        assertEquals(form, form.typePassword(ProxyForm.KEPT))
        // Typed after the dots, and a dot taken away.
        assertEquals("w", form.typePassword(ProxyForm.KEPT + "w").password)
        assertEquals("", form.typePassword(ProxyForm.KEPT.dropLast(1)).password)
        // From then on the field is the person's own.
        assertEquals("wo", form.typePassword(ProxyForm.KEPT + "w").typePassword("wo").shownPassword)
        assertEquals(ProxyForm.KEPT, form.typePassword("word").sent().shownPassword)
        assertEquals("", form.typePassword("").sent().shownPassword)
        assertEquals("", ProxyForm.of(ProxySettings()).shownPassword)
    }

    @Test
    fun onlyAnAddressThatIsThereCanBeWrong() {
        val ok = { address: String -> address.startsWith("http://") }
        assertFalse(ProxyForm("", "").wrongAddress(ok))
        assertFalse(ProxyForm("  ", "").wrongAddress(ok))
        assertFalse(ProxyForm("http://a:1", "").wrongAddress(ok))
        assertTrue(ProxyForm("ftp://a", "").wrongAddress(ok))
    }

    @Test
    fun theChoiceGoesAtOnce() {
        assertNull(ProxyForm.choose(settings, ProxyMode.Custom))
        assertEquals(Command.SetSettings(settings.copy(proxy = custom.copy(mode = ProxyMode.None))), ProxyForm.choose(settings, ProxyMode.None))
    }
}
