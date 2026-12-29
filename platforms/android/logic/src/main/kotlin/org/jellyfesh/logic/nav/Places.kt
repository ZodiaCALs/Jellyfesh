package org.jellyfesh.logic.nav

import org.jellyfesh.logic.core.Navigation
import org.jellyfesh.logic.core.Place
import org.jellyfesh.logic.theme.LookStyle

/** Where the places are: the phone layout's tab bar, or one of a wide window's three layouts (ADR-0050). */
enum class PlacesAt { Tabs, Sidebar, TopBar, Rail }

/** The window's layouts, by its width and what the person chose (docs/ui.md, "Navigation"; ADR-0023, ADR-0050). */
object Layout {
    /** The widest window that keeps the phone layout (Jellyfesh Web's 760 px). */
    const val PHONE_MAX_DP = 760f

    /** Whether a window [widthDp] wide has the places beside or above its pages (from 761 dp) rather than in the tab bar. */
    fun isWide(widthDp: Float): Boolean = widthDp > PHONE_MAX_DP

    /** Where a window [widthDp] wide has the places; a phone's width keeps the tab bar, whatever [navigation] says. */
    fun places(widthDp: Float, navigation: Navigation): PlacesAt = when {
        !isWide(widthDp) -> PlacesAt.Tabs
        navigation == Navigation.TopBar -> PlacesAt.TopBar
        navigation == Navigation.Rail -> PlacesAt.Rail
        else -> PlacesAt.Sidebar
    }
}

/** A place of a wide window (761 dp and wider), in the order every app lists them. */
enum class SidebarPlace { Home, ForYou, Albums, Artists, Songs, Playlists, Favourites, Downloads, Search, Sources, Settings }

/**
 * The places of a wide window (docs/ui.md, "Navigation"), which the sidebar panel, the icon rail and
 * the top bar all show: the library's, a separator, Search and Sources; Open Files… and Settings at
 * their end. A customized look (ADR-0020) lists the places it shows, in its order, as one group.
 */
object Sidebar {
    val LIBRARY = listOf(
        SidebarPlace.Home,
        SidebarPlace.ForYou,
        SidebarPlace.Albums,
        SidebarPlace.Artists,
        SidebarPlace.Songs,
        SidebarPlace.Playlists,
        SidebarPlace.Favourites,
        SidebarPlace.Downloads,
    )
    val DISCOVER = listOf(SidebarPlace.Search, SidebarPlace.Sources)

    /** The groups above the panel's foot, each drawn after a separator but the first. */
    fun groups(style: LookStyle): List<List<SidebarPlace>> {
        if (!style.customized) return listOf(LIBRARY, DISCOVER)
        val places = style.places.map(::place)
        // Downloads is newer than the look's places: it follows the look's last library place.
        val last = places.indexOfLast { it in LIBRARY }
        val withDownloads = places.take(last + 1) + SidebarPlace.Downloads + places.drop(last + 1)
        // For You (v0.0.10) follows Home, wherever the look puts it (first without Home).
        val home = withDownloads.indexOf(SidebarPlace.Home)
        return listOf(withDownloads.take(home + 1) + SidebarPlace.ForYou + withDownloads.drop(home + 1))
    }

    fun place(place: Place): SidebarPlace = when (place) {
        Place.Home -> SidebarPlace.Home
        Place.Albums -> SidebarPlace.Albums
        Place.Artists -> SidebarPlace.Artists
        Place.Songs -> SidebarPlace.Songs
        Place.Playlists -> SidebarPlace.Playlists
        Place.Favourites -> SidebarPlace.Favourites
        Place.Search -> SidebarPlace.Search
        Place.Sources -> SidebarPlace.Sources
    }

    /** The library section a place opens, or null for the places that are tabs of their own. */
    fun section(place: SidebarPlace): LibrarySection? = when (place) {
        SidebarPlace.Albums -> LibrarySection.Albums
        SidebarPlace.Artists -> LibrarySection.Artists
        SidebarPlace.Songs -> LibrarySection.Songs
        SidebarPlace.Playlists -> LibrarySection.Playlists
        SidebarPlace.Favourites -> LibrarySection.Favorites
        SidebarPlace.Downloads -> LibrarySection.Downloads
        SidebarPlace.Home, SidebarPlace.ForYou, SidebarPlace.Search, SidebarPlace.Sources, SidebarPlace.Settings -> null
    }

