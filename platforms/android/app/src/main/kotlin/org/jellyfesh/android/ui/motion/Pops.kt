package org.jellyfesh.android.ui.motion

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.logic.motion.Turn

/** A shape that changes into another (play into pause): the one that goes shrinks and fades, the one that comes grows out of it. */
@Composable
internal fun <T> Morph(shown: T, modifier: Modifier = Modifier, content: @Composable (T) -> Unit) {
    val moves = Jf.effects.moves
    Switch(shown, { _, _ -> Turn(moves.morph, moves.morphOut) }, modifier, alignment = Alignment.Center, content = content)
}

/** A mark that is there while something is [on] (a tick, "downloaded"): it pops when that changes here, and is simply there in a page that comes. */
@Composable
internal fun Tick(on: Boolean, mark: @Composable () -> Unit) {
    val first = remember { on }
    var moved by remember { mutableStateOf(false) }
    if (on != first) moved = true
    if (on || moved) Pops(on, moved) { if (it) mark() }
}

/**
 * A heart, a tick, or another mark that is given and taken away: given, the new shape grows and springs back; taken
 * away, the old one shrinks first. Where nothing springs the two fade into each other.
 *
 * It costs a list nothing: until the person changes it here ([moved]) it is its [icon] and no more, and one that the
 * library says later is simply there.
 */
@Composable
internal fun Pops(on: Boolean, moved: Boolean, icon: @Composable (on: Boolean) -> Unit) {
    val before = remember { booleanArrayOf(on) }
    if (!moved) {
        before[0] = on
        icon(on)
        return
    }
    val moves = Jf.effects.moves
    val pop = moves.pop
    val scope = rememberCoroutineScope()
    val size = remember { Glide(1f) }
    var shown by remember { mutableStateOf(before[0]) }
    LaunchedEffect(on) {
        if (shown == on) return@LaunchedEffect
        if (pop == null || on) shown = on
        if (pop == null) return@LaunchedEffect
        size.go(scope, if (on) pop.scale else pop.away, pop.up) {
            shown = on
            size.go(scope, 1f, pop.back)
        }
    }
    if (pop == null) {
        Switch(shown, { _, _ -> Turn(moves.fade, moves.fade) }, alignment = Alignment.Center, content = icon)
        return
    }
    Box(
        Modifier.graphicsLayer {
            scaleX = size.value
            scaleY = size.value
        },
        contentAlignment = Alignment.Center,
    ) { icon(shown) }
}
