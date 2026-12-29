package org.jellyfesh.logic.opening

import kotlin.math.abs
import org.jellyfesh.logic.player.CubicBezier

/** When a part of the opening starts and how long it takes. */
data class OpeningPart(val delayMs: Int, val lengthMs: Int) {
    val endMs: Int get() = delayMs + lengthMs

    /** How much of its time is over at [ms], 0 to 1. */
    fun share(ms: Float): Float = ((ms - delayMs) / lengthMs.coerceAtLeast(1)).coerceIn(0f, 1f)
}

/** The curves it moves on: Misty's own, and ease in and out for the jellyfish's stroke. */
class OpeningCurves(val fluid: CubicBezier, val spring: CubicBezier, val exit: CubicBezier) {
    internal val inAndOut = CubicBezier(0.42f, 0f, 0.58f, 1f)
}

/** One moment of it: what the cover draws. Shares are 0 to 1; the lengths are shares of the icon's side unless they say otherwise. */
data class OpeningFrame(
    /** The opacity of the whole cover, and how much larger the icon and the name are drawn as it goes. */
    val cover: Float,
    val scale: Float,
    val tile: Float,
    val tileScale: Float,
    /** The glow behind the tile, and with it the tile's shadow. */
    val glow: Float,
    val glowScale: Float,
    /** The opacity of all of the glyph; its parts are drawn one after another. */
    val glyph: Float,
    /** The half disc's scale, from the middle of its base. */
    val core: Float,
    /** How much of each arc is drawn, from its top down both sides at once. */
    val inner: Float,
    val outer: Float,
    /** The bell's width, about its middle, and how far it is up. */
    val bellWidth: Float,
    val bellRise: Float,
    /** From the left. */
    val tentacles: List<Tentacle>,
    val name: Float,
    /** How far under its place the name is, in dp. */
    val nameDrop: Float,
) {
    /** How much of a tentacle is drawn from its top down, and how far it is up. */
    data class Tentacle(val drawn: Float, val rise: Float)
}

/**
 * The opening animation's plan (ADR-0047): the token group `opening`, which the app gives it, and what it looks
 * like at each moment of it.
 */
