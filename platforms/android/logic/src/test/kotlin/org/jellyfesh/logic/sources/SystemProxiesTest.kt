package org.jellyfesh.logic.sources

import java.net.InetSocketAddress
import java.net.Proxy
import kotlin.test.Test
import kotlin.test.assertEquals

class SystemProxiesTest {
    private fun at(type: Proxy.Type, host: String, port: Int) = Proxy(type, InetSocketAddress.createUnresolved(host, port))

    @Test
    fun theAnswerKeepsTheSystemsOrder() {
        val asked = mutableListOf<String>()
        val answer = SystemProxies.answer("https://music.example:443/") { url ->
            asked += url
            listOf(at(Proxy.Type.HTTP, "proxy.example", 8080), at(Proxy.Type.SOCKS, "127.0.0.1", 1080), Proxy.NO_PROXY)
        }
        assertEquals(listOf("https://music.example:443/"), asked)
        assertEquals(listOf("http://proxy.example:8080", "socks5://127.0.0.1:1080", "direct://"), answer)
    }

    @Test
    fun anAddressOfNumbersAndColonsStandsInBrackets() {
        assertEquals(listOf("http://[fd00::1]:3128"), SystemProxies.answer("https://a.example/") { listOf(at(Proxy.Type.HTTP, "fd00::1", 3128)) })
    }

    @Test
    fun whatCannotBeSaidIsNoProxy() {
        assertEquals(emptyList(), SystemProxies.answer("not an address") { error("bad") })
        assertEquals(emptyList(), SystemProxies.answer("https://a.example/") { null })
    }
}
