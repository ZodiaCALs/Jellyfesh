package org.jellyfesh.logic.theme

import org.jellyfesh.logic.core.FluidGlow
import org.jellyfesh.logic.core.FluidKeyframe
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/**
 * The Fluid backdrop's motion (ADR-0039): where a glow of the core's spec is `t` ms in, by the formula on
 * [FluidGlow]. Compose animates one clock per glow (a linear 0→1 over its period) and reads these in the layer phase,
 * so the painted glows only move: no recomposition and no redraw of their pixels per frame.
 */
object Fluid {
    /** Where [glow] is at [phase] (0–1) through its period: its offset (shares of the longer side) and scale. */
    fun at(glow: FluidGlow, phase: Float): FluidKeyframe {
        val theta = 2.0 * PI * (phase - kotlin.math.floor(phase))
        return FluidKeyframe(
            dx = (glow.travelX * cos(theta + glow.phaseX)).toFloat(),
            dy = (glow.travelY * sin(2.0 * theta + glow.phaseY)).toFloat(),
            scale = (1.0 + glow.pulse * sin(theta + glow.phaseY)).toFloat(),
        )
    }

    /** At rest (Reduce Motion, or Android's animations off): no offset, its own size. */
    val Rest = FluidKeyframe(0f, 0f, 1f)

    /** The four colours (ARGB) for the appearance, or [fallback] while the theme has none. */
    fun palette(colours: List<Int>, fallback: List<Int>): List<Int> = if (colours.size >= 4) colours.take(4) else fallback

    /** A glow's opacity from its centre (0) to its radius (1): the core's stops (jf_palette::FLUID_STOPS). */
    val STOPS: List<Pair<Float, Float>> = listOf(0f to 1f, 0.35f to 0.78f, 0.7f to 0.26f, 1f to 0f)
}
