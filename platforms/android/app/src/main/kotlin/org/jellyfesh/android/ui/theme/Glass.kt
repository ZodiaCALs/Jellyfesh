package org.jellyfesh.android.ui.theme

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.skydoves.cloudy.CloudyProgressive
import com.skydoves.cloudy.Sky
import com.skydoves.cloudy.cloudy
import com.skydoves.cloudy.rememberSky
import com.skydoves.cloudy.sky
import kotlin.math.ceil
import kotlin.math.floor
import org.jellyfesh.android.system.GlassTier
import org.jellyfesh.android.ui.statusBarInset
import org.jellyfesh.logic.theme.PanelMaterial
import org.jellyfesh.shared.glassAlpha
import org.jellyfesh.tokens.GlassGrade as TokenGrade
import org.jellyfesh.tokens.Tokens

// Glass, ADR-0005: GlassSurface is the app's only entry point to Cloudy (pinned at 0.7.1), so a
// swap to Haze touches this file alone. Screens never import Cloudy.
//
//  API 33+ (and not low-RAM, battery saver, reduce effects or the system's blur and contrast
//    settings): Cloudy backdrop blur (RenderEffect), progressive at an edge where asked, with the
//    Misty tint and edge.
//  API 31-32: Cloudy uniform blur; a progressive edge becomes a gradient scrim.
//  Below 31 (Luminous, v0.0.6: blur only on Android 12 and later), low-RAM, battery saver, reduce
//    effects, the system's blur turned off or more contrast asked for: solid Misty Cloud (MAT-08).
//
// The blur's radius, saturation and tint never animate (MAT-10). At most two live glass layers
// per screen (Tokens.GlassBudget.liveLayersMobile): the mini-player and the tab bar on library
// screens, the dock on Now Playing. Grouped surfaces (settings groups, lists, the Now Playing top
// controls) take a glass tint without live blur ([GlassSurface] with `blur = false`), so they cost
// no layer.
//
// The Transparency setting (v0.0.4) sets each grade's tint alpha through the shared glass-alpha
// port (platforms/shared/kotlin, tests/contract/glass-alpha.json): the token's alpha at 50 %,
// opaque toward Solid (solid Cloud at 0 %, so no blur runs), half the alpha toward Clear.

/** Misty's glass grades, clearest first; Cloud is the solid fallback of each. */
enum class GlassGrade(val token: TokenGrade) {
    Clear(Tokens.Glass.clear),
    Mist(Tokens.Glass.mist),
    Veil(Tokens.Glass.veil),
}

/** Where a glass surface fades out (Misty's progressive edge blur). */
enum class GlassEdge { None, Top, Bottom }

/** The backdrop glass surfaces blur: set by the nearest [GlassBackdrop]. */
class GlassBackdropState internal constructor(val sky: Sky?)

private val LocalGlassBackdrop = staticCompositionLocalOf { GlassBackdropState(null) }

/**
 * The container whose content the glass surfaces inside it blur: everything drawn in [content]
 * before them is captured (one recorder per screen). With solid glass nothing is captured.
 * [invalidateKey] re-captures once when it changes (a new theme or artwork), as ADR-0005 asks,
 * instead of per frame.
 */
@Composable
fun GlassBackdrop(modifier: Modifier = Modifier, invalidateKey: Any? = null, content: @Composable BoxScope.() -> Unit) {
    val tier = Jf.effects.glassTier
    // At 0 % transparency every grade is opaque (solid Cloud): nothing to capture.
    if (tier == GlassTier.Solid || Jf.effects.transparency <= 0f) {
        CompositionLocalProvider(LocalGlassBackdrop provides GlassBackdropState(null)) {
            Box(modifier, content = content)
        }
        return
    }
    val sky = rememberSky()
    LaunchedEffect(invalidateKey) {
        // The theme crossfade lasts dur-4: keep the capture fresh for its whole length.
        sky.invalidate(Tokens.Motion.dur4Ms.toLong())
    }
    // A frosted menu over this page blurs this capture too (the topmost page's).
    val panels = LocalPanelBackdrops.current
    DisposableEffect(sky, panels) {
        panels?.add(sky)
        onDispose { panels?.remove(sky) }
    }
    CompositionLocalProvider(LocalGlassBackdrop provides GlassBackdropState(sky)) {
        Box(modifier.sky(sky), content = content)
    }
}

