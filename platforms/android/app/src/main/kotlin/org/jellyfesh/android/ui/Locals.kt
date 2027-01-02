package org.jellyfesh.android.ui

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.statusBars
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.SharedFlow
import org.jellyfesh.logic.nav.PlacesAt

/** OAuth redirects (`jellyfesh://auth?...`) for the sign-in sheet that waits for one. */
val LocalAuthRedirects = staticCompositionLocalOf<SharedFlow<String>?> { null }

/**
 * Space the screens leave free at the bottom for the floating chrome (mini-player and tab bar),
 * so their last rows can scroll above it.
 */
val LocalChromePadding = staticCompositionLocalOf { PaddingValues(0.dp) }

/**
 * Whether a mouse, touchpad or trackball is connected (PointerDevices): without one nothing can
 * hover, so album and playlist cards show More at all times (docs/ui.md, "Rows and cards").
 */
val LocalPointerCanHover = compositionLocalOf { false }

/** The window's width in dp, for sizes that follow it (Luminous page titles, Now Playing). */
val LocalWindowWidthDp = staticCompositionLocalOf { 400f }

/** Where the window has its places (ADR-0050): the tab bar, or a wide window's sidebar, icon rail or top bar. */
val LocalPlacesAt = staticCompositionLocalOf { PlacesAt.Tabs }

/**
 * How much of a page's top the status bar covers: nothing under the top bar, which stands below it. For
 * what draws by it; what lays out by it takes the insets, which the top bar has used up.
 */
@Composable
fun statusBarInset(): Dp =
    if (LocalPlacesAt.current == PlacesAt.TopBar) 0.dp else WindowInsets.statusBars.asPaddingValues().calculateTopPadding()

/**
 * When the favourites last changed (the library's revision then): a heart that is asked for by itself is asked for
 * again when this moves. The rows of a long list have theirs with their page.
 */
val LocalLibraryRevision = compositionLocalOf { 0L }

/** How wide the rows of a page are (dp), for those that span it; 0 where nobody said so, and a row measures itself. */
val LocalRowWidthDp = compositionLocalOf { 0f }
