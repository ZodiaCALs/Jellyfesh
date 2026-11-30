package org.jellyfesh.android.ui.nav

import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInRoot
import org.jellyfesh.logic.nav.FocusNote
import org.jellyfesh.logic.nav.FocusReturn
import org.jellyfesh.logic.nav.ReturnFocus
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.Tab

/** The key a page's state is kept under (AppRoot), and its place in [FocusReturns]. */
fun pageKey(tab: Tab, screen: Screen): String = "${tab.name}/$screen"

/** The page the composables below belong to. */
val LocalPageKey = staticCompositionLocalOf<String?> { null }

val LocalFocusReturns = staticCompositionLocalOf<FocusReturns?> { null }

/**
 * TalkBack's touch exploration is on: cards and rows that open pages take input focus even in
 * touch mode, so going back can move the screen reader's focus to the one that opened the page.
 */
val LocalTouchExploration = staticCompositionLocalOf { false }

/**
 * Back to a gallery (docs/ui.md, PRI-06; [ReturnFocus] decides): the cards and rows that open
 * pages are registered here, by page, while they are on screen. Opening a page notes its opener and
 * the one after it in reading order; Back focuses the opener again once its page is back (focus
 * brings it into view, with the focus ring under keys), else the next one, else the page's title.
 */
@Stable
class FocusReturns {
    private class Target(val requester: FocusRequester) {
        var coordinates: LayoutCoordinates? = null
    }

    private val pages = HashMap<String, LinkedHashMap<String, Target>>()
    private val titles = HashMap<String, FocusRequester>()
    private val notes = HashMap<String, FocusNote>()
    private val inUse = HashMap<String, String>()
    private var returning: String? = null

    /** The page whose title takes focus now: a title is focusable only then. */
    var titleWanted by mutableStateOf<String?>(null)
        private set

    internal fun register(page: String, key: String, requester: FocusRequester) {
        pages.getOrPut(page) { LinkedHashMap() }[key] = Target(requester)
    }

    internal fun unregister(page: String, key: String, requester: FocusRequester) {
        val targets = pages[page] ?: return
        if (targets[key]?.requester === requester) targets.remove(key)
        if (targets.isEmpty()) pages.remove(page)
    }

    internal fun placed(page: String, key: String, requester: FocusRequester, coordinates: LayoutCoordinates) {
        pages[page]?.get(key)?.takeIf { it.requester === requester }?.coordinates = coordinates
    }

    /** The card or row last pressed or focused on [page]: the opener of a page opened from its menu. */
    internal fun used(page: String, key: String) {
        inUse[page] = key
    }

    internal fun registerTitle(page: String, requester: FocusRequester) {
        titles[page] = requester
    }

    internal fun unregisterTitle(page: String, requester: FocusRequester) {
        if (titles[page] === requester) titles.remove(page)
    }

    internal fun titleDone(page: String) {
        if (titleWanted == page) titleWanted = null
    }

    /** [page] opens [screen]: notes its opener and the one after it. */
    fun leaving(page: String, screen: Screen) {
        val shown = pages[page].orEmpty().mapNotNull { (key, target) ->
            target.coordinates?.takeIf { it.isAttached }?.positionInRoot()?.let { ReturnFocus.Placed(key, it.x, it.y) }
        }
        val note = ReturnFocus.note(screen, ReturnFocus.readingOrder(shown), inUse[page])
        if (note != null) notes[page] = note else notes.remove(page)
    }

    /** Back went to [page]: [restore] focuses its opener as the page comes back. */
    fun returnedTo(page: String) {
        returning = page
    }

    /** As [page] enters: after Back, its opener takes focus (else the next one, else its title). */
    suspend fun restore(page: String) {
        if (returning != page) return
        returning = null
        val note = notes.remove(page)
        // The page's rows come in as its list lays out, its scroll position restored.
        repeat(WAIT_FRAMES) {
            withFrameNanos { }
            if (note != null && pages[page]?.containsKey(note.key) == true) {
                focus(page, note.key)
                return
            }
        }
        when (val target = ReturnFocus.target(note, pages[page]?.keys.orEmpty())) {
            is FocusReturn.Item -> focus(page, target.key)
            FocusReturn.Title -> {
                titleWanted = page
                withFrameNanos { }
                runCatching { titles[page]?.requestFocus() }
            }
        }
    }

    private fun focus(page: String, key: String) {
        runCatching { pages[page]?.get(key)?.requester?.requestFocus() }
    }

    private companion object {
        /** How long a page may take to lay its rows out again (about a fifth of a second). */
        const val WAIT_FRAMES = 12
    }
}

/**
 * A card or row that opens the page known by [key] ([ReturnFocus.keyOf]), or a song row: Back
 * focuses it again (PRI-06). Under TalkBack it takes input focus in touch mode too.
 */
@Composable
fun Modifier.returnFocus(key: String?): Modifier {
    val returns = LocalFocusReturns.current
    val page = LocalPageKey.current
    if (key == null || returns == null || page == null) return this
    val requester = remember { FocusRequester() }
    DisposableEffect(returns, page, key, requester) {
        returns.register(page, key, requester)
        onDispose { returns.unregister(page, key, requester) }
    }
    val touchExploration = LocalTouchExploration.current
    return this
        .focusRequester(requester)
        .onPlaced { returns.placed(page, key, requester, it) }
        .onFocusChanged { if (it.hasFocus) returns.used(page, key) }
        .pointerInput(page, key) {
            awaitEachGesture {
                awaitFirstDown(requireUnconsumed = false)
                returns.used(page, key)
            }
        }
        .then(if (touchExploration) Modifier.focusProperties { canFocus = true } else Modifier)
}

/** A page's title: focused when Back finds neither the card that opened the page nor the next one. */
@Composable
fun Modifier.returnFocusTitle(): Modifier {
    val returns = LocalFocusReturns.current
    val page = LocalPageKey.current
    if (returns == null || page == null) return this
    val requester = remember { FocusRequester() }
    DisposableEffect(returns, page, requester) {
        returns.registerTitle(page, requester)
        onDispose { returns.unregisterTitle(page, requester) }
    }
    var had by remember { mutableStateOf(false) }
    return this
        .focusRequester(requester)
        .onFocusChanged {
            if (it.isFocused) {
                had = true
            } else if (had) {
                had = false
                returns.titleDone(page)
            }
        }
        .then(if (returns.titleWanted == page) Modifier.focusable() else Modifier)
}
