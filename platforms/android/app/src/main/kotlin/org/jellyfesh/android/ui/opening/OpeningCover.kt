package org.jellyfesh.android.ui.opening

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfColors
import org.jellyfesh.logic.nav.Layout
import org.jellyfesh.logic.opening.Opening
import org.jellyfesh.logic.opening.OpeningClock
import org.jellyfesh.logic.opening.OpeningCopy
import org.jellyfesh.logic.opening.OpeningCurves
import org.jellyfesh.logic.opening.OpeningFrame
import org.jellyfesh.logic.opening.OpeningPalette
import org.jellyfesh.logic.opening.OpeningPart
import org.jellyfesh.logic.opening.OpeningPlan
import org.jellyfesh.logic.opening.OpeningRun
import org.jellyfesh.logic.player.CubicBezier
import org.jellyfesh.logic.settings.AppIcon
import org.jellyfesh.tokens.Tokens

/** The opening animation over the window while it plays ([Opening]). */
@Composable
fun OpeningOverlay(opening: Opening) {
    val run by opening.run.collectAsStateWithLifecycle()
    run?.let { key(it.id) { OpeningCover(it, onTouch = opening::skip, onEnd = { opening.ended(it.id) }) } }
}

/**
 * The opening animation (ADR-0047): over the whole window in the field's colour, the chosen app icon draws itself
 * with the name under it, the jellyfish takes one stroke, and the cover lets the window through. [OpeningPlan]
 * says what each moment looks like; the frames only draw it, so the app loads and answers under it as ever.
 *
 * The icon stands in the middle of the window, as large as the tile of Android's own splash screen there
 * (values-v31, scripts/gen_opening.py): the run that follows one starts from that tile and waits until it has gone.
 *
 * A touch ends it and reaches nothing under it. It never has the focus, and TalkBack does not see it: it has no
 * semantics. [atMs] draws one moment of it, for the pictures of the tests.
 */
@Composable
internal fun OpeningCover(run: OpeningRun, onTouch: () -> Unit, onEnd: () -> Unit, atMs: Int? = null) {
    val colors = Jf.colors
    // The colours it starts with stay: the core brings the song's while it plays.
    val look = remember { OpeningLook(colors, OpeningCopy.palette(run.icon, colors.dark)) }
    val at = remember { OpeningMoment(run, atMs ?: 0) }
    val skipped by rememberUpdatedState(run.skipped)
    LaunchedEffect(at) {
        if (atMs != null) return@LaunchedEffect
        // Nothing says when Android shows no splash screen at all.
        if (run.waits) withTimeoutOrNull(SPLASH_MS) { snapshotFlow { skipped }.first { it } }
        val clock = OpeningClock(Plan.endMs(run.still), Plan.skipMs)
        while (!clock.over) withFrameNanos { at.show(clock.apply { frame(it, skipped) }) }
        onEnd()
    }
    // The window went: there is nothing to come back to.
    DisposableEffect(at) { onDispose(onEnd) }

    val side = if (Layout.isWide(LocalConfiguration.current.screenWidthDp.toFloat())) Tokens.Opening.icon else Tokens.Opening.iconCompact
    Box(
        Modifier
            .fillMaxSize()
            .graphicsLayer { alpha = at.cover }
            .background(look.field)
            .pointerHoverIcon(PointerIcon.Default)
            .endsOnTouch(onTouch),
        contentAlignment = Alignment.Center,
    ) {
        val group = side + Tokens.Opening.gap + Tokens.Opening.nameHeight
        Box(
            Modifier.size(side.dp).graphicsLayer {
                scaleX = at.frame.scale
                scaleY = at.frame.scale
                transformOrigin = TransformOrigin(0.5f, group / 2 / side)
            },
        ) {
            Spacer(Modifier.fillMaxSize().drawBehind { onCanvas { glow(at.frame, look) } })
            Spacer(
                Modifier.fillMaxSize().graphicsLayer {
                    alpha = at.frame.glow
                    scaleX = at.frame.tileScale
                    scaleY = at.frame.tileScale
                    shape = RoundedCornerShape((Tokens.Opening.corner * side).dp)
                    shadowElevation = 10.dp.toPx()
                    ambientShadowColor = look.ambientShadow
                    spotShadowColor = look.spotShadow
                },
            )
            Spacer(Modifier.fillMaxSize().drawBehind { onCanvas { tile(at.frame, look) } })
            Image(
                painterResource(if (look.dark) R.drawable.wordmark_dark else R.drawable.wordmark_light),
                contentDescription = null,
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .offset(y = (side + Tokens.Opening.gap).dp)
                    .requiredSize((Tokens.Opening.nameHeight * WORDMARK_WIDTH / WORDMARK_HEIGHT).dp, Tokens.Opening.nameHeight.dp)
                    .graphicsLayer {
                        alpha = at.frame.name
                        translationY = at.frame.nameDrop.dp.toPx()
                    },
            )
        }
    }
}

