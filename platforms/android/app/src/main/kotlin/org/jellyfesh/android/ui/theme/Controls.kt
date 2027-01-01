package org.jellyfesh.android.ui.theme

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.GraphicsLayerScope
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawOutline
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.inset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.node.LayoutModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.invalidatePlacement
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.JfIcon
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.passedByWhileCovered
import org.jellyfesh.android.ui.motion.Glide
import org.jellyfesh.android.ui.motion.REST_DP
import org.jellyfesh.android.ui.motion.rememberGlide
import org.jellyfesh.logic.motion.Moves
import org.jellyfesh.logic.seek.SeekGeometry
import org.jellyfesh.logic.seek.SeekKey
import org.jellyfesh.logic.seek.SliderKeys
import org.jellyfesh.tokens.Tokens
import org.jellyfesh.android.ui.motion.Tick

// Control style D as built in v0.0.4 (docs/design-controls.md, "v0.0.4: the controls as built"): a
// straight seek line with inline times (Media Player's ringed thumb with a mouse), the volume in its
// style, the switch, the sliders and the text field, and what every control shares: the press and the
// focus ring. The buttons are in Buttons.kt. Touch targets are at least 48 dp (PLT-09); the focus ring is
// Misty's (2 dp field, 4 dp accent).

/** The minimum touch target on Android (Misty PLT-09). */
val TouchTarget: Dp = 48.dp

/** A disabled control's opacity. */
const val DISABLED_ALPHA = 0.4f

/**
 * Makes a control a little smaller while it is held down (docs/ui.md, "Movement"). With an [alpha] under 1 it is faded
 * as well (a disabled button), in the same layer.
 */
@Composable
fun Modifier.pressScale(interaction: InteractionSource, alpha: Float = 1f): Modifier = this then PressElement(interaction, Jf.effects.moves, alpha)

private data class PressElement(val source: InteractionSource, val moves: Moves, val alpha: Float) : ModifierNodeElement<PressNode>() {
    override fun create() = PressNode(source, moves, alpha)

    override fun update(node: PressNode) = node.become(source, moves, alpha)
}

/** One layer and one listener: a press composes nothing, and a list's many buttons cost it little. */
private class PressNode(private var source: InteractionSource, private var moves: Moves, private var alpha: Float) : Modifier.Node(), LayoutModifierNode {
    private val held = Glide(1f)
    private var listening: Job? = null
    private val layer: GraphicsLayerScope.() -> Unit = {
        scaleX = held.value
        scaleY = held.value
        alpha = this@PressNode.alpha
    }

    override fun onAttach() = listen()

    override fun onDetach() {
        listening = null
        held.set(1f)
    }

    fun become(source: InteractionSource, moves: Moves, alpha: Float) {
        val other = source !== this.source
        val faded = alpha != this.alpha
        this.source = source
        this.moves = moves
        this.alpha = alpha
        if (other && isAttached) listen()
        if (faded && isAttached) invalidatePlacement()
    }

    private fun listen() {
        listening?.cancel()
        listening = coroutineScope.launch {
            var presses = 0
            source.interactions.collect { interaction ->
                when (interaction) {
                    is PressInteraction.Press -> if (presses++ == 0) held.go(coroutineScope, moves.pressScale, moves.press)
                    is PressInteraction.Release -> if (--presses <= 0) {
                        presses = 0
                        // A quick tap is over before it was drawn: it goes down whole, then back.
                        if (held.goal == 1f || held.value > (1f + moves.pressScale) / 2f) {
                            held.go(coroutineScope, moves.pressScale, moves.press) { back() }
                        } else {
                            back()
                        }
                    }
                    is PressInteraction.Cancel -> if (--presses <= 0) {
                        presses = 0
                        back()
                    }
                }
            }
        }
    }

    private fun back() = held.go(coroutineScope, 1f, moves.pressBack)

    override fun MeasureScope.measure(measurable: Measurable, constraints: Constraints): MeasureResult {
        val placeable = measurable.measure(constraints)
        return layout(placeable.width, placeable.height) { placeable.placeWithLayer(0, 0, layerBlock = layer) }
    }
}

/**
 * Misty's focus ring for keyboards, D-pads and switch access: 2 dp of field, then 4 dp of accent.
 * Drawn over the control, so a control that takes the focus keeps its size.
 */
