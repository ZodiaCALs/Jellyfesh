package org.jellyfesh.android.ui

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.SharedFlow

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

/**
 * The core's library revision (catalogue, playlists, favourites, play counts): what a row reads
 * from the core it reads again when this changes, without the row following every other slice.
 */
val LocalLibraryRevision = compositionLocalOf { 0L }
