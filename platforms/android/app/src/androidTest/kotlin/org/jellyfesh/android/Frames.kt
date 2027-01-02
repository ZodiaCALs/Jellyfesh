package org.jellyfesh.android

import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.view.FrameMetrics
import android.view.Window
import androidx.test.platform.app.InstrumentationRegistry
import java.util.Collections

/** What the main thread took for each frame of [window] while [run] went on, in ms: what was asked of it, composing, laying out and drawing. */
internal fun frames(window: Window, run: () -> Unit): List<Float> {
    val instrumentation = InstrumentationRegistry.getInstrumentation()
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

internal fun await(what: String, seconds: Int = 60, done: () -> Boolean) {
    val end = System.nanoTime() + seconds * 1_000_000_000L
    while (!done()) {
        if (System.nanoTime() > end) throw AssertionError("not in $seconds s: $what")
        Thread.sleep(100)
    }
}

/** A line scripts/device-test.sh prints. */
internal fun say(line: String) {
    Log.i("JfDevice", line)
}