@Composable
fun Modifier.focusRing(interaction: MutableInteractionSource, shape: androidx.compose.ui.graphics.Shape = CircleShape): Modifier {
    val focused by interaction.collectIsFocusedAsState()
    if (!focused) return this
    val colors = Jf.colors
    return drawWithContent {
        drawContent()
        drawFocusRing(shape, colors)
    }
}

/** The focus ring's two lines, inside the bounds. */
internal fun DrawScope.drawFocusRing(shape: androidx.compose.ui.graphics.Shape, colors: JfColors) {
    inset(1.dp.toPx()) { drawOutline(shape.createOutline(size, layoutDirection, this), colors.accentText, style = Stroke(2.dp.toPx())) }
    inset(3.dp.toPx()) { drawOutline(shape.createOutline(size, layoutDirection, this), colors.sky, style = Stroke(2.dp.toPx())) }
}

/**
 * The seek bar of v0.0.4 (docs/design-controls.md): a straight line with round caps and times at
 * both ends, the played part ink-90 over ink-30 (the caller passes `line-strong` on plain
 * surfaces). On touch it is 6 dp and thickens to 12 dp while dragged, with no thumb; with a mouse
 * it is 4 dp, 6 dp with a 14 dp ringed thumb on hover or focus, 8 dp while dragged (Media Player);
 * keys moving the focus get the mouse's look, so focus shows by the line, never a ring (v0.0.9).
 * Thickness and thumb change over dur-1 Fluid; nothing loops: [fraction] is read in the draw phase
 * and the ticker asks for a redraw only when the fill moves by a device pixel. TalkBack reads it as
 * a slider whose value is [valueText] ("1:23 of 3:45"). It takes keyboard focus: Left and Right
 * (mirrored right to left) step 5 s, Page Up and Page Down 30 s, Home and End go to the ends, each
 * through [onStep].
 */
@Composable
fun SeekBar(
    fraction: () -> Float,
    enabled: Boolean,
    dragging: Boolean,
    valueText: String,
    description: String,
    onDragStart: (Float) -> Unit,
    onDrag: (Float) -> Unit,
    onDragEnd: () -> Unit,
    onDragCancel: () -> Unit,
    onSeekTo: (Float) -> Unit,
    modifier: Modifier = Modifier,
    onStep: (SeekKey) -> Unit = {},
    rest: Color = Jf.colors.ink30,
    onWidthPx: (Int) -> Unit = {},
    leading: (@Composable RowScope.() -> Unit)? = null,
    trailing: (@Composable RowScope.() -> Unit)? = null,
) {
    val colors = Jf.colors
    val moves = Jf.effects.moves
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val interaction = remember { MutableInteractionSource() }
    val hovered by interaction.collectIsHoveredAsState()
    val focused by interaction.collectIsFocusedAsState()
    // A mouse hovering is a pointer screen (desktop mode), and so are keys moving the focus (out of
    // touch mode): there focus thickens the line and shows its thumb, never a focus ring (v0.0.9).
    // Fingers get the touch variant.
    val touch = SeekGeometry.touchLook(hovered, keyboard = LocalInputModeManager.current.inputMode == InputMode.Keyboard)
    val state = SeekGeometry.state(dragging, hovered, focused)
    val thickness = rememberGlide(SeekGeometry.thickness(state, touch), moves.swell, REST_DP)
    val thumb = rememberGlide(if (SeekGeometry.showsThumb(state, touch) && enabled) 1f else 0f, moves.swell)
    val played = colors.ink90
    val ring = colors.glassEdge
    val currentFraction by rememberUpdatedState(fraction)
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        leading?.invoke(this)
        var widthPx by remember { mutableFloatStateOf(1f) }
        val density = androidx.compose.ui.platform.LocalDensity.current.density
        fun at(x: Float): Float = SeekGeometry.fractionAt(x / density, widthPx / density, touch, rtl)
        Box(
            Modifier
                .weight(1f)
                .height(TouchTarget)
                .onSizeChanged {
                    widthPx = it.width.toFloat().coerceAtLeast(1f)
                    onWidthPx(SeekGeometry.steps(widthPx, touch = true, density = density))
                }
                .hoverable(interaction)
                .onKeyEvent { event ->
                    if (!enabled || event.type != KeyEventType.KeyDown) return@onKeyEvent false
                    val step = seekKey(event.key, rtl) ?: return@onKeyEvent false
                    onStep(step)
                    true
                }
                .focusable(enabled, interaction)
                .semantics {
                    contentDescription = description
                    stateDescription = valueText
                    progressBarRangeInfo = ProgressBarRangeInfo(currentFraction().coerceIn(0f, 1f), 0f..1f)
                    if (enabled) {
                        setProgress { target ->
                            onSeekTo(target.coerceIn(0f, 1f))
                            true
                        }
                    }
                }
                .then(
                    if (!enabled) {
                        Modifier
                    } else {
                        Modifier
                            .pointerInput(touch) {
                                detectTapGestures { onSeekTo(at(it.x)) }
                            }
                            .pointerInput(touch) {
                                detectHorizontalDragGestures(
                                    onDragStart = { onDragStart(at(it.x)) },
                                    onDragEnd = onDragEnd,
                                    onDragCancel = onDragCancel,
                                    onHorizontalDrag = { change, _ -> onDrag(at(change.position.x)) },
                                )
                            }
                    },
                ),
            contentAlignment = Alignment.Center,
        ) {
            Canvas(Modifier.fillMaxWidth().height(24.dp)) {
                val f = currentFraction().coerceIn(0f, 1f)
                drawSeekLine(f, thickness.value.dp.toPx(), SeekGeometry.inset(touch).dp.toPx(), rtl, played, rest)
                if (thumb.value > 0f) {
                    val x = SeekGeometry.thumbCentre(f, size.width / density, touch, rtl).dp.toPx()
                    drawHoverThumb(x, (SeekGeometry.THUMB / 2f).dp.toPx() * (0.6f + 0.4f * thumb.value), thumb.value, played, ring)
                }
            }
        }
        trailing?.invoke(this)
    }
}

