package org.jellyfesh.android

import android.net.ConnectivityManager
import android.net.Network
import android.os.Build
import android.util.Log
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.net.URL
import java.util.concurrent.SynchronousQueue
import java.util.concurrent.TimeUnit
import javax.net.ssl.HttpsURLConnection
import org.jellyfesh.android.system.PhoneProxies
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.TextModelStatus
import org.jellyfesh.logic.core.UpdateSnapshot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * What only Android itself can show: the app with its real core on a real system, in the app's own process. CI runs
 * it on an emulator (scripts/device-test.sh); it also runs on a phone that is plugged in, with
 * `./gradlew -Pjellyfesh.distribution=direct :app:connectedDebugAndroidTest`.
 */
@RunWith(AndroidJUnit4::class)
class DeviceTest {
    private val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as JellyfeshApp

    private val graph: AppGraph by lazy {
        app.graph.also { await("the core has started") { it.startup.value !is CoreStartup.Starting } }.also {
            assertEquals(CoreStartup.Ready, it.startup.value)
        }
    }

    /**
     * Sources, covers, downloads, updates and Jellyfesh Pro all go out over https, which needs the certificates the
     * system trusts: the core reads Android's own (core/jf-net, certificates.rs). Two servers, each with a
     * certificate of its own, and the second leads on to a third. The model is the one for texts: an emulator's
     * processor may be offered none for speech.
     */
    @Test
    fun theCoreReachesTheInternetOverHttps() {
        say("Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}), ${Build.MODEL}; proxies for an address: ${PhoneProxies.proxiesFor("https://api.github.com/")}")
        say("the network: ${network()}")
        assertTrue("run with -Pjellyfesh.distribution=direct", graph.store.state.value.update.supported)
        // What the core cannot reach is its own fault only if Android's client can: both are asked, side by side.
        var update = checkForUpdates()
        for (again in 1..3) {
            listOf("api.github.com", "github.com").forEach(::asAndroid)
            if (update.error?.startsWith("the release list answered") != false) break
            Thread.sleep(10_000)
            update = checkForUpdates()
        }
        // A runner that asked too often is answered 403, which is an answer over https all the same.
        update.error?.let { assertTrue(it, it.startsWith("the release list answered")) } ?: assertNull(update.error)

        val id = graph.store.state.value.aiSorting.models.first().id
        fun model() = graph.store.state.value.aiSorting.models.first { it.id == id }.state
        graph.send(Command.DownloadTextModel(id))
        await("the model's first bytes came") { model().let { it is TextModelStatus.Failed || it is TextModelStatus.Ready || it is TextModelStatus.Downloading && it.fraction > 0f } }
        val state = model()
        graph.send(Command.CancelTextModelDownload(id))
        say("the core, https to github.com and where it keeps its files: $state")
        assertTrue("$state", state !is TextModelStatus.Failed)
    }

    private fun checkForUpdates(): UpdateSnapshot {
        graph.send(Command.CheckForUpdates)
        await("the check began or ended") { graph.store.state.value.update.let { it.checking || it.lastCheckedMs != null || it.error != null } }
        await("the list of releases was read") { graph.store.state.value.update.let { !it.checking && (it.lastCheckedMs != null || it.error != null) } }
        return graph.store.state.value.update.also {
            say("the core, https to api.github.com: last checked ${it.lastCheckedMs}, newer ${it.available?.version}, error ${it.error}")
        }
    }

    /** The network the app has, and whether the system lets this process use it. */
    private fun network(): String {
        val manager = app.getSystemService(ConnectivityManager::class.java)
        val blocked = SynchronousQueue<Boolean>()
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onBlockedStatusChanged(network: Network, is_blocked: Boolean) {
                blocked.offer(is_blocked, 5, TimeUnit.SECONDS)
            }
        }
        manager.registerDefaultNetworkCallback(callback)
        val answer = blocked.poll(5, TimeUnit.SECONDS)
        manager.unregisterNetworkCallback(callback)
        return "blocked for the app: $answer; ${manager.getNetworkCapabilities(manager.activeNetwork)}; ${manager.getLinkProperties(manager.activeNetwork)}"
    }

    /** What Android's own client makes of [host]: its addresses, whether each takes a connection, and what it answers. */
    private fun asAndroid(host: String) {
        val addresses = runCatching { InetAddress.getAllByName(host).toList() }
        say("Android: $host is ${addresses.getOrNull()?.joinToString { it.hostAddress.orEmpty() } ?: addresses.exceptionOrNull()}")
        addresses.getOrNull().orEmpty().forEach { address ->
            val took = runCatching { Socket().use { it.connect(InetSocketAddress(address, 443), 5_000) } }
            say("  ${address.hostAddress} at 443: ${took.exceptionOrNull() ?: "takes a connection"}")
        }
        val answer = runCatching {
            (URL("https://$host/").openConnection() as HttpsURLConnection).run {
                connectTimeout = 10_000
                readTimeout = 10_000
                responseCode.also { disconnect() }
            }
        }
        say("  https by Android's own client: ${answer.getOrNull() ?: answer.exceptionOrNull()}")
    }

    private fun await(what: String, seconds: Int = 60, done: () -> Boolean) {
        val end = System.nanoTime() + seconds * 1_000_000_000L
        while (!done()) {
            if (System.nanoTime() > end) throw AssertionError("not in $seconds s: $what")
            Thread.sleep(50)
        }
    }

    /** A line for the log that scripts/device-test.sh prints. */
    private fun say(line: String) {
        Log.i("JfDevice", line)
    }
}
