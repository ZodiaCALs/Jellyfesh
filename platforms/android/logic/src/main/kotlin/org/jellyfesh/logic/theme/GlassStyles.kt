package org.jellyfesh.logic.theme

import org.jellyfesh.logic.core.GlassRecipe
import org.jellyfesh.logic.core.GlassStyle

/**
 * Glass styles on Android (ADR-0039, Jellyfesh Pro): the core's recipe (`LookSnapshot.glassRecipe`) over Misty's
 * grades. A grade's tint takes the recipe's own colour where it has one (Smoked, Milky, Deep: a theme colour), its
 * alpha × the recipe's before the Transparency setting, and its blur radius × the recipe's. Cloudy blurs without a
 * saturation step, so on Android the styles differ by tint and blur alone (docs/ui.md, "Allowed differences").
 */
object GlassStyles {
    /** Every style, in the order Settings lists them. */
    val ALL: List<GlassStyle> = GlassStyle.entries

    /** Whether choosing [style] needs Jellyfesh Pro: every style but Standard. */
    fun needsPro(style: GlassStyle): Boolean = style != GlassStyle.Standard

    /** A grade's tint alpha in the recipe, before the Transparency setting: at most 1. */
    fun alpha(gradeAlpha: Float, recipe: GlassRecipe): Float =
        ((if (gradeAlpha.isFinite()) gradeAlpha.coerceIn(0f, 1f) else 0f) * recipe.alpha).coerceIn(0f, 1f)

    /**
     * A grade's tint colour (ARGB) in the recipe: the recipe's own colour from [colour] (a theme lookup) with the
     * grade's scaled alpha, or the grade's colour with it.
     */
    fun tint(grade: Int, recipe: GlassRecipe, colour: (String) -> Int?): Int {
        val own = recipe.tint?.let(colour)
        val rgb = (own ?: grade) and 0xFFFFFF
        val alpha = alpha(((grade ushr 24) and 0xFF) / 255f, recipe)
        return (Math.round(alpha * 255f) shl 24) or rgb
    }

    /** A grade's blur radius in the recipe. */
    fun blur(gradeBlur: Float, recipe: GlassRecipe): Float = gradeBlur * recipe.blur
}