/**
 * A Misty glass surface: tinted backdrop blur where the device can afford it, else solid Cloud.
 * One 1 px inset edge and, when [floating], shadow-2 (MAT-04: no simulated thickness); [raised]
 * gives shadow-1 instead (Luminous grouped surfaces). With [blur] off it is the tint alone over
 * whatever lies behind: no live layer, for surfaces nothing scrolls under.
 */
@Composable
fun GlassSurface(
    modifier: Modifier = Modifier,
    grade: GlassGrade = GlassGrade.Veil,
    shape: Shape = RectangleShape,
    edge: GlassEdge = GlassEdge.None,
    floating: Boolean = false,
    showEdge: Boolean = true,
    blur: Boolean = true,
    raised: Boolean = false,
    content: @Composable BoxScope.() -> Unit,
) {
    val colors = Jf.colors
    val effects = Jf.effects
    val tint = shownTint(grade)
    // Opaque glass is the solid Cloud look, and costs no blur.
    val tier = if (tint.alpha >= OPAQUE) GlassTier.Solid else effects.glassTier
    val sky = LocalGlassBackdrop.current.sky
    var m = modifier
    when {
        floating -> m = m.jfShadow(2, shape)
        raised -> m = m.jfShadow(1, shape)
    }
    when {
        // Misty Cloud, the solid surface every glass grade falls back to, or the tint alone: the surface
        // sits on the field or the backdrop, where a blur would change nothing.
        tier == GlassTier.Solid || !blur -> m = m.background(stillGlass(grade), shape)
        sky == null ->
            m = m.background(if (grade == GlassGrade.Clear) colors.cloudSoft else colors.cloud, shape)
        tier == GlassTier.Uniform && edge != GlassEdge.None ->
            // API 31-32 blur only uniformly: a progressive edge becomes a gradient scrim.
            m = m.edgeScrim(colors.sky, edge)
        else -> {
            val density = LocalDensity.current
            // The look's glass scales the blur with the tint (ADR-0020).
            val radius = with(density) {
                cloudyRadius(org.jellyfesh.logic.theme.GlassStyles.blur(grade.token.blur.dp.toPx() * Jf.look.glass, Jf.look.glassRecipe))
            }
            val progressive = when (edge) {
                GlassEdge.Top -> CloudyProgressive.BottomToTop(start = 1f, end = 0f)
                GlassEdge.Bottom -> CloudyProgressive.TopToBottom(start = 0f, end = 1f)
                GlassEdge.None -> CloudyProgressive.None
            }
            m = m.cloudy(sky = sky, radius = radius, progressive = progressive, tint = tint, shape = shape)
        }
    }
    if (showEdge) m = m.border(1.dp, glassEdge(grade), shape)
    Box(m, content = content)
}

/** One edge (PRI-02): the full glass edge, the soft one for Clear, which only frames artwork. */
@Composable
private fun glassEdge(grade: GlassGrade): Color = if (grade == GlassGrade.Clear) Jf.colors.glassEdgeSoft else Jf.colors.glassEdge

/** An alpha from which a tint hides what is behind it. */
private const val OPAQUE = 0.999f

/** [grade]'s tint in the look's glass, at the person's Transparency. */
@Composable
private fun shownTint(grade: GlassGrade): Color =
    tint(Jf.colors, grade, Jf.look.glassRecipe).let { it.copy(alpha = glassAlpha(it.alpha, Jf.effects.transparency)) }

/** What glass of [grade] without a blur of its own is filled with: its tint, or solid Cloud where glass falls back. */
@Composable
private fun stillGlass(grade: GlassGrade): Color {
    val colors = Jf.colors
    val tint = shownTint(grade)
    if (tint.alpha < OPAQUE && Jf.effects.glassTier != GlassTier.Solid) return tint
    return if (grade == GlassGrade.Clear) colors.cloudSoft else colors.cloud
}

/**
 * Glass without a blur of its own behind a small thing (a page's buttons): [grade]'s tint and its edge,
 * as [GlassSurface]'s with `blur = false`, in no layer.
 */
@Composable
fun Modifier.glassTint(grade: GlassGrade, shape: Shape): Modifier = background(stillGlass(grade), shape).border(1.dp, glassEdge(grade), shape)

