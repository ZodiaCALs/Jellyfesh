package org.jellyfesh.android.ffi

import org.jellyfesh.ffi.LyricTimeline
import org.jellyfesh.logic.core.PlaybackAnchor
import org.jellyfesh.logic.lyrics.TimelineArrays
import org.jellyfesh.logic.time.DrawClock
import org.jellyfesh.logic.time.LyricCursor
import org.jellyfesh.logic.time.LyricPlace
import org.jellyfesh.logic.time.LyricTimelineLookup
import org.jellyfesh.shared.DisplayClock
import org.jellyfesh.shared.cursor
import org.jellyfesh.shared.nextChange
import org.jellyfesh.shared.place

/**
 * The shared Kotlin port of `DisplayClock` (platforms/shared/kotlin) behind :logic's [DrawClock].
 * Main thread only, like the port.
 */
class PortDrawClock : DrawClock {
    private val clock = DisplayClock()

    override fun update(anchor: PlaybackAnchor, nowNs: Long) {
        clock.update(FfiMapping.ffi(anchor), nowNs.toULongClamped())
    }

    override fun positionUs(nowNs: Long): Long = clock.positionUs(nowNs.toULongClamped())

    override val isRunning: Boolean get() = clock.isRunning

    override fun waitUntilNs(targetUs: Long, nowNs: Long): Long? =
        clock.waitUntil(targetUs, nowNs.toULongClamped())?.inWholeNanoseconds
}

/**
 * The shared port of `LyricTimeline.cursor`, `nextChange` and `place` over the core's timeline
 * arrays, as the core sent them (no copy).
 */
class PortLyricTimeline(private val timeline: LyricTimeline) : LyricTimelineLookup {
    override val isEmpty: Boolean get() = timeline.segmentStarts.isEmpty()

    override fun cursor(tMs: Long): LyricCursor {
        val c = timeline.cursor(tMs.toUIntClamped())
        return LyricCursor(c.line, c.word, c.wordProgress)
    }

    override fun nextChange(tMs: Long): Long? = timeline.nextChange(tMs.toUIntClamped())?.toLong()

    override fun place(tMs: Long): LyricPlace = timeline.place(tMs.toUIntClamped()).let { LyricPlace(it.line, it.current) }

    /** Copied once, when a view first needs them. */
    override val arrays: TimelineArrays by lazy {
        TimelineArrays(
            lineStarts = timeline.lineStarts.longs(),
            lineEnds = timeline.lineEnds.longs(),
            segmentStarts = timeline.segmentStarts.longs(),
            segmentLines = timeline.segmentLines.longs(),
            wordOffsets = timeline.wordOffsets.longs(),
            wordStarts = timeline.wordStarts.longs(),
            wordEnds = timeline.wordEnds.longs(),
            lineKinds = timeline.lineKinds.map { with(FfiMappingV12) { it.toLogic() } },
            placeStarts = timeline.placeStarts.longs(),
            placeLines = timeline.placeLines.longs(),
            placeCurrent = timeline.placeCurrent,
            wordHeld = timeline.wordHeld,
        )
    }
}

private fun List<UInt>.longs(): LongArray = LongArray(size) { this[it].toLong() }

private fun Long.toULongClamped(): ULong = if (this < 0) 0uL else toULong()

private fun Long.toUIntClamped(): UInt = when {
    this < 0 -> 0u
    this > UInt.MAX_VALUE.toLong() -> UInt.MAX_VALUE
    else -> toUInt()
}
