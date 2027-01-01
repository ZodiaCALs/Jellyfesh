package org.jellyfesh.android.ui.player

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.takesTaps
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.motion.Opens
import org.jellyfesh.android.ui.motion.Sheet
import org.jellyfesh.android.ui.motion.SheetBack
import org.jellyfesh.android.ui.motion.Switch
import org.jellyfesh.android.ui.motion.rememberSheetState
import org.jellyfesh.android.ui.settings.LyricsList
import org.jellyfesh.android.ui.settings.LyricsListContent
import org.jellyfesh.android.ui.settings.LyricsLookRows
import org.jellyfesh.android.ui.settings.rememberProSheets
import org.jellyfesh.android.ui.theme.IconKind
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.panelSurface
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.android.ui.theme.roundedTop
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.lyrics.LyricsLook
import org.jellyfesh.logic.motion.Side
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.tokens.Tokens

/** How wide the menu is beside the lyrics. */
private val MENU_WIDTH = 320.dp

/** How much of a phone's window it takes at most: the line being sung stays in sight over it. */
private const val MENU_HEIGHT = 0.5f

/** Where the lyrics' menu comes up, with the lyrics in sight. */
internal sealed interface LyricsMenuPlace {
    /** From a phone's lower edge. */
    data object Below : LyricsMenuPlace

    /** In a wide window, over the artwork beside the lyrics, which begin at [lyrics]. */
    data class Beside(val lyrics: Dp) : LyricsMenuPlace

    /** In a wide window the lyrics have to themselves, at its end. */
    data object AtEnd : LyricsMenuPlace
}

/**
 * Lyrics Look (ADR-0059; docs/ui.md, "The lyrics' menu, and words one by one"): how the lyrics look and how their words
 * light, beside the lyrics themselves, which follow every change at once. Everything is kept as it is chosen, so there is no
 * Keep and no Undo; without Jellyfesh Pro a weight or a colour opens the Pro sheet. Back, Esc, a tap outside and the button
 * again close it, and on a phone a finger that takes it down.
 */
@Composable
internal fun LyricsMenu(open: Boolean, state: CoreState, place: LyricsMenuPlace, onClose: () -> Unit) {
    // No dark behind it: what it changes is there. A tap closes it, and does nothing else.
    if (open) Box(Modifier.fillMaxSize().takesTaps(onClose))
    val title = stringResource(R.string.lyrics_look)
    if (place == LyricsMenuPlace.Below) {
        val down = rememberSheetState(open)
        SheetBack(open, down, onClose)
        BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
            val most = maxHeight * MENU_HEIGHT
            Sheet(open, down, onDown = onClose) {
                Column(
                    Modifier
                        .widthIn(max = 640.dp)
                        .fillMaxWidth()
                        .panelSurface(roundedTop(24.dp))
                        .takesTaps {}
                        .semantics { paneTitle = title }
                        .windowInsetsPadding(WindowInsets.navigationBars)
                        .imePadding()
                        .heightIn(max = most),
                ) {
                    Box(Modifier.align(Alignment.CenterHorizontally).padding(top = 12.dp, bottom = 4.dp).background(Jf.colors.lineStrong, RoundedCornerShape(2.dp)).padding(horizontal = 18.dp, vertical = 2.dp))
                    MenuPages(open, state)
                }
            }
        }
        return
    }
    BackHandler(open, onClose)
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val most = maxHeight - 24.dp
        // Halfway into the room between the artwork and the lyrics, or at the window's end.
        val at = when (place) {
            is LyricsMenuPlace.Beside -> Modifier.align(Alignment.TopStart).padding(start = (place.lyrics - 24.dp - MENU_WIDTH).coerceAtLeast(12.dp))
            else -> Modifier.align(Alignment.TopEnd).padding(end = 24.dp)
        }
        val shape = rounded(Tokens.Radius.rXl.dp)
        // It grows out of its corner at the button.
        val origin = TransformOrigin(if (LocalLayoutDirection.current == LayoutDirection.Rtl) 0f else 1f, 0f)
        Opens(open, Jf.effects.moves.popup, at, origin = origin) {
            // Room for its shadow inside the layer that fades it.
            Box(Modifier.padding(bottom = 24.dp)) {
                Column(Modifier.width(MENU_WIDTH).panelSurface(shape).clip(shape).takesTaps {}.semantics { paneTitle = title }.imePadding().heightIn(max = most)) { MenuPages(open, state) }
            }
        }
    }
}

/** The menu's rows, and in their place the list one of them opens, from which Back leads to them again. */
@Composable
private fun MenuPages(open: Boolean, state: CoreState) {
    val graph = LocalGraph.current
    val pro = rememberProSheets()
    val moves = Jf.effects.moves
    var list by remember { mutableStateOf<LyricsList?>(null) }
    var height by remember { mutableStateOf(0.dp) }
    val density = LocalDensity.current
    fun edit(change: Settings.() -> Settings) {
        graph.send(Command.SetSettings(state.settings.change()))
    }
    BackHandler(open && list != null) { list = null }
    Switch(
        list,
        { from, _ -> moves.section(if (from == null) Side.End else Side.Start) },
        // A list is as high as the rows it stands for: the menu does not change its size under the finger.
        Modifier.fillMaxWidth().heightIn(min = if (list == null) 0.dp else height).onSizeChanged { if (list == null) height = with(density) { it.height.toDp() } },
        key = { it ?: Unit },
    ) { shown ->
        if (shown == null) {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(top = 12.dp, bottom = 12.dp)) {
                JfText(stringResource(R.string.lyrics_look), Modifier.padding(horizontal = 16.dp, vertical = 4.dp).semantics { heading() }, JfType.heading)
                LyricsLookRows(state, menu = true, ::edit, open = { list = it }, allows = { pro.require(state.pro) })
                if (LyricsLook.differs(state.settings)) {
                    Box(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), contentAlignment = Alignment.CenterEnd) {
                        JfButton(stringResource(R.string.action_reset_defaults), { edit { LyricsLook.reset(this) } })
                    }
                }
            }
        } else {
            val scrolls = if (shown == LyricsList.Font) Modifier else Modifier.verticalScroll(rememberScrollState())
            Column(scrolls.padding(top = 8.dp, bottom = 12.dp)) {
                Row(Modifier.padding(start = 4.dp, end = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                    JfIconButton(R.drawable.ic_back, stringResource(R.string.action_back), { list = null }, kind = IconKind.Row)
                    JfText(stringResource(shown.title), Modifier.semantics { heading() }, JfType.heading, maxLines = 1)
                }
                LyricsListContent(shown, state, ::edit, { list = null }, fonts = Modifier)
            }
        }
    }
}
