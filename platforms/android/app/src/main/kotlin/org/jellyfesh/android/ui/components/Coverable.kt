package org.jellyfesh.android.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.platform.LocalInputModeManager

/**
 * What can lie under something else (the pages under Now Playing, both under a sheet): while it is [covered] the
 * keyboard's focus passes it by, so Tab goes through what is on top and never where nobody sees it. What had the
 * focus keeps it, and has it again once it is seen.
 *
 * Compose gives its buttons no focus while the window is used by touch, and that is what a covered tree is told; so
 * nothing in it is composed again for this. Text fields take the focus at any time: theirs is [passedByWhileCovered].
 */
@Composable
fun Coverable(covered: Boolean, content: @Composable () -> Unit) {
    val real = LocalInputModeManager.current
    val around = LocalCovered.current
    val modes = remember(real, around) { CoverableModes(real, around) }
    SideEffect { modes.covered = covered }
    CompositionLocalProvider(LocalInputModeManager provides modes, LocalCovered provides modes, content = content)
}

/** For a text field: no focus while something lies over it ([Coverable]). */
@Composable
fun Modifier.passedByWhileCovered(): Modifier {
    val modes = LocalCovered.current ?: return this
    return focusProperties { if (modes.under) canFocus = false }
}

private val LocalCovered = staticCompositionLocalOf<CoverableModes?> { null }

private class CoverableModes(private val real: InputModeManager, private val around: CoverableModes?) : InputModeManager by real {
    var covered by mutableStateOf(false)

    /** Whether something lies over it, or over what it is in (a page, in the place Now Playing covers). */
    val under: Boolean get() = covered || around?.under == true

    // By touch it is so anyway: what follows the mode then does not follow the cover.
    override val inputMode: InputMode
        get() = if (real.inputMode == InputMode.Touch || covered) InputMode.Touch else real.inputMode
}