/** One keyboard step of the volume line. */
private const val VOLUME_STEP = 0.05f

/** The seek bar's keys: Left and Right (mirrored right to left), Page Down and Page Up, Home and End. */
private fun seekKey(key: Key, rtl: Boolean): SeekKey? = when (key) {
    Key.DirectionLeft -> if (rtl) SeekKey.Forward else SeekKey.Back
    Key.DirectionRight -> if (rtl) SeekKey.Back else SeekKey.Forward
    Key.PageDown -> SeekKey.PageBack
    Key.PageUp -> SeekKey.PageForward
    Key.MoveHome -> SeekKey.Start
    Key.MoveEnd -> SeekKey.End
    else -> null
}

/** The straight line: the whole track in [rest], the played part in [played], round caps. */
private fun DrawScope.drawSeekLine(f: Float, thickness: Float, inset: Float, rtl: Boolean, played: Color, rest: Color) {
    val cy = size.height / 2f
    val length = (size.width - 2 * inset).coerceAtLeast(0f)
    drawLine(rest, Offset(inset, cy), Offset(inset + length, cy), thickness, StrokeCap.Round)
    val end = f * length
    if (end <= 0f) return
    val from = if (rtl) size.width - inset else inset
    val to = if (rtl) from - end else from + end
    drawLine(played, Offset(from, cy), Offset(to, cy), thickness, StrokeCap.Round)
}

/** The hover thumb: ink-90 with a glass-edge ring and a soft shadow (shadow-1). */
private fun DrawScope.drawHoverThumb(x: Float, radius: Float, alpha: Float, fill: Color, ring: Color) {
    val cy = size.height / 2f
    drawCircle(Color.Black.copy(alpha = 0.16f * alpha), radius + 1.dp.toPx(), Offset(x, cy + 1.dp.toPx()))
    drawCircle(fill.copy(alpha = fill.alpha * alpha), radius, Offset(x, cy))
    drawCircle(ring.copy(alpha = ring.alpha * alpha), radius - 1.dp.toPx(), Offset(x, cy), style = Stroke(2.dp.toPx()))
}

/**
 * The volume in the seek bar's style: the same straight line between two speaker glyphs (the low
 * one mutes), thickening while it is dragged, with the thumb when a mouse hovers it or it has
 * keyboard focus. Left and Right step 5 % (mirrored right to left), Home and End go to the ends.
 */
