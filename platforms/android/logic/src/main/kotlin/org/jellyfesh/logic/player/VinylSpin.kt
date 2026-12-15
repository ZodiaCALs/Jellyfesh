package org.jellyfesh.logic.player

/**
 * Now Playing's vinyl record (ADR-0038 §4): when it turns and where it is. One turn every
 * vinyl.turn (10 s) while music plays; paused or stopped it stays where it is and goes on from
 * there; with reduced motion it does not turn. The screen draws the angle in a `graphicsLayer`
 * rotation, read in the draw phase, so nothing recomposes or lays out per frame.
 */
data class VinylSpin(
    /** The angle when it last stopped (or started), in degrees, 0–360. */
    val baseDegrees: Float = 0f,
    /** The clock time it started turning at, in ms; null while still. */
    val sinceMs: Long? = null,
) {
    val turning: Boolean get() = sinceMs != null

    /** The angle at [nowMs], from 0 up to 360; a clock that goes back never turns it backwards. */
    fun angle(nowMs: Long): Float {
        val turned = sinceMs?.let { ((nowMs - it).coerceAtLeast(0L)) * 360.0 / TURN_MS } ?: 0.0
        val degrees = (baseDegrees + turned) % 360.0
        return (if (degrees < 0) degrees + 360.0 else degrees).toFloat()
    }

    /** Starts or stops it at [nowMs]: stopping keeps the angle it reached, starting goes on from it. */
    fun turning(turning: Boolean, nowMs: Long): VinylSpin = when {
        turning && sinceMs == null -> copy(sinceMs = nowMs)
        !turning && sinceMs != null -> VinylSpin(baseDegrees = angle(nowMs), sinceMs = null)
        else -> this
    }

    companion object {
        /** vinyl.turn: one turn while music plays. */
        const val TURN_MS = 10_000

        /** vinyl.label: the cover label's diameter, as a share of the record's. */
        const val LABEL = 0.42f

        /** vinyl.hole: the spindle hole, as a share of the record's diameter. */
        const val HOLE = 0.03f

        /** vinyl.groove-step: the space between grooves, as a share of the record's diameter. */
        const val GROOVE_STEP = 0.012f

        /** vinyl.groove-alpha: the grooves' opacity (white). */
        const val GROOVE_ALPHA = 0.07f

        /** The disc, #141416 in both appearances (ARGB). */
        const val DISC_ARGB = 0xFF141416.toInt()

        /** The record turns: the look shows it, music plays, and motion is allowed. */
        fun turns(vinyl: Boolean, playing: Boolean, reduceMotion: Boolean): Boolean = vinyl && playing && !reduceMotion

        /**
         * The grooves' radii in px for a record [diameter] px across: a hairline every [GROOVE_STEP]
         * of the diameter, at least [minGap] px apart (2 dp, so a small record's rings do not run
         * together), from just outside the label to just inside the rim.
         */
        fun grooveRadii(diameter: Float, minGap: Float): List<Float> {
            if (diameter <= 0f) return emptyList()
            val step = maxOf(diameter * GROOVE_STEP, minGap)
            val out = mutableListOf<Float>()
            var r = diameter * (LABEL / 2f + 0.02f)
            while (r <= diameter * 0.48f + 1e-3f) {
                out += r
                r += step
            }
            return out
        }
    }
}
