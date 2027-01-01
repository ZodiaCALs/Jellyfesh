package org.jellyfesh.android.system

import java.net.ProxySelector
import java.net.URI
import org.jellyfesh.logic.sources.SystemProxies

/**
 * The proxies Android has for an address (docs/proxy.md): those of the network the phone is on, set by hand or by a
 * script, which Android runs in a process of its own. The core asks from its own threads, several at once, and
 * waits; nothing here waits for the main thread.
 */
object PhoneProxies {
    fun proxiesFor(url: String): List<String> = SystemProxies.answer(url) { ProxySelector.getDefault()?.select(URI(it)) }
}