@Composable
fun VolumeBar(
    volume: Float,
    muted: Boolean,
    description: String,
    valueText: String,
    muteDescription: String?,
    onVolume: (Float) -> Unit,
    onVolumeEnd: () -> Unit,
    onToggleMute: (() -> Unit)?,
    modifier: Modifier = Modifier,
    line: Boolean = true,
) {
    val colors = Jf.colors
    // Without its line (a narrow player bar) only the mute button is left, and nothing for a
    // remote device, which has no mute.
    if (!line) {
        if (muteDescription != null && onToggleMute != null) {
            JfIconButton(R.drawable.ic_volume_low, muteDescription, onToggleMute, modifier, IconKind.Bar, tint = colors.ink50)
        }
        return
    }
    val moves = Jf.effects.moves
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val shown = if (muted) 0f else volume.coerceIn(0f, 1f)
    val interaction = remember { MutableInteractionSource() }
    val hovered by interaction.collectIsHoveredAsState()
    val focused by interaction.collectIsFocusedAsState()
    var dragging by remember { mutableStateOf(false) }
    // As the seek bar: keyboard focus thickens the line and shows its thumb, never a focus ring.
    val touch = SeekGeometry.touchLook(hovered, keyboard = LocalInputModeManager.current.inputMode == InputMode.Keyboard)
    val state = SeekGeometry.state(dragging, hovered, focused)
    val thickness = rememberGlide(SeekGeometry.thickness(state, touch), moves.swell, REST_DP)
    val thumb = rememberGlide(if (SeekGeometry.showsThumb(state, touch)) 1f else 0f, moves.swell)
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        if (muteDescription != null && onToggleMute != null) {
            JfIconButton(R.drawable.ic_volume_low, muteDescription, onToggleMute, kind = IconKind.Bar, tint = colors.ink50)
        } else {
            // A remote device has no mute: the low glyph only marks the line's quiet end.
            JfIcon(R.drawable.ic_volume_low, colors.ink50, Modifier.padding(horizontal = 11.dp), size = 18.dp)
        }
        var widthPx by remember { mutableFloatStateOf(1f) }
        val density = androidx.compose.ui.platform.LocalDensity.current.density
        fun at(x: Float): Float = SeekGeometry.fractionAt(x / density, widthPx / density, touch, rtl)
        Box(
            Modifier
                .weight(1f)
                .height(TouchTarget)
                .onSizeChanged { widthPx = it.width.toFloat().coerceAtLeast(1f) }
                .hoverable(interaction)
                .onKeyEvent { event ->
                    if (event.type != KeyEventType.KeyDown) return@onKeyEvent false
                    val target = when (event.key) {
                        Key.DirectionLeft -> shown + if (rtl) VOLUME_STEP else -VOLUME_STEP
                        Key.DirectionRight -> shown + if (rtl) -VOLUME_STEP else VOLUME_STEP
                        Key.MoveHome -> 0f
                        Key.MoveEnd -> 1f
                        else -> return@onKeyEvent false
                    }
                    onVolume(target.coerceIn(0f, 1f))
                    onVolumeEnd()
                    true
                }
                .focusable(true, interaction)
                .semantics {
                    contentDescription = description
                    stateDescription = valueText
                    progressBarRangeInfo = ProgressBarRangeInfo(shown, 0f..1f)
                    setProgress {
                        onVolume(it.coerceIn(0f, 1f))
                        onVolumeEnd()
                        true
                    }
                }
                .pointerInput(touch) {
                    detectTapGestures {
                        onVolume(at(it.x))
                        onVolumeEnd()
                    }
                }
                .pointerInput(touch) {
                    detectHorizontalDragGestures(
                        onDragStart = { dragging = true },
                        onDragEnd = {
                            dragging = false
                            onVolumeEnd()
                        },
                        onDragCancel = {
                            dragging = false
                            onVolumeEnd()
                        },
                        onHorizontalDrag = { change, _ -> onVolume(at(change.position.x)) },
                    )
                },
            contentAlignment = Alignment.Center,
        ) {
            Canvas(Modifier.fillMaxWidth().height(24.dp)) {
                drawSeekLine(shown, thickness.value.dp.toPx(), SeekGeometry.inset(touch).dp.toPx(), rtl, colors.ink90, colors.ink30)
                if (thumb.value > 0f) {
                    val x = SeekGeometry.thumbCentre(shown, size.width / density, touch, rtl).dp.toPx()
                    drawHoverThumb(x, (SeekGeometry.THUMB / 2f).dp.toPx() * (0.6f + 0.4f * thumb.value), thumb.value, colors.ink90, colors.glassEdge)
                }
            }
        }
        JfIcon(R.drawable.ic_volume_high, colors.ink50, Modifier.padding(horizontal = 11.dp), size = 18.dp)
    }
}

/**
 * The mini-player's progress (v0.0.4): a straight 2 dp line along the capsule's bottom edge,
 * inset by its corners ([inset]: player.mini-radius, or the Luminous pill's round ends), read in
 * the draw phase so it redraws without recomposing. Decorative: the capsule's button carries the
 * state for TalkBack.
 */