    /** The place marked for where the person is. */
    fun selected(state: NavState): SidebarPlace = when (state.tab) {
        Tab.Home -> SidebarPlace.Home
        Tab.Library -> when ((state.stack.first() as? Screen.Library)?.section ?: LibrarySection.Albums) {
            LibrarySection.Albums -> SidebarPlace.Albums
            LibrarySection.Artists -> SidebarPlace.Artists
            LibrarySection.Songs -> SidebarPlace.Songs
            LibrarySection.Playlists -> SidebarPlace.Playlists
            LibrarySection.Favorites -> SidebarPlace.Favourites
            LibrarySection.Downloads -> SidebarPlace.Downloads
        }
        Tab.Search -> SidebarPlace.Search
        Tab.Sources -> SidebarPlace.Sources
        Tab.Settings -> SidebarPlace.Settings
        Tab.ForYou -> SidebarPlace.ForYou
    }

    /** Choosing a place: its page, back at its top when it is the place already chosen. */
    fun select(state: NavState, place: SidebarPlace): NavState {
        section(place)?.let { return Navigator.openLibrary(state, it) }
        val tab = when (place) {
            SidebarPlace.Search -> Tab.Search
            SidebarPlace.Sources -> Tab.Sources
            SidebarPlace.Settings -> Tab.Settings
            SidebarPlace.ForYou -> Tab.ForYou
            else -> Tab.Home
        }
        return Navigator.select(state, tab)
    }
}

/**
 * The top bar (ADR-0050): every place but Search, which its search field stands for, and how much of
 * them the bar has room for.
 */
object TopBar {
    /** The search field's widest, and the least it keeps while the places show their names. */
    const val FIELD_MAX_DP = 320f
    const val FIELD_MIN_DP = 200f

    /** The places among the bar's buttons, in the look's order. */
    fun places(style: LookStyle): List<SidebarPlace> = Sidebar.groups(style).flatten() - SidebarPlace.Search

    /** Whether the bar has the search field: while the look keeps Search. The Search page then has none of its own. */
    fun hasSearch(style: LookStyle): Boolean = Sidebar.groups(style).any { SidebarPlace.Search in it }

    /** What a bar shows: the places with their [names] or as icons alone, and how wide its field is. */
    data class Fit(val names: Boolean, val field: Float)

    /**
     * What fits into [room], the width the places and the field share: the field gives up width first,
     * then the names fold away, all at once. [named] and [icons] are how wide the places are with and
     * without their names.
     */
    fun fit(room: Float, named: Float, icons: Float, search: Boolean): Fit {
        val names = named + (if (search) FIELD_MIN_DP else 0f) <= room
        val left = room - if (names) named else icons
        return Fit(names, if (search) left.coerceIn(0f, FIELD_MAX_DP) else 0f)
    }
}

/**
 * The phone layout's tab bar (up to 760 dp): Home, Library, Search, Sources and Settings. A
 * customized look (ADR-0020) orders the first four by its places (any library place stands for
 * Library); Settings stays last, as on Jellyfesh Web.
 */
object PhoneTabs {
    fun tabs(style: LookStyle): List<Tab> {
        if (!style.customized) return PHONE
        return style.places.map(::tab).distinct() + Tab.Settings
    }

    /** The tab bar's tabs: For You is a section of Home on phones (v0.0.10). */
    val PHONE: List<Tab> = listOf(Tab.Home, Tab.Library, Tab.Search, Tab.Sources, Tab.Settings)

    fun tab(place: Place): Tab = when (place) {
        Place.Home -> Tab.Home
        Place.Albums, Place.Artists, Place.Songs, Place.Playlists, Place.Favourites -> Tab.Library
        Place.Search -> Tab.Search
        Place.Sources -> Tab.Sources
    }
}
