package org.jellyfesh.android.ui.theme

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import org.jellyfesh.logic.core.FluidMotion
import org.jellyfesh.logic.core.GlassRecipe
import org.jellyfesh.logic.core.GlassStyle
import org.jellyfesh.logic.core.ThemeSnapshot
import org.jellyfesh.logic.theme.Fluid
import org.jellyfesh.tokens.Tokens

/**
 * Each glass style's recipe for the pictures in Settings › Appearance (ADR-0039): the `glass-styles` tokens, as the
 * core's `glass_recipe` reads them. What the app draws comes from the Look slice ([org.jellyfesh.logic.theme.LookStyle.glassRecipe]).
 */
fun previewRecipe(style: GlassStyle): GlassRecipe = with(Tokens.GlassStyles) {
    when (style) {
        GlassStyle.Standard -> GlassRecipe(standardAlpha, standardBlur, standardSat, null, 0)
        GlassStyle.Clear -> GlassRecipe(clearAlpha, clearBlur, clearSat, null, -1)
        GlassStyle.Frosted -> GlassRecipe(frostedAlpha, frostedBlur, frostedSat, null, 1)
        GlassStyle.Smoked -> GlassRecipe(smokedAlpha, smokedBlur, smokedSat, smoke.name, 0)
        GlassStyle.Milky -> GlassRecipe(milkyAlpha, milkyBlur, milkySat, milk.name, 2)
        GlassStyle.Deep -> GlassRecipe(deepAlpha, deepBlur, deepSat, deep.name, 1)
    }
}

/** The Fluid backdrop standing still, in the song's colours (or the field's), for the backdrop's picture. */
@Composable
fun FluidPreview(theme: ThemeSnapshot?, dark: Boolean) {
    val colors = Jf.colors
    val fallback = listOf(colors.sky, colors[Tokens.Field.aurora1], colors[Tokens.Field.aurora2], colors[Tokens.Field.aurora3])
        .map { it.toArgb() }
    val colours = Fluid.palette(theme?.fluid(dark).orEmpty(), fallback)
    Box(Modifier.fillMaxSize()) {
        FluidBackdrop(previewSpec, colours, moving = false)
    }
}

/** A still Flowing spec for previews: four glows where the core rests them. */
private val previewSpec = org.jellyfesh.logic.core.FluidSpec(
    FluidMotion.Flowing,
    listOf(
        glow(1, 0.20f, 0.22f, 0.62f),
        glow(2, 0.84f, 0.28f, 0.56f),
        glow(3, 0.26f, 0.86f, 0.58f),
        glow(0, 0.70f, 0.66f, 0.44f),
    ),
)

private fun glow(color: Int, x: Float, y: Float, radius: Float) =
    org.jellyfesh.logic.core.FluidGlow(color, x, y, radius, 28_000, 0f, 0f, 0f, 0f, 0f, emptyList())