@Composable
fun MiniProgressLine(fraction: () -> Float, modifier: Modifier = Modifier, inset: Dp = SeekGeometry.MINI_RADIUS.dp) {
    val colors = Jf.colors
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    Canvas(modifier.fillMaxWidth().height(SeekGeometry.MINI_PROGRESS.dp)) {
        val inset = inset.toPx()
        val cy = size.height / 2f
        val length = (size.width - 2 * inset).coerceAtLeast(0f)
        drawLine(colors.ink10, Offset(inset, cy), Offset(inset + length, cy), size.height, StrokeCap.Round)
        val end = fraction().coerceIn(0f, 1f) * length
        if (end > 0f) {
            val from = if (rtl) size.width - inset else inset
            drawLine(colors.ink90, Offset(from, cy), Offset(if (rtl) from - end else from + end, cy), size.height, StrokeCap.Round)
        }
    }
}

/**
 * The playing row's level glyph (after Apple Music): three bars that move only while music plays
 * and stand still when paused or with reduced motion (the infinite transition then never starts).
 * The bars' heights are read while drawing, so a frame of their movement redraws the glyph without
 * composing its row again (ADR-0045: no recomposition on every frame, during a switch either).
 */
@Composable
fun LevelGlyph(running: Boolean, modifier: Modifier = Modifier, tint: Color = Jf.colors.accentText) {
    val moving = running && !Jf.effects.reduceMotion
    val rests = floatArrayOf(0.55f, 0.95f, 0.7f)
    val bars = if (moving) {
        val transition = rememberInfiniteTransition(label = "level")
        listOf(420, 580, 500).mapIndexed { i, period ->
            transition.animateFloat(0.25f, rests[i], infiniteRepeatable(tween(period, easing = JfMotion.Fluid), RepeatMode.Reverse), label = "bar$i")
        }
    } else {
        null
    }
    Canvas(modifier.size(width = 13.dp, height = 14.dp).clearAndSetSemantics {}) {
        val bar = 3.dp.toPx()
        val gap = 2.dp.toPx()
        for (i in rests.indices) {
            val height = size.height * (bars?.get(i)?.value ?: rests[i])
            drawRoundRect(tint, Offset(i * (bar + gap), size.height - height), Size(bar, height), CornerRadius(bar / 2f))
        }
    }
}

/** An on/off switch drawn in the theme (no Material): accent track when on. Its knob slides, and the track's colour goes with it. */
@Composable
fun JfSwitch(checked: Boolean, onCheckedChange: (Boolean) -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val colors = Jf.colors
    val moves = Jf.effects.moves
    val interaction = remember { MutableInteractionSource() }
    val position = rememberGlide(if (checked) 1f else 0f, moves.slide)
    val on = rememberGlide(if (checked) 1f else 0f, moves.tint)
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    Box(
        modifier
            .size(TouchTarget)
            .toggleable(checked, interaction, indication = null, enabled = enabled, role = Role.Switch, onValueChange = onCheckedChange)
            .graphicsLayer { alpha = if (enabled) 1f else DISABLED_ALPHA },
        // At the end of its target: under one another, switches and buttons end at the same line.
        contentAlignment = Alignment.CenterEnd,
    ) {
        Canvas(Modifier.size(width = 46.dp, height = 28.dp).focusRing(interaction)) {
            drawRoundRect(lerp(colors.lineStrong, colors.accent, on.value), cornerRadius = CornerRadius(size.height / 2f))
            val r = size.height / 2f - 3.dp.toPx()
            val p = if (rtl) 1f - position.value else position.value
            val cx = size.height / 2f + p * (size.width - size.height)
            drawCircle(lerp(colors.cloud, colors.onAccent, on.value), r, Offset(cx, size.height / 2f))
        }
    }
}

/** The round mark of a choice among several: a ring, filled with the accent from its middle while [on]. The row it is in chooses it. */
@Composable
fun RadioMark(on: Boolean, modifier: Modifier = Modifier) {
    val colors = Jf.colors
    val fill = rememberGlide(if (on) 1f else 0f, Jf.effects.moves.slide)
    Canvas(modifier.size(22.dp)) {
        val line = 1.5.dp.toPx()
        drawCircle(lerp(colors.lineStrong, colors.accent, fill.value.coerceIn(0f, 1f)), size.minDimension / 2 - line / 2, style = Stroke(line))
        drawCircle(colors.accent, (5.5.dp.toPx() * fill.value).coerceAtLeast(0f))
    }
}

