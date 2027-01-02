package org.jellyfesh.android

import android.content.Intent
import android.os.SystemClock
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.nav.LibrarySection
import org.jellyfesh.logic.nav.NavState
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.SettingsSection
import org.jellyfesh.logic.nav.Tab
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/**
 * A page where nothing happens asks for no frame. One that does, for something nobody sees move, keeps the processor and
 * the screen awake for as long as the app is open.
 */
@RunWith(AndroidJUnit4::class)
class RestTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val app = instrumentation.targetContext.applicationContext as JellyfeshApp

    @Test
    fun pagesComeToRest() {
        val graph = app.graph
        await("the core has started") { graph.startup.value == CoreStartup.Ready }
        graph.send(Command.SetSettings(graph.store.state.value.settings.copy(welcomeSeen = true, pluginGuideSeen = true)))
        fun at(tab: Tab, screen: Screen) = NavState(tab = tab, stacks = NavState().stacks + (tab to listOf(screen)))
        val pages = mapOf("Home" to NavState()) +
            LibrarySection.entries.associate { "Library, ${it.name}" to at(Tab.Library, Screen.Library(it)) } +
            mapOf("Search" to NavState(tab = Tab.Search), "Sources" to NavState(tab = Tab.Sources)) +
            SettingsSection.entries.associate { "Settings, ${it.name}" to at(Tab.Settings, Screen.Settings(it)) } +
            mapOf("Now Playing" to NavState(nowPlayingOpen = true))
        graph.nav.value = NavState()
        val activity = instrumentation.startActivitySync(Intent(app, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        // The opening animation, and what the pages read and fade in the first time.
        SystemClock.sleep(3_000)
        val asked = pages.mapValues { (_, page) ->
            graph.nav.value = page
            SystemClock.sleep(2_500)
            frames(activity.window) { SystemClock.sleep(2_000) }.size
        }
        say("frames asked for in 2 s at rest: " + asked.entries.joinToString { "${it.key} ${it.value}" })
        instrumentation.runOnMainSync { activity.finish() }
        graph.nav.value = NavState()
        // A text field's caret blinks; nothing else may move.
        assertEquals("pages that never come to rest", emptyMap<String, Int>(), asked.filterValues { it > 8 })
    }
}
