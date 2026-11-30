package org.jellyfesh.logic.sources

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.AuthMethod
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.PluginBadge
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.SourceAccount

/** Several accounts per source (docs/ui.md, "Sources, accounts and For You"; ADR-0029 §1). */
class AccountsTest {
    private fun source(accounts: List<SourceAccount>, methods: List<AuthMethod> = listOf(AuthMethod.Qr)) = PluginSummary(
        "org.example.music", "Example", "1.0.0", "someone", PluginBadge.Official, false, emptyList(), methods, true,
        accounts.firstOrNull { it.active }?.name, false, "{}", "{}", null, accounts = accounts,
    )

    private val first = SourceAccount("a1", "Ann", active = true)
    private val second = SourceAccount("a2", "Bo", active = false)

    @Test
    fun choosingAnotherAccountSwitchesToItAndTheActiveOneStays() {
        val plugin = source(listOf(first, second))
        assertTrue(Accounts.listed(plugin))
        assertEquals(listOf("Ann", "Bo"), Accounts.of(plugin).map { it.name })
        assertEquals(Command.SwitchAccount("org.example.music", "a2"), Accounts.choose(plugin, second))
        assertNull(Accounts.choose(plugin, first))
    }

    @Test
    fun signOutAndAddAccountGoToTheCore() {
        val plugin = source(listOf(first, second))
        assertEquals(Command.SignOutAccount("org.example.music", "a1"), Accounts.signOut(plugin, first))
        assertTrue(Accounts.canAdd(plugin))
        assertFalse(Accounts.canAdd(source(listOf(first), methods = emptyList())))
        // Add Account… runs the sign-in steps, begun with AddAccount.
        val (session, command) = AuthFlow.addAccount("org.example.music", AuthMethod.Qr)
        assertEquals("org.example.music", session.plugin)
        assertEquals(Command.AddAccount("org.example.music", AuthMethod.Qr), command)
    }

    @Test
    fun aSourceWithoutListedAccountsKeepsItsOneLine() {
        assertFalse(Accounts.listed(source(emptyList())))
    }
}
