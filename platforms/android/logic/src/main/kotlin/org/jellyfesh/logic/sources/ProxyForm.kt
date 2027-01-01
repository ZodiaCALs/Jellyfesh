package org.jellyfesh.logic.sources

import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ProxyMode
import org.jellyfesh.logic.core.ProxySettings
import org.jellyfesh.logic.core.Settings

/**
 * Settings › Sources › Proxy (docs/proxy.md) while it is being filled in. What is typed stays here until the person
 * leaves a field, and what the core makes of it comes back: an address as it is meant, a name and a password that
 * were written in it where they belong. The password is never shown: a kept one fills its field with [KEPT].
 */
data class ProxyForm(val address: String, val name: String, /** What was typed; null leaves the kept one. */ val password: String? = null, private val kept: Boolean = false) {
    /** What the password's field holds. */
    val shownPassword: String get() = password ?: if (kept) KEPT else ""

    /** The password's field now has [text]. Any change of a kept password, which nobody can read, is a new one. */
    fun typePassword(text: String): ProxyForm = when {
        text == shownPassword -> this
        password != null || !kept -> copy(password = text)
        // Something typed before, in or after the dots, or dots taken away.
        else -> copy(password = text.filter { it != DOT })
    }

    /** What leaving a field sends: the address and the name first, as the password counts for them. */
    fun commands(settings: Settings): List<Command> {
        val proxy = settings.proxy.copy(address = address, name = name)
        return listOfNotNull(
            Command.SetSettings(settings.copy(proxy = proxy)).takeIf { proxy != settings.proxy },
            password?.let(Command::SetProxyPassword),
        )
    }

    /** The form once those were sent. */
    fun sent(): ProxyForm = copy(password = null, kept = if (password == null) kept else password.isNotEmpty())

    /** What is wrong with the address as it stands, by the core's rule [ok]; a blank one counts as System and is not wrong. */
    fun wrongAddress(ok: (String) -> Boolean): Boolean = address.isNotBlank() && !ok(address)

    companion object {
        private const val DOT = '•'

        /** A password that is kept, as its field shows it. */
        val KEPT = DOT.toString().repeat(8)

        fun of(proxy: ProxySettings) = ProxyForm(proxy.address, proxy.name, kept = proxy.hasPassword)

        /** The setting with another [mode]. */
        fun choose(settings: Settings, mode: ProxyMode): Command? =
            if (mode == settings.proxy.mode) null else Command.SetSettings(settings.copy(proxy = settings.proxy.copy(mode = mode)))
    }
}
