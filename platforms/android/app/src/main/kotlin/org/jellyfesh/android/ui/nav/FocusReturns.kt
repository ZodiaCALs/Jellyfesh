package org.jellyfesh.android.ui.nav

import androidx.compose.foundation.focusable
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
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.focus.FocusEventModifierNode
import androidx.compose.ui.focus.FocusRequesterModifierNode
import androidx.compose.ui.focus.FocusState
import androidx.compose.ui.focus.requestFocus
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.changedToDownIgnoreConsumed
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.PointerInputModifierNode
import androidx.compose.ui.node.requireLayoutCoordinates
import androidx.compose.ui.unit.IntSize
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
    private val pages = HashMap<String, LinkedHashMap<String, ReturnFocusNode>>()
    private val titles = HashMap<String, FocusRequester>()
    private val notes = HashMap<String, FocusNote>()
    private val inUse = HashMap<String, String>()
    private var returning: String? = null

    /** The page whose title takes focus now: a title is focusable only then. */
    var titleWanted by mutableStateOf<String?>(null)
        private set

    internal fun register(page: String, key: String, target: ReturnFocusNode) {
        pages.getOrPut(page) { LinkedHashMap() }[key] = target
    }

    internal fun unregister(page: String, key: String, target: ReturnFocusNode) {
        val targets = pages[page] ?: return
        if (targets[key] === target) targets.remove(key)
        if (targets.isEmpty()) pages.remove(page)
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
            target.place()?.let { ReturnFocus.Placed(key, it.x, it.y) }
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
        runCatching { pages[page]?.get(key)?.requestFocus() }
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
    val touchExploration = LocalTouchExploration.current
    return this then ReturnFocusElement(returns, page, key) then (if (touchExploration) Modifier.focusProperties { canFocus = true } else Modifier)
}

private data class ReturnFocusElement(val returns: FocusReturns, val page: String, val key: String) : ModifierNodeElement<ReturnFocusNode>() {
    override fun create() = ReturnFocusNode(returns, page, key)

    override fun update(node: ReturnFocusNode) = node.become(returns, page, key)
}

/** One node for a row of a long list: it is registered while it is there, and asked where it is only when a page opens. */
internal class ReturnFocusNode(private var returns: FocusReturns, private var page: String, private var key: String) :
    Modifier.Node(), FocusRequesterModifierNode, FocusEventModifierNode, PointerInputModifierNode {
    override fun onAttach() = returns.register(page, key, this)

    override fun onDetach() = returns.unregister(page, key, this)

    fun become(returns: FocusReturns, page: String, key: String) {
        this.returns.unregister(this.page, this.key, this)
        this.returns = returns
        this.page = page
        this.key = key
        if (isAttached) returns.register(page, key, this)
    }

    /** Where it is in the window now. */
    fun place(): Offset? = if (isAttached) requireLayoutCoordinates().takeIf { it.isAttached }?.positionInRoot() else null

    override fun onFocusEvent(focusState: FocusState) {
        if (focusState.hasFocus) returns.used(page, key)
    }

    override fun onPointerEvent(pointerEvent: PointerEvent, pass: PointerEventPass, bounds: IntSize) {
        if (pass == PointerEventPass.Initial && pointerEvent.changes.any { it.changedToDownIgnoreConsumed() }) returns.used(page, key)
    }

    override fun onCancelPointerInput() = Unit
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
