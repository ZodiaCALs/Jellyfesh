package org.jellyfesh.logic.sources

import java.net.InetSocketAddress
import java.net.Proxy

/** What the platform's proxies for an address are to the core (docs/proxy.md): addresses in the order to try them. */
object SystemProxies {
    /** No proxy: the address is reached directly. */
    const val DIRECT = "direct://"

    /** What [select] says for [url]; nothing, which is none too, when it cannot say. */
    fun answer(url: String, select: (String) -> List<Proxy>?): List<String> = runCatching { select(url) }.getOrNull().orEmpty().mapNotNull(::address)

    /** A proxy's address as the core reads it; null for one without a server to name. */
    private fun address(proxy: Proxy): String? {
        val scheme = when (proxy.type()) {
            Proxy.Type.DIRECT, null -> return DIRECT
            Proxy.Type.HTTP -> "http"
            Proxy.Type.SOCKS -> "socks5"
        }
        val server = proxy.address() as? InetSocketAddress ?: return null
        // The name as the system has it: nothing looks it up for this.
        val host = server.hostString?.takeIf { it.isNotBlank() } ?: return null
        return "$scheme://${if (':' in host && !host.startsWith('[')) "[$host]" else host}:${server.port}"
    }
}