/**
 * The pages a frosted panel can blur: each [GlassBackdrop] with a live capture, in the order they
 * were composed, so the last is the page on top (Now Playing while it is open, else the library).
 */
@Stable
class PanelBackdrops {
    private val skies = mutableStateListOf<Sky>()

    internal val top: Sky? get() = skies.lastOrNull()

    internal fun add(sky: Sky) {
        skies.add(sky)
    }

    internal fun remove(sky: Sky) {
        skies.remove(sky)
    }
}

val LocalPanelBackdrops = staticCompositionLocalOf<PanelBackdrops?> { null }

/**
 * The Panel Material menus, sheets and popovers open on (Misty 1.2; docs/ui.md, v0.0.10): solid
 * Cloud, or with Frosted chosen a Cloud fill (`Tokens.Panel.frostedAlpha`, 90 %) over Veil's blur
 * of the page on top, the one
 * extra live blur layer the glass budget allows while it is open. It is Solid wherever glass is
 * solid anyway (Reduce Motion and Transparency, the system's blur and contrast settings, battery
 * saver, Android before 12, Transparency at Solid) and in a window of its own ([blur] false: a
 * popup cannot blur the window under it). A list behind never shows through more than that. One
 * hairline edge (line-soft) and shadow-3.
 */
@Composable
fun Modifier.panelSurface(shape: Shape, blur: Boolean = true): Modifier {
    val colors = Jf.colors
    val effects = Jf.effects
    val sky = if (blur) LocalPanelBackdrops.current?.top else null
    val material = PanelMaterial.inUse(effects.panelMaterial, solidOnly = effects.glassTier == GlassTier.Solid || sky == null)
    var m = jfShadow(3, shape)
    m = if (material == PanelMaterial.Frosted && sky != null) {
        val radius = with(LocalDensity.current) { cloudyRadius(Tokens.Glass.veil.blur.dp.toPx()) }
        m.cloudy(sky = sky, radius = radius, tint = colors.cloud.copy(alpha = Tokens.Panel.frostedAlpha), shape = shape)
    } else {
        m.background(colors.cloud, shape)
    }
    return m.border(1.dp, colors.lineSoft, shape)
}

/** One of Misty's shadows (elevation.shadow-1 to -3): its two layers' colours from the theme, at about the depth of its larger layer. */
internal class JfShadow(val elevation: Dp, val ambient: Color, val spot: Color)

@Composable
internal fun shadowOf(level: Int): JfShadow {
    val colors = Jf.colors
    val (elevation, ambient, spot) = when (level) {
        1 -> Triple(4.dp, Tokens.Elevation.shadow1Layer0, Tokens.Elevation.shadow1Layer1)
        2 -> Triple(10.dp, Tokens.Elevation.shadow2Layer0, Tokens.Elevation.shadow2Layer1)
        else -> Triple(20.dp, Tokens.Elevation.shadow3Layer0, Tokens.Elevation.shadow3Layer1)
    }
    return JfShadow(elevation, colors[ambient], colors[spot])
}

/** The shadow of [level] under [shape]. */
@Composable
fun Modifier.jfShadow(level: Int, shape: Shape): Modifier =
    shadowOf(level).let { shadow(elevation = it.elevation, shape = shape, clip = false, ambientColor = it.ambient, spotColor = it.spot) }

/**
 * The tint of a grade from the theme (glass.tint-clear, -mist, -veil), resolved at the hue, in the look's glass
 * style (ADR-0039): its own colour or the style's, its alpha × the style's.
 */
private fun tint(colors: JfColors, grade: GlassGrade, recipe: org.jellyfesh.logic.core.GlassRecipe): Color {
    val base = when (grade) {
        GlassGrade.Clear -> colors[Tokens.Glass.tintClear]
        GlassGrade.Mist -> colors[Tokens.Glass.tintMist]
        GlassGrade.Veil -> colors[Tokens.Glass.tintVeil]
    }
    if (recipe == org.jellyfesh.logic.core.GlassRecipe.Standard) return base
    return Color(org.jellyfesh.logic.theme.GlassStyles.tint(base.toArgb(), recipe) { colors.argb(it) })
}

/**
 * Cloudy's radius for a CSS blur of [sigmaPx]: the platform blur turns a radius into
 * `sigma = 0.57735 * radius + 0.5` (Cloudy's documentation), and Misty's radii are CSS sigmas.
 */
