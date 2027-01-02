package org.jellyfesh.logic.motion

import org.jellyfesh.logic.nav.NavState
import org.jellyfesh.logic.nav.PhoneTabs
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.Sidebar
import org.jellyfesh.logic.theme.LookPlaces
import org.jellyfesh.logic.theme.LookStyle

/** What another page is, seen from the one left. */
sealed interface PageTurn {
    /** Another place, or a page put in the place of the last: it comes from where it is. */
    data class Place(val way: Way) : PageTurn

    /** Another of the Library tab's sections on a phone. */
    data class Section(val side: Side) : PageTurn

    /** A page over the last one. */
    data object Open : PageTurn

    /** The page underneath again. */
    data object Back : PageTurn
}

/**
 * Where the pages are to each other (docs/ui.md, "Movement"): down the list of places, or to the right in a bar, is
 * below; up, or to the left, is above.
 */
object PageTurns {
    fun of(from: NavState, to: NavState, look: LookStyle, phone: Boolean): PageTurn {
        if (if (phone) from.tab != to.tab else Sidebar.selected(from) != Sidebar.selected(to)) {
            return PageTurn.Place(if (rank(to, look, phone) < rank(from, look, phone)) Way.Above else Way.Below)
        }
        val left = from.screen
        val shown = to.screen
        return when {
            to.stack.size < from.stack.size -> PageTurn.Back
            to.stack.size > from.stack.size -> PageTurn.Open
            left is Screen.Library && shown is Screen.Library -> PageTurn.Section(side(LookPlaces.librarySections(look), left.section, shown.section))
            else -> PageTurn.Place(Way.Below)
        }
    }

    /** The side of a row's choice [to], seen from [from]: a section of Settings, a pane, a kind of Search's results. */
    fun <T> side(all: List<T>, from: T, to: T): Side = if (all.indexOf(to) < all.indexOf(from)) Side.Start else Side.End

    /** Where a place is in the tab bar, or in a wide window's list of places. */
    private fun rank(nav: NavState, look: LookStyle, phone: Boolean): Int = if (phone) {
        PhoneTabs.tabs(look).indexOf(nav.tab)
    } else {
        Sidebar.groups(look).flatten().let { places -> places.indexOf(Sidebar.selected(nav)).takeIf { it >= 0 } ?: places.size }
    }
}