/** The mark of a checkbox: a small rounded square, filled with the accent and ticked while [on]. The row it is in switches it. */
@Composable
fun CheckMark(on: Boolean, modifier: Modifier = Modifier) {
    val colors = Jf.colors
    val shape = RoundedCornerShape(6.dp)
    Box(
        modifier.size(22.dp).then(if (on) Modifier.background(colors.accent, shape) else Modifier.border(1.5.dp, colors.lineStrong, shape)),
        contentAlignment = Alignment.Center,
    ) {
        Tick(on) { JfIcon(R.drawable.ic_check, colors.onAccent, size = 16.dp) }
    }
}

/**
 * A horizontal slider: the value between [range], snapped to [step] when it is above zero.
 * [onChange] follows the finger; [onChangeFinished] marks the end of a drag or tap. With the keyboard Left and Right
 * (mirrored right to left) go a step, Page Up and Page Down ten, Home and End to the ends. A second tap after the first
 * gives [resting], the value it was designed with, where it has one.
 */
@Composable
fun JfSlider(
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    onChange: (Float) -> Unit,
    description: String,
    valueText: String,
    modifier: Modifier = Modifier,
    step: Float = 0f,
    enabled: Boolean = true,
    onChangeFinished: () -> Unit = {},
    track: Brush? = null,
    resting: Float? = null,
) {
    val colors = Jf.colors
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val span = (range.endInclusive - range.start).takeIf { it > 0f } ?: 1f
    val fraction = ((value - range.start) / span).coerceIn(0f, 1f)
    val interaction = remember { MutableInteractionSource() }
    val modes = LocalInputModeManager.current
    val current by rememberUpdatedState(value)
    val change by rememberUpdatedState(onChange)
    val finished by rememberUpdatedState(onChangeFinished)
    var widthPx by remember { mutableFloatStateOf(1f) }
    fun valueAt(x: Float): Float {
        val f = ((if (rtl) widthPx - x else x) / widthPx).coerceIn(0f, 1f)
        val raw = range.start + f * span
        return if (step > 0f) (Math.round((raw - range.start) / step) * step + range.start).coerceIn(range) else raw
    }
    Box(
        modifier
            .fillMaxWidth()
            .height(TouchTarget)
            .graphicsLayer { alpha = if (enabled) 1f else DISABLED_ALPHA }
            .onSizeChanged { widthPx = it.width.toFloat().coerceAtLeast(1f) }
            .onKeyEvent { event ->
                if (!enabled || event.type != KeyEventType.KeyDown) return@onKeyEvent false
                val key = seekKey(event.key, rtl) ?: return@onKeyEvent false
                change(SliderKeys.to(key, current, range, if (step > 0f) step else span / 20))
                finished()
                true
            }
            .focusRing(interaction)
            // As the buttons: no place for the focus while the window is used by touch, or while something lies over it.
            .focusProperties { canFocus = modes.inputMode != InputMode.Touch }
            .focusable(enabled, interaction)
            .semantics {
                contentDescription = description
                stateDescription = valueText
                progressBarRangeInfo = ProgressBarRangeInfo(value, range, if (step > 0f) ((span / step).roundToInt() - 1).coerceAtLeast(0) else 0)
                if (enabled) {
                    setProgress {
                        onChange(it.coerceIn(range))
                        onChangeFinished()
                        true
                    }
                }
            }
            .then(
                if (!enabled) {
                    Modifier
                } else {
                    Modifier
                        .pointerInput(range, step, resting) {
                            // A tap counts at once, so nobody waits to see whether another one follows it.
                            var last = Long.MIN_VALUE / 2
                            detectTapGestures {
                                val now = System.currentTimeMillis()
                                val again = resting != null && now - last < viewConfiguration.doubleTapTimeoutMillis
                                last = if (again) Long.MIN_VALUE / 2 else now
                                change(if (again && resting != null) resting else valueAt(it.x))
                                finished()
                            }
                        }
                        .pointerInput(range, step) {
                            detectHorizontalDragGestures(
                                onDragEnd = { finished() },
                                onDragCancel = { finished() },
                                onHorizontalDrag = { drag, _ -> change(valueAt(drag.position.x)) },
                            )
                        }
                },
            ),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.fillMaxWidth().height(24.dp)) {
            val h = 4.dp.toPx()
            val cy = size.height / 2f
            val r = 10.dp.toPx()
            val usable = size.width - 2 * r
            if (track != null) {
                drawRoundRect(track, Offset(r, cy - h), Size(usable, 2 * h), CornerRadius(h))
            } else {
                drawRoundRect(colors.lineStrong, Offset(r, cy - h / 2), Size(usable, h), CornerRadius(h / 2))
                val filled = fraction * usable
                val left = if (rtl) r + usable - filled else r
                drawRoundRect(colors.accent, Offset(left, cy - h / 2), Size(filled, h), CornerRadius(h / 2))
            }
            val x = r + (if (rtl) 1f - fraction else fraction) * usable
            drawCircle(Color.Black.copy(alpha = 0.16f), r + 1.dp.toPx(), Offset(x, cy + 1.dp.toPx()))
            drawCircle(colors.cloud, r, Offset(x, cy))
            drawCircle(colors.lineStrong, r, Offset(x, cy), style = Stroke(1.dp.toPx()))
        }
    }
}

