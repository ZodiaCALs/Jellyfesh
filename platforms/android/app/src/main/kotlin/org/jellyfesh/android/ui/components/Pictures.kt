package org.jellyfesh.android.ui.components

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.isSimple
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.ImageBitmapConfig
import androidx.compose.ui.graphics.ImageShader
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.addOutline
import androidx.compose.ui.graphics.drawOutline
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.invalidateDraw
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp

/** A glyph from res/drawable (24-unit outline icons), tinted. Decorative unless [description]. */
@Composable
fun JfIcon(id: Int, tint: Color, modifier: Modifier = Modifier, size: Dp = 24.dp, description: String? = null) {
    val said = if (description == null) modifier else modifier.semantics {
        contentDescription = description
        role = Role.Image
    }
    Spacer(said.size(size).then(GlyphElement(glyph(id), tint)))
}

/**
 * An icon as everything that shows it shares it: painted once for each size as a mask, which each place tints. Compose's
 * own Image paints a picture of its own for every icon and puts it in a layer of its own, so a list that is flung would
 * make two of each for every row that comes in.
 */
internal class Glyph(private val painter: Painter) {
    private val masks = HashMap<Long, ImageBitmap>(4)

    /** The icon [px] pixels wide and high, as it is in the direction [scope] is read in. */
    fun mask(px: Int, scope: DrawScope): ImageBitmap {
        val key = px.toLong() shl 1 or if (scope.layoutDirection == LayoutDirection.Rtl) 1 else 0
        return masks.getOrPut(key) {
            ImageBitmap(px, px, ImageBitmapConfig.Alpha8).also { image ->
                val whole = Size(px.toFloat(), px.toFloat())
                // In a colour of ours: a vector that is only lines takes its own from the fill it does not have.
                CanvasDrawScope().draw(scope, scope.layoutDirection, Canvas(image), whole) { with(painter) { draw(whole, colorFilter = ColorFilter.tint(Color.Black)) } }
                image.prepareToDraw()
            }
        }
    }
}

/** The icons that were shown so far, for the density they were shown at. Used on the main thread alone. */
private val glyphs = HashMap<Long, Glyph>()

@Composable
private fun glyph(id: Int): Glyph {
    val key = id.toLong() shl 32 or (LocalDensity.current.density.toRawBits().toLong() and 0xffff_ffffL)
    return glyphs[key] ?: Glyph(painterResource(id)).also { glyphs[key] = it }
}

private data class GlyphElement(val glyph: Glyph, val tint: Color) : ModifierNodeElement<GlyphNode>() {
    override fun create() = GlyphNode(glyph, tint)

    override fun update(node: GlyphNode) = node.become(glyph, tint)
}

private class GlyphNode(private var glyph: Glyph, private var tint: Color) : Modifier.Node(), DrawModifierNode {
    private var filter = ColorFilter.tint(tint)

    // It asks for its own redraw, when something changed.
    override val shouldAutoInvalidate: Boolean get() = false

    fun become(glyph: Glyph, tint: Color) {
        if (glyph === this.glyph && tint == this.tint) return
        if (tint != this.tint) filter = ColorFilter.tint(tint)
        this.glyph = glyph
        this.tint = tint
        invalidateDraw()
    }

    override fun ContentDrawScope.draw() {
        val px = size.minDimension.toInt()
        if (px > 0) drawImage(glyph.mask(px, this), Offset(((size.width - px) / 2).toInt().toFloat(), ((size.height - px) / 2).toInt().toFloat()), colorFilter = filter)
        drawContent()
    }
}

/**
 * A cover cut to [shape], filling it from its middle, or [ground] where there is none yet: one thing that is drawn, without
 * a layer to cut it and another for the picture, of which every row of a list would have two more.
 */
internal fun Modifier.cover(image: ImageBitmap?, shape: Shape, ground: Color): Modifier = this then CoverElement(image, shape, ground)

private data class CoverElement(val image: ImageBitmap?, val shape: Shape, val ground: Color) : ModifierNodeElement<CoverNode>() {
    override fun create() = CoverNode(image, shape, ground)

    override fun update(node: CoverNode) = node.become(image, shape, ground)
}

private class CoverNode(private var image: ImageBitmap?, private var shape: Shape, private var ground: Color) : Modifier.Node(), DrawModifierNode {
    private var brush: Brush? = null
    private var outline: Outline? = null
    private var drawn = Size.Unspecified
    private var towards: LayoutDirection? = null

    // It asks for its own redraw, when something changed.
    override val shouldAutoInvalidate: Boolean get() = false

    fun become(image: ImageBitmap?, shape: Shape, ground: Color) {
        if (image === this.image && shape == this.shape && ground == this.ground) return
        if (image !== this.image) brush = null
        if (shape != this.shape) outline = null
        this.image = image
        this.shape = shape
        this.ground = ground
        invalidateDraw()
    }

    override fun ContentDrawScope.draw() {
        if (size != drawn || layoutDirection != towards) outline = null
        drawn = size
        towards = layoutDirection
        val outline = outline ?: shape.createOutline(size, layoutDirection, this).also { outline = it }
        val image = image
        // What shows through a picture, and what stands where there is none.
        if (image == null || image.hasAlpha) drawOutline(outline, ground)
        if (image != null && image.width > 0 && image.height > 0) picture(image, outline)
        drawContent()
    }

    /** The picture is the brush: it is as large as it takes to fill this, and its middle is this one's. */
    private fun DrawScope.picture(image: ImageBitmap, outline: Outline) {
        val fill = maxOf(size.width / image.width, size.height / image.height)
        val part = Size(size.width / fill, size.height / fill)
        val from = Offset((image.width - part.width) / 2f, (image.height - part.height) / 2f)
        val corner = when (outline) {
            is Outline.Rectangle -> CornerRadius.Zero
            is Outline.Rounded -> outline.roundRect.takeIf { it.isSimple }?.topLeftCornerRadius
            is Outline.Generic -> null
        }
        val brush = brush ?: ShaderBrush(ImageShader(image)).also { brush = it }
        withTransform({
            if (corner == null) clipPath(Path().apply { addOutline(outline) })
            scale(fill, fill, Offset.Zero)
            translate(-from.x, -from.y)
        }) { drawRoundRect(brush, from, part, if (corner == null) CornerRadius.Zero else CornerRadius(corner.x / fill, corner.y / fill)) }
    }
}