/** How long Android's splash screen may take to say that it goes. */
private const val SPLASH_MS = 400L

/** The name's artwork (drawable/wordmark_light.xml). */
private const val WORDMARK_WIDTH = 889f
private const val WORDMARK_HEIGHT = 262f

/** The moment a run is at. It is read while drawing, so a frame draws and composes nothing. */
@Stable
private class OpeningMoment(private val run: OpeningRun, startMs: Int) {
    var frame by mutableStateOf(Plan.frame(startMs.toFloat(), run.still, run.fromTile))
        private set

    /** The cover's opacity: the plan's, less once a touch or a key ended it. */
    var cover by mutableStateOf(frame.cover)
        private set

    fun show(clock: OpeningClock) {
        frame = Plan.frame(clock.ms, run.still, run.fromTile)
        cover = frame.cover * (clock.skippedMs?.let(Plan::skipped) ?: 1f)
    }
}

/** Any press ends the opening, and no touch, click or wheel reaches what lies under it. */
private fun Modifier.endsOnTouch(onTouch: () -> Unit): Modifier = pointerInput(Unit) {
    awaitPointerEventScope {
        while (true) {
            val event = awaitPointerEvent(PointerEventPass.Initial)
            event.changes.forEach { it.consume() }
            if (event.type == PointerEventType.Press) onTouch()
        }
    }
}

// ---- the drawing, on the icon's own canvas (design/icons) --------------------------------------------

private const val CANVAS = Tokens.Opening.canvas
private val Middle = Offset(CANVAS / 2, CANVAS / 2)

/** The colours of one run, and the brushes they make. */
private class OpeningLook(colors: JfColors, icon: AppIcon) {
    val dark = colors.dark
    val field = colors.sky
    val ambientShadow = colors[Tokens.Elevation.shadow2Layer0]
    val spotShadow = colors[Tokens.Elevation.shadow2Layer1]
    private val palette = OpeningPalette.of(icon.openingColours)
    private val top = Color(palette.tileTop)
    private val shine = Color(palette.light)

    val glow = Brush.radialGradient(listOf(top.copy(alpha = GLOW_ALPHA), top.copy(alpha = 0f)), center = Middle, radius = CANVAS * Tokens.Opening.glow / 2)
    val ground = Brush.verticalGradient(listOf(top, Color(palette.tileBottom)), startY = 0f, endY = CANVAS)

    /** Full in its middle, 42 % of that at 55 %, nothing at its edge (the token shine-radius). */
    val light = Brush.radialGradient(
        0f to shine,
        0.55f to shine.copy(alpha = shine.alpha * 0.42f),
        1f to shine.copy(alpha = 0f),
        center = Tokens.Opening.shineCenter.let { (x, y) -> Offset(x, y) },
        radius = Tokens.Opening.shineRadius,
    )
    val ink = Tokens.Opening.lineGradient.let { (from, to) ->
        Brush.verticalGradient(listOf(Color(palette.glyphTop), Color(palette.glyphBottom)), startY = from, endY = to)
    }
}

/** The glow has the tile's top colour at 40 % (the token glow). */
private const val GLOW_ALPHA = 0.4f

private val AppIcon.openingColours: String
    get() = when (this) {
        AppIcon.Ice -> Tokens.Opening.iconIce
        AppIcon.Steel -> Tokens.Opening.iconSteel
        AppIcon.Original -> Tokens.Opening.iconOriginal
        AppIcon.NavyTide -> Tokens.Opening.iconNavyTide
        AppIcon.Royal -> Tokens.Opening.iconRoyal
        AppIcon.TealDeep -> Tokens.Opening.iconTealDeep
        AppIcon.SeaGlass -> Tokens.Opening.iconSeaGlass
        AppIcon.Electric -> Tokens.Opening.iconElectric
        AppIcon.Abyss -> Tokens.Opening.iconAbyss
        AppIcon.Lagoon -> Tokens.Opening.iconLagoon
    }

/** Draws in the units of the icon's canvas, over the place this has. */
private inline fun DrawScope.onCanvas(crossinline draw: DrawScope.() -> Unit) = scale(size.width / CANVAS, pivot = Offset.Zero) { draw() }