/** A vertical slider for one EQ band: up is louder. */
@Composable
fun VerticalBandSlider(
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    step: Float,
    onChange: (Float) -> Unit,
    onChangeFinished: () -> Unit,
    description: String,
    valueText: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val colors = Jf.colors
    val span = range.endInclusive - range.start
    val fraction = ((value - range.start) / span).coerceIn(0f, 1f)
    var heightPx by remember { mutableFloatStateOf(1f) }
    fun valueAt(y: Float): Float {
        val f = (1f - y / heightPx).coerceIn(0f, 1f)
        return (Math.round(f * span / step) * step + range.start).coerceIn(range)
    }
    Box(
        modifier
            .width(TouchTarget)
            .graphicsLayer { alpha = if (enabled) 1f else DISABLED_ALPHA }
            .onSizeChanged { heightPx = it.height.toFloat().coerceAtLeast(1f) }
            .semantics {
                contentDescription = description
                stateDescription = valueText
                progressBarRangeInfo = ProgressBarRangeInfo(value, range, ((span / step).roundToInt() - 1).coerceAtLeast(0))
                if (enabled) {
                    setProgress {
                        onChange(it.coerceIn(range))
                        onChangeFinished()
                        true
                    }
                }
            }
            .then(
                if (!enabled) {
                    Modifier
                } else {
                    Modifier
                        .pointerInput(range, step) {
                            detectTapGestures {
                                onChange(valueAt(it.y))
                                onChangeFinished()
                            }
                        }
                        .pointerInput(range, step) {
                            detectVerticalDragGestures(
                                onDragEnd = onChangeFinished,
                                onDragCancel = onChangeFinished,
                                onVerticalDrag = { change, _ -> onChange(valueAt(change.position.y)) },
                            )
                        }
                },
            ),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.width(24.dp).padding(vertical = 10.dp).fillMaxHeight()) {
            val w = 4.dp.toPx()
            val cx = size.width / 2f
            drawRoundRect(colors.lineStrong, Offset(cx - w / 2, 0f), Size(w, size.height), CornerRadius(w / 2))
            val zero = size.height * (1f - ((0f - range.start) / span).coerceIn(0f, 1f))
            val y = size.height * (1f - fraction)
            drawRoundRect(colors.accent, Offset(cx - w / 2, minOf(y, zero)), Size(w, kotlin.math.abs(zero - y)), CornerRadius(w / 2))
            val r = 9.dp.toPx()
            drawCircle(colors.cloud, r, Offset(cx, y))
            drawCircle(colors.lineStrong, r, Offset(cx, y), style = Stroke(1.dp.toPx()))
        }
    }
}

/**
 * A text field drawn in the theme: label above (with [labelNote], such as "Optional", at its end),
 * a quiet filled box, masked when [secret]; [minLines] above 1 makes it a box of several lines. [onLeave]
 * hears that the person is done with it: the focus went on, the keyboard's Done, or the field itself went.
 */