private fun cloudyRadius(sigmaPx: Float): Int = ((sigmaPx - 0.5f) / 0.57735f).toInt().coerceAtLeast(1)

/** A gradient scrim of the field colour that fades out towards [edge], drawn behind the content. */
private fun Modifier.edgeScrim(color: Color, edge: GlassEdge): Modifier = drawWithContent {
    val brush = when (edge) {
        GlassEdge.Top -> Brush.verticalGradient(0f to color.copy(alpha = 0f), 1f to color.copy(alpha = 0.88f))
        GlassEdge.Bottom -> Brush.verticalGradient(0f to color.copy(alpha = 0.88f), 1f to color.copy(alpha = 0f))
        GlassEdge.None -> null
    }
    if (brush != null) drawRect(brush)
    drawContent()
}

/**
 * Fades what this draws out over its top [height], where content scrolls past under the status bar and
 * a page's own bar: the field shows there as it is, also in a page that ends inside the window. Only
 * the band is drawn in a layer of its own, so a page costs no second one of its whole size.
 */
fun Modifier.fadeUnderTop(height: Dp): Modifier = drawWithCache {
    // To a whole pixel, where the two parts meet.
    val band = Size(size.width, ceil(height.toPx()))
    val fade = Brush.verticalGradient(0f to Color.Black.copy(alpha = 0.08f), 1f to Color.Black, startY = 0f, endY = band.height)
    val paint = Paint()
    onDrawWithContent {
        clipRect(top = band.height) { this@onDrawWithContent.drawContent() }
        drawIntoCanvas { it.saveLayer(Rect(Offset.Zero, band), paint) }
        clipRect(bottom = band.height) { this@onDrawWithContent.drawContent() }
        drawRect(fade, size = band, blendMode = BlendMode.DstIn)
        drawIntoCanvas { it.restore() }
    }
}

/**
 * Fades what this draws out towards the floating chrome (Luminous): opaque until [fade] above
 * [bottom] (measured from the bottom edge), transparent from there down, so rows scrolling under
 * the mini-player and the tab bar fade out just above them and the glass shows the field. As
 * [fadeUnderTop], in a layer of the band alone.
 */
fun Modifier.fadeOutAbove(bottom: Dp, fade: Dp = Tokens.EdgeBlur.bottomHeight.dp): Modifier = drawWithCache {
    // From a whole pixel on, where the two parts meet.
    val band = (size.height - bottom.toPx()).let { Rect(0f, floor(it - fade.toPx()), size.width, it) }
    val brush = Brush.verticalGradient(listOf(Color.Black, Color.Transparent), startY = band.top, endY = band.bottom)
    val paint = Paint()
    onDrawWithContent {
        clipRect(bottom = band.top) { this@onDrawWithContent.drawContent() }
        drawIntoCanvas { it.saveLayer(band, paint) }
        clipRect(top = band.top, bottom = band.bottom) { this@onDrawWithContent.drawContent() }
        drawRect(brush, topLeft = band.topLeft, size = band.size, blendMode = BlendMode.DstIn)
        drawIntoCanvas { it.restore() }
    }
}

/**
 * Fades what this draws towards its top and bottom edge, over [fraction] of its height at each (the
 * lyrics pane's, as on the Mac), so lines leave softly instead of being cut. One layer and two
 * gradients, made again only for another size: nothing is worked out per frame.
 */
fun Modifier.fadeEdges(fraction: Float): Modifier =
    graphicsLayer {
        compositingStrategy = CompositingStrategy.Offscreen
        // Nothing past the edges shows, nor takes a touch.
        clip = true
    }
        .drawWithCache {
            val band = Size(size.width, size.height * fraction)
            val foot = Offset(0f, size.height - band.height)
            val top = Brush.verticalGradient(listOf(Color.Transparent, Color.Black), startY = 0f, endY = band.height)
            val bottom = Brush.verticalGradient(listOf(Color.Black, Color.Transparent), startY = foot.y, endY = size.height)
            onDrawWithContent {
                drawContent()
                drawRect(top, size = band, blendMode = BlendMode.DstIn)
                drawRect(bottom, topLeft = foot, size = band, blendMode = BlendMode.DstIn)
            }
        }

/** [fadeUnderTop] under the status bar and a little below it. */
@Composable
fun Modifier.statusBarFade(): Modifier = fadeUnderTop(statusBarInset() + 12.dp)