class OpeningPlan(
    val curves: OpeningCurves,
    val totalMs: Int,
    val tile: OpeningPart,
    val tileScale: Float,
    val core: OpeningPart,
    val inner: OpeningPart,
    val outer: OpeningPart,
    /** The middle tentacle; each pair further out starts [tentacleStepMs] later. */
    val tentacle: OpeningPart,
    val tentacleStepMs: Int,
    val tentacles: Int,
    val name: OpeningPart,
    val nameRise: Float,
    /** The jellyfish's one stroke: the bell's. The middle tentacle follows it [swimTrailMs] later, each pair further out [swimTrailStepMs] after that. */
    val swim: OpeningPart,
    val swimRise: Float,
    val swimWidth: Float,
    val swimTrailMs: Int,
    val swimTrailStepMs: Int,
    val leave: OpeningPart,
    val leaveScale: Float,
    val skipMs: Int,
    /** Under Reduce Motion the finished icon and the name fade in over [fadeMs], and out from [stillMs]. */
    val stillMs: Int,
    val fadeMs: Int,
) {
    /** When the window has nothing over it any more. */
    fun endMs(still: Boolean): Int = if (still) stillMs + fadeMs else maxOf(totalMs, leave.endMs)

    /**
     * What it looks like [ms] after it started: [still] under Reduce Motion; [fromTile] when Android's splash screen
     * showed the tile already, which is then there from the first frame on.
     */
    fun frame(ms: Float, still: Boolean, fromTile: Boolean): OpeningFrame = if (still) stillFrame(ms, fromTile) else movingFrame(ms, fromTile)

    private fun movingFrame(ms: Float, fromTile: Boolean): OpeningFrame {
        val tileShown = curves.fluid.ease(tile.share(ms))
        // The glow takes twice as long.
        val glow = curves.fluid.ease(tile.copy(lengthMs = tile.lengthMs * 2).share(ms))
        val name = curves.fluid.ease(name.share(ms))
        val gone = curves.exit.ease(leave.share(ms))
        return OpeningFrame(
            cover = 1f - gone,
            scale = 1f + (leaveScale - 1f) * gone,
            tile = if (fromTile) 1f else tileShown,
            tileScale = if (fromTile) 1f else tileScale + (1f - tileScale) * tileShown,
            glow = glow,
            glowScale = tileScale + (1f - tileScale) * glow,
            glyph = 1f,
            core = curves.spring.ease(core.share(ms)),
            inner = curves.fluid.ease(inner.share(ms)),
            outer = curves.fluid.ease(outer.share(ms)),
            bellWidth = 1f + (swimWidth - 1f) * thereAndBack(swim.share(ms), WIDTH_AT, RISE_AT),
            bellRise = swimRise * thereAndBack(swim.share(ms), RISE_AT, 1f),
            tentacles = List(tentacles) { i ->
                val out = abs(i - tentacles / 2)
                val drawn = tentacle.copy(delayMs = tentacle.delayMs + out * tentacleStepMs)
                val follows = swim.copy(delayMs = swim.delayMs + swimTrailMs + out * swimTrailStepMs)
                OpeningFrame.Tentacle(curves.fluid.ease(drawn.share(ms)), swimRise * thereAndBack(follows.share(ms), RISE_AT, 1f))
            },
            name = name,
            nameDrop = nameRise * (1f - name),
        )
    }

    private fun stillFrame(ms: Float, fromTile: Boolean): OpeningFrame {
        val shown = curves.fluid.ease(OpeningPart(0, fadeMs).share(ms))
        return OpeningFrame(
            cover = 1f - curves.exit.ease(OpeningPart(stillMs, fadeMs).share(ms)),
            scale = 1f,
            tile = if (fromTile) 1f else shown,
            tileScale = 1f,
            glow = shown,
            glowScale = 1f,
            glyph = shown,
            core = 1f,
            inner = 1f,
            outer = 1f,
            bellWidth = 1f,
            bellRise = 0f,
            tentacles = List(tentacles) { OpeningFrame.Tentacle(1f, 0f) },
            name = shown,
            nameDrop = 0f,
        )
    }

    /** How opaque the cover still is [ms] after a touch or a key ended it. */
    fun skipped(ms: Float): Float = 1f - curves.exit.ease(OpeningPart(0, skipMs).share(ms))

    /** From 0 to 1 at [there] and to 0 again at [back], eased in and out both ways. */
    private fun thereAndBack(share: Float, there: Float, back: Float): Float = when {
        share <= there -> curves.inAndOut.ease(share / there)
        share < back -> 1f - curves.inAndOut.ease((share - there) / (back - there))
        else -> 0f
    }

    private companion object {
        /** The bell is drawn in at this share of its stroke, and up at this one (the token `swim` says both). */
        const val WIDTH_AT = 0.35f
        const val RISE_AT = 0.55f
    }
}

/**
 * The time of one run. It follows the frames, but a frame that comes late, as the app's pages are being made under
 * it, holds it up a little instead of making it jump: at most [MOST_HELD_MS] in all, so that it goes at its
 * time whatever the app is doing.
 */
class OpeningClock(private val endMs: Int, private val skipMs: Int) {
    /** Since it started. */
    var ms = 0f
        private set

    /** Since a touch or a key ended it, or null. */
    var skippedMs: Float? = null
        private set
    private var last = 0L
    private var running = false
    private var held = 0f

    /** The cover is gone. */
    val over: Boolean get() = ms >= endMs || (skippedMs ?: 0f) >= skipMs

    /** A frame drawn at [nanos]; [skipped] once a touch or a key ended it. The first one starts it. */
    fun frame(nanos: Long, skipped: Boolean) {
        val step = if (running) (nanos - last).coerceAtLeast(0) / 1_000_000f else 0f
        running = true
        last = nanos
        val late = (step - LONG_FRAME_MS).coerceIn(0f, MOST_HELD_MS - held)
        held += late
        ms += step - late
        if (skipped) skippedMs = skippedMs?.plus(step - late) ?: 0f
    }

    companion object {
        const val LONG_FRAME_MS = 34f
        const val MOST_HELD_MS = 300f
    }
}
