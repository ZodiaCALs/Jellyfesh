package org.jellyfesh.android.ui.components

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventTimeoutCancellationException
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.PopupPositionProvider
import kotlinx.coroutines.delay
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.panelSurface
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.tokens.Tokens
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.platform.LocalLayoutDirection
import org.jellyfesh.android.ui.motion.Popover

/** Where a [Tip] shows: under its button, or beside it at its end. */
enum class TipSide { Below, End }

/** How long a mouse rests on a button before its name shows, and how long the name stays after a finger. */
private const val RESTS_MS = 500L
private const val STAYS_MS = 1_200L

/** Between the name and its button, and the room round the name for its shadow. */
private val TipGap = 4.dp
private val TipShadow = 8.dp

private enum class Pointing { Away, Rests, Holds }

/**
 * The name of a button that shows only an icon, as a small label: while a mouse rests on the button, and
 * while a finger holds it, which then chooses nothing. TalkBack reads the button's own description, so
 * the label is not for it.
 */
@Composable
fun Tip(name: String, side: TipSide, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val haptics = LocalHapticFeedback.current
    var pointing by remember { mutableStateOf(Pointing.Away) }
    var shown by remember { mutableStateOf(false) }
    var held by remember { mutableStateOf(false) }
    LaunchedEffect(pointing) {
        when (pointing) {
            Pointing.Rests -> {
                delay(RESTS_MS)
                shown = true
            }
            Pointing.Holds -> {
                held = true
                shown = true
            }
            Pointing.Away -> {
                if (held) delay(STAYS_MS)
                held = false
                shown = false
            }
        }
    }
    Box(
        modifier
            .pointerInput(Unit) {
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        if (event.changes.any { it.type != PointerType.Mouse }) continue
                        when (event.type) {
                            PointerEventType.Enter -> pointing = Pointing.Rests
                            PointerEventType.Exit, PointerEventType.Press -> pointing = Pointing.Away
                        }
                    }
                }
            }
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitPointerEvent(PointerEventPass.Initial).changes.first()
                    if (!down.pressed || down.type == PointerType.Mouse) return@awaitEachGesture
                    val holds = try {
                        withTimeout(viewConfiguration.longPressTimeoutMillis) {
                            while (true) {
                                val change = awaitPointerEvent(PointerEventPass.Initial).changes.first()
                                // Let go, or on its way to scroll what the button is in.
                                if (!change.pressed || (change.position - down.position).getDistance() > viewConfiguration.touchSlop) break
                            }
                        }
                        false
                    } catch (_: PointerEventTimeoutCancellationException) {
                        true
                    }
                    if (!holds) return@awaitEachGesture
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    pointing = Pointing.Holds
                    // The press ends here: letting go chooses nothing.
                    do {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        event.changes.forEach { it.consume() }
                    } while (event.changes.any { it.pressed })
                    pointing = Pointing.Away
                }
            },
    ) {
        content()
        val density = LocalDensity.current
        val end = LocalLayoutDirection.current == LayoutDirection.Ltr
        Popover(
            shown,
            remember(side, density) { with(density) { TipPlace(side, TipGap.roundToPx(), TipShadow.roundToPx()) } },
            if (side == TipSide.Below) TransformOrigin(0.5f, 0f) else TransformOrigin(if (end) 0f else 1f, 0.5f),
        ) {
            Box(Modifier.padding(TipShadow).clearAndSetSemantics {}) {
                JfText(
                    name,
                    Modifier.panelSurface(rounded(Tokens.Radius.rSm.dp), blur = false).padding(horizontal = 10.dp, vertical = 6.dp),
                    JfType.caption,
                    maxLines = 1,
                )
            }
        }
    }
}

/** Under the button in its middle, or at its end; inside the window. */
private class TipPlace(private val side: TipSide, private val gap: Int, private val shadow: Int) : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
        val x = when {
            side == TipSide.Below -> anchorBounds.left + (anchorBounds.width - popupContentSize.width) / 2
            layoutDirection == LayoutDirection.Ltr -> anchorBounds.right + gap - shadow
            else -> anchorBounds.left - gap + shadow - popupContentSize.width
        }
        val y = if (side == TipSide.Below) anchorBounds.bottom + gap - shadow else anchorBounds.top + (anchorBounds.height - popupContentSize.height) / 2
        return IntOffset(
            x.coerceIn(0, (windowSize.width - popupContentSize.width).coerceAtLeast(0)),
            y.coerceIn(0, (windowSize.height - popupContentSize.height).coerceAtLeast(0)),
        )
    }
}
