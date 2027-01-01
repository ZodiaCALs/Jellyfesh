package org.jellyfesh.logic.player

/** What a lyric line is while the lyrics stay at one ([org.jellyfesh.logic.lyrics.LyricStand.role]). */
enum class LyricLineRole {
    /** Not yet sung: lyrics.ink-inactive (ink-50). */
    Upcoming,

    /** The current line, the one being sung or just sung: ink-90. */
    Active,

    /** Already sung: ink-30. */
    Sung,
}

/** A CSS cubic-bezier easing curve (Misty's motion tokens), evaluated in code. */
class CubicBezier(private val x1: Float, private val y1: Float, private val x2: Float, private val y2: Float) {
    /** The eased progress at time fraction [x] (0 to 1). */
    fun ease(x: Float): Float {
        if (x <= 0f) return 0f
        if (x >= 1f) return 1f
        var lo = 0f
        var hi = 1f
        var t = x
        repeat(24) {
            t = (lo + hi) / 2f
            if (sample(x1, x2, t) < x) lo = t else hi = t
        }
        return sample(y1, y2, t)
    }

    private fun sample(p1: Float, p2: Float, t: Float): Float {
        val u = 1f - t
        return 3f * u * u * t * p1 + 3f * u * t * t * p2 + t * t * t
    }
}

/** How the artwork rests while paused (docs/design-controls.md, "v0.0.4"): a little smaller, or where nothing travels as large as it is. */
object NowPlayingMotion {
    /** player.artwork-paused-scale. */
    const val ARTWORK_PAUSED_SCALE = 0.88f

    /** 1 while playing, 0.88 paused; always 1 with reduced motion. */
    fun artworkScale(playing: Boolean, reduceMotion: Boolean): Float = if (playing || reduceMotion) 1f else ARTWORK_PAUSED_SCALE
}