@Composable
fun JfTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    placeholder: String? = null,
    secret: Boolean = false,
    keyboard: KeyboardType = KeyboardType.Text,
    error: String? = null,
    singleLine: Boolean = true,
    supporting: String? = null,
    labelNote: String? = null,
    minLines: Int = 1,
    autoCorrect: Boolean = true,
    onLeave: (() -> Unit)? = null,
    /** What the keyboard's key at the end does: on to the next field, or [onGo], which Return does too. */
    next: Boolean = false,
    onGo: (() -> Unit)? = null,
    /** What the system's password manager may fill in, and keep. */
    fills: ContentType? = null,
    /** A button at its end. */
    trailing: (@Composable () -> Unit)? = null,
) {
    val colors = Jf.colors
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val leave by rememberUpdatedState(onLeave)
    var entered by remember { mutableStateOf(false) }
    DisposableEffect(Unit) { onDispose { if (entered) leave?.invoke() } }
    val focus = LocalFocusManager.current
    val shape = rounded(Tokens.Radius.rMd.dp)
    val spoken = listOfNotNull(label, labelNote).joinToString(", ")
    androidx.compose.foundation.layout.Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            JfText(label, style = JfType.label, color = colors.ink70, modifier = Modifier.weight(1f, fill = false))
            if (labelNote != null) JfText(labelNote, style = JfType.caption, color = colors.ink50, maxLines = 1)
        }
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = singleLine && minLines <= 1,
            minLines = if (singleLine && minLines <= 1) 1 else minLines.coerceAtLeast(1),
            textStyle = JfType.body.copy(color = colors.ink90),
            cursorBrush = androidx.compose.ui.graphics.SolidColor(colors.accentText),
            visualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None,
            keyboardOptions = KeyboardOptions(
                keyboardType = if (secret) KeyboardType.Password else keyboard,
                autoCorrectEnabled = autoCorrect && !secret && keyboard == KeyboardType.Text,
                imeAction = when {
                    onGo != null -> ImeAction.Go
                    next -> ImeAction.Next
                    onLeave != null -> ImeAction.Done
                    else -> ImeAction.Unspecified
                },
            ),
            keyboardActions = when {
                onGo != null -> KeyboardActions(onGo = { onGo() })
                onLeave != null -> KeyboardActions(onDone = { focus.clearFocus() })
                else -> KeyboardActions.Default
            },
            interactionSource = interaction,
            modifier = Modifier
                .fillMaxWidth()
                .passedByWhileCovered()
                .onFocusChanged {
                    if (it.isFocused) {
                        entered = true
                    } else if (entered) {
                        entered = false
                        leave?.invoke()
                    }
                }
                .semantics {
                    contentDescription = spoken
                    if (fills != null) contentType = fills
                },
            decorationBox = { inner ->
                Row(
                    Modifier
                        .fillMaxWidth()
                        .heightIn(min = TouchTarget)
                        .background(colors.fill, shape)
                        .border(if (focused) 2.dp else 1.dp, if (error != null) colors.danger else if (focused) colors.accentText else colors.line, shape),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        Modifier.weight(1f).heightIn(min = TouchTarget).padding(start = 14.dp, end = if (trailing == null) 14.dp else 0.dp, top = 12.dp, bottom = 12.dp),
                        contentAlignment = if (minLines > 1) Alignment.TopStart else Alignment.CenterStart,
                    ) {
                        if (value.isEmpty() && placeholder != null) JfText(placeholder, style = JfType.body, color = colors.ink50, maxLines = 1)
                        inner()
                    }
                    trailing?.invoke()
                }
            },
        )
        when {
            error != null -> JfText(error, style = JfType.caption, color = colors.danger)
            supporting != null -> JfText(supporting, style = JfType.caption, color = colors.ink50)
        }
    }
}

/** The Pro badge, as the Mac's: "Pro" in 10 sp bold accent text on an accent-soft capsule. */
@Composable
fun ProBadge(modifier: Modifier = Modifier) {
    val colors = Jf.colors
    val name = androidx.compose.ui.res.stringResource(org.jellyfesh.android.R.string.pro_badge)
    Box(
        modifier
            .background(colors.accentSoft, CircleShape)
            .padding(horizontal = 6.dp, vertical = 1.dp)
            .semantics { contentDescription = "Jellyfesh Pro" },
    ) {
        JfText(name, style = JfType.style(10f, 1.3f, 700), color = colors.accentText, maxLines = 1)
    }
}

/** The badge of a source: Official (accent) or Community · unofficial (warning). */
@Composable
fun Badge(text: String, warning: Boolean, modifier: Modifier = Modifier) {
    val colors = Jf.colors
    val fg = if (warning) colors.warning else colors.accentText
    Box(
        modifier
            .background(if (warning) colors.fill else colors.accentSoft, CircleShape)
            .border(1.dp, if (warning) colors.line else Color.Transparent, CircleShape)
            .padding(horizontal = 8.dp, vertical = 2.dp),
    ) {
        JfText(text, style = JfType.micro, color = fg, maxLines = 1)
    }
}