/** Draws [content] as one picture at [alpha]: what overlaps in it does not show through. */
private inline fun DrawScope.asOne(alpha: Float, content: DrawScope.() -> Unit) {
    if (alpha >= 1f) return content()
    drawIntoCanvas { it.saveLayer(Rect(Offset.Zero, Size(CANVAS, CANVAS)), Paint().apply { this.alpha = alpha }) }
    content()
    drawIntoCanvas { it.restore() }
}

private fun DrawScope.glow(frame: OpeningFrame, look: OpeningLook) {
    if (frame.glow <= 0f) return
    drawCircle(look.glow, radius = CANVAS * Tokens.Opening.glow / 2, center = Middle, alpha = frame.glow)
}

private fun DrawScope.tile(frame: OpeningFrame, look: OpeningLook) {
    if (frame.tile <= 0f) return
    scale(frame.tileScale, Middle) {
        asOne(frame.tile) {
            val tile = Size(CANVAS, CANVAS)
            val corner = CornerRadius(Tokens.Opening.corner * CANVAS)
            drawRoundRect(look.ground, size = tile, cornerRadius = corner)
            drawRoundRect(look.light, size = tile, cornerRadius = corner)
            if (frame.glyph > 0f) asOne(Tokens.Opening.lineAlpha * frame.glyph) { glyph(frame, look.ink) }
        }
    }
}

/** The jellyfish as far as it is drawn: the bell's two arcs and its half disc, then the tentacles. */
private fun DrawScope.glyph(frame: OpeningFrame, ink: Brush) {
    val (x, y) = Tokens.Opening.arcCenter
    val base = y - frame.bellRise * CANVAS
    val line = Stroke(Tokens.Opening.stroke, cap = StrokeCap.Round)

    /** The box of a circle round the bell's middle, as narrow as the bell is drawn in. */
    fun bell(radius: Float) = Rect(x - radius * frame.bellWidth, base - radius, x + radius * frame.bellWidth, base + radius)

    // From its top down both sides at once.
    fun arc(radius: Float, drawn: Float) {
        if (drawn <= 0f) return
        val box = bell(radius)
        drawArc(ink, startAngle = 270f - 90f * drawn, sweepAngle = 180f * drawn, useCenter = false, topLeft = box.topLeft, size = box.size, style = line)
    }
    arc(Tokens.Opening.arcOuter, frame.outer)
    arc(Tokens.Opening.arcInner, frame.inner)
    if (frame.core > 0f) {
        val box = bell(Tokens.Opening.coreRadius * frame.core)
        drawArc(ink, startAngle = 180f, sweepAngle = 180f, useCenter = true, topLeft = box.topLeft, size = box.size)
    }
    frame.tentacles.forEachIndexed { i, tentacle ->
        // Its round end is not there before it starts.
        if (tentacle.drawn <= 0f) return@forEachIndexed
        val top = Offset(Tokens.Opening.tentacleX[i], Tokens.Opening.tentacleTop - tentacle.rise * CANVAS)
        val length = (Tokens.Opening.tentacleEnd[i] - Tokens.Opening.tentacleTop) * tentacle.drawn
        drawLine(ink, top, top + Offset(0f, length), Tokens.Opening.stroke, StrokeCap.Round)
    }
}

/** The plan with the design's numbers. */
private val Plan: OpeningPlan = with(Tokens.Opening) {
    fun curve(c: org.jellyfesh.tokens.CubicBezier) = CubicBezier(c.x1, c.y1, c.x2, c.y2)
    OpeningPlan(
        OpeningCurves(curve(Tokens.Motion.easeFluid), curve(Tokens.Motion.easeSpring), curve(Tokens.Motion.easeExit)),
        totalMs = totalMs,
        tile = OpeningPart(0, tileMs),
        tileScale = tileScale,
        core = OpeningPart(coreDelayMs, coreMs),
        inner = OpeningPart(innerDelayMs, innerMs),
        outer = OpeningPart(outerDelayMs, outerMs),
        tentacle = OpeningPart(tentacleDelayMs, tentacleMs),
        tentacleStepMs = tentacleStepMs,
        tentacles = tentacleX.size,
        name = OpeningPart(nameDelayMs, nameMs),
        nameRise = nameRise,
        swim = OpeningPart(swimDelayMs, swimMs),
        swimRise = swimRise,
        swimWidth = swimWidth,
        swimTrailMs = swimTrailMs,
        swimTrailStepMs = swimTrailStepMs,
        leave = OpeningPart(leaveDelayMs, leaveMs),
        leaveScale = leaveScale,
        skipMs = skipMs,
        stillMs = stillMs,
        fadeMs = Tokens.Motion.dur1Ms,
    )
}
