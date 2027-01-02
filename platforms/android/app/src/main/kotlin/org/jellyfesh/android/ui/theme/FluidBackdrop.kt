package org.jellyfesh.android.ui.theme

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import org.jellyfesh.android.ui.motion.spec
import org.jellyfesh.logic.core.FluidGlow
import org.jellyfesh.logic.core.FluidSpec
import org.jellyfesh.logic.theme.Fluid

/**
 * The Fluid backdrop (ADR-0039, Jellyfesh Pro): the artwork's first colour, then each glow of the core's spec as a
 * radial gradient drawn once in a layer of its own. Each glow's clock is a linear 0→1 over its period; its offset and
 * scale ([Fluid.at]) are read in the layer phase (`graphicsLayer { }`), so a frame only moves the RenderNodes: no
 * recomposition and no redraw of the glows' pixels. Still under Reduce Motion or with Android's animations off
 * ([moving] false); paused while the app is in the background (the lifecycle below STARTED stops the clocks). A new
 * song's colours come as the theme's do.
 */
@Composable
fun FluidBackdrop(spec: FluidSpec, colours: List<Int>, moving: Boolean, modifier: Modifier = Modifier) {
    val lifecycle by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    val running = moving && lifecycle.isAtLeast(Lifecycle.State.STARTED)
    val turn = Jf.effects.moves.colours
    val palette = colours.map { animateColorAsState(Color(it), turn.spec(), label = "fluid colour") }
    BoxWithConstraints(modifier.fillMaxSize().background(palette.firstOrNull()?.value ?: Color.Transparent)) {
        val long = if (maxWidth > maxHeight) maxWidth else maxHeight
        spec.glows.forEachIndexed { index, glow ->
            val colour = palette.getOrNull(glow.color)?.value ?: return@forEachIndexed
            val phase = glowClock(glow, index, running)
            Glow(glow, colour, phase, long, maxWidth, maxHeight)
        }
    }
}

/** A glow's phase (0–1 through its period), running only while [running]. */
@Composable
private fun glowClock(glow: FluidGlow, index: Int, running: Boolean): State<Float> {
    if (!running) return remember { mutableStateOf(-1f) }
    val transition = rememberInfiniteTransition(label = "fluid $index")
    return transition.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(tween(glow.periodMs.toInt().coerceAtLeast(1), easing = LinearEasing), RepeatMode.Restart),
        label = "fluid glow $index",
    )
}

@Composable
private fun Glow(glow: FluidGlow, colour: Color, phase: State<Float>, long: Dp, width: Dp, height: Dp) {
    val density = LocalDensity.current
    val size = long * (glow.radius * 2f)
    Box(
        Modifier
            .restAt(width, height, glow, size)
            .requiredSize(size)
            .graphicsLayer {
                // Read in the layer phase: the clock moves the layer, it never recomposes or redraws the glow.
                val at = if (phase.value < 0f) Fluid.Rest else Fluid.at(glow, phase.value)
                val longPx = with(density) { long.toPx() }
                translationX = at.dx * longPx
                translationY = at.dy * longPx
                scaleX = at.scale
                scaleY = at.scale
            }
            .drawBehind {
                val stops = Fluid.STOPS.map { (offset, alpha) -> offset to colour.copy(alpha = colour.alpha * alpha) }.toTypedArray()
                drawCircle(Brush.radialGradient(*stops, center = Offset(this.size.width / 2f, this.size.height / 2f), radius = this.size.minDimension / 2f))
            },
    )
}

/** Places a glow's square so that its centre rests at the spec's (x, y) share of the box. */
private fun Modifier.restAt(width: Dp, height: Dp, glow: FluidGlow, size: Dp): Modifier =
    this.offset(x = width * glow.x - size / 2f, y = height * glow.y - size / 2f)
