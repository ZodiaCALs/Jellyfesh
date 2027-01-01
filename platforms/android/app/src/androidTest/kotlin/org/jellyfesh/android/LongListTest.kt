package org.jellyfesh.android

import android.content.Intent
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.util.Log
import android.view.FrameMetrics
import android.view.InputDevice
import android.view.MotionEvent
import android.view.Window
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Collections
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.nav.LibrarySection
import org.jellyfesh.logic.nav.NavState
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.Tab
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Songs with thousands of rows on a real system with the real core: made files are scanned, the list is flung, and what
 * the main thread did for each frame is written down (scripts/device-test.sh prints it). An emulator paints in software and the
 * app is a debug build, so the times are no phone's; what is held here is that the list goes on under every fling.
 */
@RunWith(AndroidJUnit4::class)
class LongListTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val app = instrumentation.targetContext.applicationContext as JellyfeshApp

    @Test
    fun songsScrollThroughThousandsOfRows() {
        val graph = app.graph
        await("the core has started") { graph.startup.value == CoreStartup.Ready }
        val music = File(app.filesDir, "long-list").apply { mkdirs() }
        for (i in 0 until SONGS) File(music, "%04d.wav".format(i)).takeIf { !it.exists() }?.writeBytes(song(i))
        graph.send(Command.SetSettings(graph.store.state.value.settings.copy(welcomeSeen = true, pluginGuideSeen = true, watchFolders = false)))
        graph.send(Command.AddRoot(music.path))
        await("the songs were scanned", seconds = 240) { graph.client?.stats()?.tracks?.let { it >= SONGS } == true && !graph.store.state.value.scanning }

        graph.nav.value = NavState(tab = Tab.Library, stacks = NavState().stacks + (Tab.Library to listOf(Screen.Library(LibrarySection.Songs))))
        val activity = instrumentation.startActivitySync(Intent(app, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        SystemClock.sleep(3_000)
        val window = activity.window
        val (width, height) = window.decorView.let { it.width.toFloat() to it.height.toFloat() }
        // The first flings warm the code up, and are not counted.
        repeat(6) { fling(width, height, up = false) }
        said("down", measured(window) { repeat(12) { fling(width, height, up = false) } })
        val back = measured(window) { repeat(12) { fling(width, height, up = true) } }
        said("back up", back)
        assertTrue("the list moved: ${back.size} frames", back.size > 200)
        assertEquals(SONGS.toLong(), graph.client?.stats()?.tracks)
        instrumentation.runOnMainSync { activity.finish() }
        graph.send(Command.RemoveRoot(music.path))
    }

    /** What the main thread took for each frame while [run] went on, in ms: what was asked of it, composing, laying out and drawing. */
    private fun measured(window: Window, run: () -> Unit): List<Float> {
        val frames = Collections.synchronizedList(ArrayList<Float>())
        val thread = HandlerThread("frames").apply { start() }
        val listener = Window.OnFrameMetricsAvailableListener { _, metrics, _ ->
            val parts = intArrayOf(FrameMetrics.INPUT_HANDLING_DURATION, FrameMetrics.ANIMATION_DURATION, FrameMetrics.LAYOUT_MEASURE_DURATION, FrameMetrics.DRAW_DURATION)
            frames += parts.sumOf { metrics.getMetric(it) } / 1e6f
        }
        instrumentation.runOnMainSync { window.addOnFrameMetricsAvailableListener(listener, Handler(thread.looper)) }
        run()
        instrumentation.runOnMainSync { window.removeOnFrameMetricsAvailableListener(listener) }
        thread.quitSafely()
        return frames.toList()
    }

    private fun said(what: String, frames: List<Float>) {
        val sorted = frames.sorted()
        fun at(share: Double) = sorted.getOrElse(((sorted.size - 1) * share).toInt()) { 0f }
        say("%d songs, flung %s: %d frames, main thread ms: mean %.1f, median %.1f, 95 %% %.1f, 99 %% %.1f, worst %.1f; over 16.7 ms: %d".format(SONGS, what, frames.size, frames.average(), at(.5), at(.95), at(.99), sorted.lastOrNull() ?: 0f, frames.count { it > 16.7f }))
    }

    /** A finger that goes over half the window in a tenth of a second and lets go. */
    private fun fling(width: Float, height: Float, up: Boolean) {
        val from = height * if (up) 0.3f else 0.7f
        val way = height * if (up) 0.4f else -0.4f
        val down = SystemClock.uptimeMillis()
        fun send(action: Int, share: Float) {
            val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, width / 2, from + way * share, 0).apply { source = InputDevice.SOURCE_TOUCHSCREEN }
            instrumentation.sendPointerSync(event)
            event.recycle()
        }
        send(MotionEvent.ACTION_DOWN, 0f)
        for (step in 1..6) {
            SystemClock.sleep(14)
            send(MotionEvent.ACTION_MOVE, step / 6f)
        }
        send(MotionEvent.ACTION_UP, 1f)
        SystemClock.sleep(900)
    }

    /** A hundredth of a second of silence with a title, an artist and an album. */
    private fun song(i: Int): ByteArray {
        val words = listOf("Morning", "Harbour", "Lanterns", "Slow", "Tide", "Rope", "Mast", "Night", "Ferry", "Salt", "Road")
        val tags = ByteArrayOutputStream().apply {
            write("INFO".toByteArray())
            for ((id, text) in listOf("INAM" to "${words[i % words.size]} ${words[(i * 7 + 3) % words.size]} $i", "IART" to "Artist ${i % 120}", "IPRD" to "Album ${i % 400}")) {
                val bytes = text.toByteArray() + 0
                write(id.toByteArray())
                write(ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(bytes.size).array())
                write(bytes)
                if (bytes.size % 2 == 1) write(0)
            }
        }.toByteArray()
        val data = 441 * 2
        return ByteBuffer.allocate(44 + data + 8 + tags.size).order(ByteOrder.LITTLE_ENDIAN).apply {
            put("RIFF".toByteArray()).putInt(36 + data + 8 + tags.size).put("WAVE".toByteArray())
            put("fmt ".toByteArray()).putInt(16).putShort(1).putShort(1).putInt(44_100).putInt(88_200).putShort(2).putShort(16)
            put("data".toByteArray()).putInt(data).put(ByteArray(data))
            put("LIST".toByteArray()).putInt(tags.size).put(tags)
        }.array()
    }

    private fun await(what: String, seconds: Int = 60, done: () -> Boolean) {
        val end = System.nanoTime() + seconds * 1_000_000_000L
        while (!done()) {
            if (System.nanoTime() > end) throw AssertionError("not in $seconds s: $what")
            Thread.sleep(100)
        }
    }

    private fun say(line: String) {
        Log.i("JfDevice", line)
    }

    private companion object {
        const val SONGS = 3_000
    }
}
