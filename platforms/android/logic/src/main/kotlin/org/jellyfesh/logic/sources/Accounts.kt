package org.jellyfesh.logic.sources

import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.SourceAccount

/**
 * A source's accounts (docs/ui.md, "Sources, accounts and For You"; ADR-0029 §1): every signed-in
 * account, the active one checked; choosing another switches to it; Add Account… runs the
 * source's sign-in steps, after which the new account is active; Sign Out signs one out. Ids
 * (a1, a2…) are the core's and never shown: the names are.
 */
object Accounts {
    /** The accounts to list, in the order they were added; none while the core lists none. */
    fun of(plugin: PluginSummary): List<SourceAccount> = plugin.accounts

    /** Whether the source lists its accounts (else its one "Signed in as …" line and Sign Out). */
    fun listed(plugin: PluginSummary): Boolean = plugin.accounts.isNotEmpty()

    /** Choosing [account]: a switch, unless it is already the active one. */
    fun choose(plugin: PluginSummary, account: SourceAccount): Command? =
        if (account.active) null else Command.SwitchAccount(plugin.id, account.id)

    fun signOut(plugin: PluginSummary, account: SourceAccount): Command = Command.SignOutAccount(plugin.id, account.id)

    /** Add Account… needs a way to sign in. */
    fun canAdd(plugin: PluginSummary): Boolean = plugin.authMethods.isNotEmpty()
}
