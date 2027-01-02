package org.jellyfesh.android.ui

import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.SaveableStateHolder
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import java.util.concurrent.CancellationException
import org.jellyfesh.android.ui.motion.FlightLayer
import org.jellyfesh.android.ui.motion.LocalFlights
import org.jellyfesh.android.ui.motion.LocalParts
import org.jellyfesh.android.ui.motion.OpensState
import org.jellyfesh.android.ui.motion.Switch
import org.jellyfesh.android.ui.motion.SwitchState
import org.jellyfesh.android.ui.motion.rememberParts
import org.jellyfesh.android.ui.nav.LocalFocusReturns
import org.jellyfesh.android.ui.nav.LocalNav
import org.jellyfesh.android.ui.nav.LocalPageKey
import org.jellyfesh.android.ui.nav.pageKey
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.logic.motion.PageTurn
import org.jellyfesh.logic.motion.PageTurns
import org.jellyfesh.logic.motion.Turn
import org.jellyfesh.logic.motion.Way
import org.jellyfesh.logic.nav.NavState
import org.jellyfesh.logic.nav.Navigator
import org.jellyfesh.logic.nav.ReturnFocus
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.Tab

/** What keeps each page's scroll position and what was typed on it while another is shown. */
val LocalPageStates = staticCompositionLocalOf<SaveableStateHolder?> { null }

/** One page with its own state, which Back finds again with the focus where it was. */
@Composable
fun Page(tab: Tab, screen: Screen, content: @Composable () -> Unit) {
    val key = pageKey(tab, screen)
    val returns = LocalFocusReturns.current
    LocalPageStates.current?.SaveableStateProvider(key) {
        CompositionLocalProvider(LocalPageKey provides key, content = content)
        LaunchedEffect(key) { returns?.restore(key) }
    }
}

/** What counts as one page: a screen and how deep it lies, but Settings and a phone's Library change their sections in place. */
private data class PageId(val tab: Tab, val screen: Any, val depth: Int)

private object SECTIONS

/** Whether [screen] is one section of a page that stays while they change, each in a [Page] of its own. */
internal fun sectioned(screen: Screen, phone: Boolean): Boolean = screen is Screen.Settings || screen is Screen.Library && phone

private fun pageId(at: NavState, phone: Boolean): PageId = PageId(
    at.tab,
    if (sectioned(at.screen, phone)) SECTIONS else at.screen,
    at.stack.size,
)

/** How much of Back a finger shows that has gone all the way: the rest happens when it lets go. */
private const val HELD = 0.6f

/**
 * The pages, one at a time, each coming from where it is (docs/ui.md, "Movement"): a place from below or above, a page
 * opened from a cover out of that cover, and Back the other way. Over them flies the cover.
 */
@Composable
internal fun Pages(at: NavState, phone: Boolean, back: Boolean, modifier: Modifier = Modifier, content: @Composable (NavState) -> Unit) {
    val moves = Jf.effects.moves
    val look = Jf.look
    val flights = LocalFlights.current
    val flies = moves.flight != null
    fun turn(from: NavState, to: NavState): Turn = when (val turn = PageTurns.of(from, to, look, phone)) {
        is PageTurn.Place -> moves.place(turn.way)
        is PageTurn.Section -> moves.section(turn.side)
        PageTurn.Open -> if (flights?.open(key(from), key(to), ReturnFocus.keyOf(to.screen), flies) == true) moves.opened else moves.place(Way.Below)
        PageTurn.Back -> moves.back(flights?.back(key(from), key(to), flies) == true)
    }
    val state = remember { SwitchState(at, pageId(at, phone)) }
    BackGesture(back) { travels ->
        // The page under this one comes in with the finger, and the cover goes back with it.
        val under = (if (travels) Navigator.back(at) else null) ?: return@BackGesture null
        val turn = turn(at, under)
        HeldBack(
            move = { share ->
                state.peek(under, pageId(under, phone), turn, share)
                flights?.hold(share)
            },
            release = {
                state.release(turn)
                flights?.release()
            },
        )
    }
    Switch(at, ::turn, modifier, key = { pageId(it, phone) }, state = state) { page ->
        // The parts of a page that its cover opens rise one after another.
        val opened = remember { flights?.between?.page?.page == key(page) }
        CompositionLocalProvider(LocalParts provides rememberParts(opened)) { content(page) }
    }
    if (flights != null) FlightLayer(flights, staged = false)
}

private fun key(at: NavState): String = pageKey(at.tab, at.screen)

/** What a finger that goes back does to what it goes back from. */
internal class HeldBack(val move: (share: Float) -> Unit, val release: () -> Unit)

/**
 * Back by a gesture shows where it goes while the finger is on its way (Android 14 and later), and by a button goes at
 * once. [hold] says what follows the finger, or null where nothing travels.
 */
@Composable
private fun BackGesture(enabled: Boolean, hold: (travels: Boolean) -> HeldBack?) {
    val nav = LocalNav.current
    val travels by rememberUpdatedState(Jf.effects.moves.travels)
    val held by rememberUpdatedState(hold)
    PredictiveBackHandler(enabled) { progress ->
        var on: HeldBack? = null
        try {
            progress.collect { event ->
                val back = on ?: held(travels)?.also { on = it } ?: return@collect
                back.move(event.progress * HELD)
            }
            nav.back()
        } catch (stopped: CancellationException) {
            on?.release?.invoke()
            throw stopped
        }
    }
}

/** Now Playing goes back into the player with the finger, as it does when it closes. */
@Composable
internal fun NowPlayingBack(enabled: Boolean, state: OpensState) {
    val moves = Jf.effects.moves
    val flights = LocalFlights.current
    BackGesture(enabled) { travels ->
        if (!travels) return@BackGesture null
        flights?.stage(opens = false, flies = moves.flight != null)
        HeldBack(
            move = { share ->
                state.peek(moves.nowPlaying, share)
                flights?.holdStage(share)
            },
            release = {
                state.release(moves.nowPlaying)
                flights?.releaseStage()
            },
        )
    }
}
