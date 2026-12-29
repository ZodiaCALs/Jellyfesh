package org.jellyfesh.logic.nav

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.LookSnapshot
import org.jellyfesh.logic.core.Navigation
import org.jellyfesh.logic.core.Place
import org.jellyfesh.logic.theme.LookStyle

class PlacesTest {
    private fun custom(vararg places: Place) = LookStyle(LookSnapshot.Default.copy(customized = true, sidebar = places.toList()))

    @Test
    fun phonesKeepTheTabBarUpTo760DpAndWiderWindowsGetTheSidebar() {
        assertFalse(Layout.isWide(360f))
        assertFalse(Layout.isWide(760f))
        assertTrue(Layout.isWide(761f))
        assertTrue(Layout.isWide(1280f))
    }

    @Test
    fun aWideWindowHasThePlacesWhereThePersonChoseAPhoneInItsTabs() {
        assertEquals(PlacesAt.Sidebar, Layout.places(761f, Navigation.Sidebar))
        assertEquals(PlacesAt.TopBar, Layout.places(761f, Navigation.TopBar))
        assertEquals(PlacesAt.Rail, Layout.places(1280f, Navigation.Rail))
        for (navigation in Navigation.entries) assertEquals(PlacesAt.Tabs, Layout.places(760f, navigation))
    }

    @Test
    fun theTopBarsFieldStandsForSearch() {
        val all = Sidebar.groups(LookStyle.Luminous).flatten()
        assertEquals(all - SidebarPlace.Search, TopBar.places(LookStyle.Luminous))
        assertTrue(TopBar.hasSearch(LookStyle.Luminous))
        // Without Search among the look's places there is no field either.
        val without = custom(Place.Songs, Place.Home)
        assertEquals(listOf(SidebarPlace.Songs, SidebarPlace.Home, SidebarPlace.ForYou, SidebarPlace.Downloads), TopBar.places(without))
        assertFalse(TopBar.hasSearch(without))
    }

    @Test
    fun theFieldGivesUpWidthFirstThenTheNamesFoldAway() {
        fun fit(room: Float) = TopBar.fit(room, named = 900f, icons = 380f, search = true)
        assertEquals(TopBar.Fit(names = true, field = 320f), fit(1_400f))
        assertEquals(TopBar.Fit(names = true, field = 260f), fit(1_160f))
        assertEquals(TopBar.Fit(names = true, field = 200f), fit(1_100f))
        // All at once, and the field has its room again.
        assertEquals(TopBar.Fit(names = false, field = 320f), fit(1_099f))
        // The narrowest window with a bar: the places as icons, the field with what they leave.
        assertEquals(TopBar.Fit(names = false, field = 195f), fit(575f))
        assertEquals(TopBar.Fit(names = false, field = 0f), fit(300f))
        // Without a field the names have all the room.
        assertEquals(TopBar.Fit(names = true, field = 0f), TopBar.fit(900f, 900f, 380f, search = false))
        assertEquals(TopBar.Fit(names = false, field = 0f), TopBar.fit(899f, 900f, 380f, search = false))
    }

    @Test
    fun theSidebarListsTheLibrarysSevenPlacesThenSearchAndSources() {
        assertEquals(
            listOf(
                listOf(
                    SidebarPlace.Home,
                    SidebarPlace.ForYou,
                    SidebarPlace.Albums,
                    SidebarPlace.Artists,
                    SidebarPlace.Songs,
                    SidebarPlace.Playlists,
                    SidebarPlace.Favourites,
                    SidebarPlace.Downloads,
                ),
                listOf(SidebarPlace.Search, SidebarPlace.Sources),
            ),
            Sidebar.groups(LookStyle.Luminous),
        )
    }

    @Test
    fun aCustomizedLookOrdersTheSidebarInOneGroupWithDownloadsAfterItsLibraryPlaces() {
        assertEquals(
            listOf(listOf(SidebarPlace.Search, SidebarPlace.Songs, SidebarPlace.Home, SidebarPlace.ForYou, SidebarPlace.Downloads, SidebarPlace.Sources)),
            Sidebar.groups(custom(Place.Search, Place.Songs, Place.Home, Place.Sources)),
        )
    }

    @Test
    fun theSidebarMarksWhereThePersonIs() {
        assertEquals(SidebarPlace.Home, Sidebar.selected(NavState()))
        var nav = Sidebar.select(NavState(), SidebarPlace.Favourites)
        assertEquals(SidebarPlace.Favourites, Sidebar.selected(nav))
        // A page opened from a library place keeps the place marked.
        nav = Navigator.push(nav, Screen.Album(1, "A"))
        assertEquals(SidebarPlace.Favourites, Sidebar.selected(nav))
        assertEquals(SidebarPlace.Settings, Sidebar.selected(Sidebar.select(nav, SidebarPlace.Settings)))
        assertEquals(SidebarPlace.Search, Sidebar.selected(Sidebar.select(nav, SidebarPlace.Search)))
        // For You (v0.0.10): a place of its own after Home; Back goes Home.
        val forYou = Sidebar.select(nav, SidebarPlace.ForYou)
        assertEquals(SidebarPlace.ForYou, Sidebar.selected(forYou))
        assertEquals(Screen.ForYou, forYou.screen)
        assertEquals(SidebarPlace.Home, Sidebar.selected(Navigator.back(forYou)!!))
    }

    @Test
    fun choosingALibraryPlaceOpensItsPageAndTheOthersTheirTabs() {
        var nav = Sidebar.select(NavState(), SidebarPlace.Songs)
        assertEquals(listOf<Screen>(Screen.Library(LibrarySection.Songs)), nav.stack)
        nav = Navigator.push(nav, Screen.Artist(2, "B"))
        // The same place again goes back to its page.
        nav = Sidebar.select(nav, SidebarPlace.Songs)
        assertEquals(listOf<Screen>(Screen.Library(LibrarySection.Songs)), nav.stack)
        nav = Sidebar.select(nav, SidebarPlace.Downloads)
        assertEquals(Screen.Library(LibrarySection.Downloads), nav.screen)
        nav = Sidebar.select(nav, SidebarPlace.Sources)
        assertEquals(Tab.Sources, nav.tab)
        nav = Sidebar.select(nav, SidebarPlace.Home)
        assertEquals(Screen.Home, nav.screen)
    }

    @Test
    fun thePhoneTabsFollowTheLookWithSettingsLast() {
        assertEquals(listOf(Tab.Home, Tab.Library, Tab.Search, Tab.Sources, Tab.Settings), PhoneTabs.tabs(LookStyle.Luminous))
        assertEquals(
            listOf(Tab.Search, Tab.Library, Tab.Home, Tab.Settings),
            PhoneTabs.tabs(custom(Place.Search, Place.Songs, Place.Albums, Place.Home)),
        )
    }
}
