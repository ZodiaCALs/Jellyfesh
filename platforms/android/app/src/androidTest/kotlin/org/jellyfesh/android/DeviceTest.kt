package org.jellyfesh.android

import android.os.Build
import android.util.Log
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.jellyfesh.android.system.PhoneProxies
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.SpeechModelStatus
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
     * certificate of its own, and the second leads on to a third.
     */
    @Test
    fun theCoreReachesTheInternetOverHttps() {
        say("Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}), ${Build.MODEL}; proxies for an address: ${PhoneProxies.proxiesFor("https://api.github.com/")}")
        assertTrue("run with -Pjellyfesh.distribution=direct", graph.store.state.value.update.supported)
        graph.send(Command.CheckForUpdates)
        await("the list of releases was read") { graph.store.state.value.update.let { !it.checking && (it.lastCheckedMs != null || it.error != null) } }
        val update = graph.store.state.value.update
        say("https to api.github.com: last checked ${update.lastCheckedMs}, newer ${update.available?.version}, error ${update.error}")
        // A runner that asked too often is answered 403, which is an answer over https all the same.
        update.error?.let { assertTrue(it, it.startsWith("the release list answered")) } ?: assertNull(update.error)

        fun model() = graph.store.state.value.aiLyrics.models.first { it.id == "tiny" }.state
        graph.send(Command.DownloadSpeechModel("tiny"))
        await("the model's first bytes came") { model().let { it is SpeechModelStatus.Failed || it is SpeechModelStatus.Ready || it is SpeechModelStatus.Downloading && it.fraction > 0f } }
        val state = model()
        graph.send(Command.CancelSpeechModelDownload("tiny"))
        say("https to huggingface.co and where it keeps its files: $state")
        assertTrue("$state", state !is SpeechModelStatus.Failed)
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
