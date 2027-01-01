package org.jellyfesh.android.ffi

// Conversions for the core's v0.2.0 types: the lyrics' look (ADR-0059), how much the app moves (ADR-0056), the proxy
// (docs/proxy.md) and the library's revisions, next to FfiMapping. Like it, the only code that names these generated types.

import org.jellyfesh.ffi.Animations as FAnimations
import org.jellyfesh.ffi.LibraryRevisions as FLibraryRevisions
import org.jellyfesh.ffi.LyricsHighlight as FLyricsHighlight
import org.jellyfesh.ffi.LyricsWeight as FLyricsWeight
import org.jellyfesh.ffi.ProxyMode as FProxyMode
import org.jellyfesh.ffi.ProxySettings as FProxySettings
import org.jellyfesh.logic.core.Animations
import org.jellyfesh.logic.core.LibraryRevisions
import org.jellyfesh.logic.core.LyricsHighlight
import org.jellyfesh.logic.core.LyricsWeight
import org.jellyfesh.logic.core.ProxyMode
import org.jellyfesh.logic.core.ProxySettings

object FfiMappingV20 {
    // ---- The lyrics' look (ADR-0059) ----

    fun ffi(weight: LyricsWeight): FLyricsWeight = when (weight) {
        LyricsWeight.Regular -> FLyricsWeight.REGULAR
        LyricsWeight.Medium -> FLyricsWeight.MEDIUM
        LyricsWeight.Semibold -> FLyricsWeight.SEMIBOLD
        LyricsWeight.Bold -> FLyricsWeight.BOLD
        LyricsWeight.Heavy -> FLyricsWeight.HEAVY
    }

    fun FLyricsWeight.toLogic(): LyricsWeight = when (this) {
        FLyricsWeight.REGULAR -> LyricsWeight.Regular
        FLyricsWeight.MEDIUM -> LyricsWeight.Medium
        FLyricsWeight.SEMIBOLD -> LyricsWeight.Semibold
        FLyricsWeight.BOLD -> LyricsWeight.Bold
        FLyricsWeight.HEAVY -> LyricsWeight.Heavy
    }

    fun ffi(colour: LyricsHighlight): FLyricsHighlight = when (colour) {
        LyricsHighlight.Artwork -> FLyricsHighlight.Artwork
        LyricsHighlight.Accent -> FLyricsHighlight.Accent
        is LyricsHighlight.Custom -> FLyricsHighlight.Custom(rgb = (colour.rgb and 0xFFFFFF).toUInt())
    }

    fun FLyricsHighlight.toLogic(): LyricsHighlight = when (this) {
        is FLyricsHighlight.Artwork -> LyricsHighlight.Artwork
        is FLyricsHighlight.Accent -> LyricsHighlight.Accent
        is FLyricsHighlight.Custom -> LyricsHighlight.Custom(rgb.toInt() and 0xFFFFFF)
    }

    // ---- Movement (ADR-0056) ----

    fun ffi(animations: Animations): FAnimations = when (animations) {
        Animations.Lively -> FAnimations.LIVELY
        Animations.Calm -> FAnimations.CALM
        Animations.Off -> FAnimations.OFF
    }

    fun FAnimations.toLogic(): Animations = when (this) {
        FAnimations.LIVELY -> Animations.Lively
        FAnimations.CALM -> Animations.Calm
        FAnimations.OFF -> Animations.Off
    }

    // ---- The proxy (docs/proxy.md) ----

    fun ffi(proxy: ProxySettings): FProxySettings = FProxySettings(
        mode = when (proxy.mode) {
            ProxyMode.System -> FProxyMode.SYSTEM
            ProxyMode.None -> FProxyMode.NONE
            ProxyMode.Custom -> FProxyMode.CUSTOM
        },
        address = proxy.address,
        name = proxy.name,
        hasPassword = proxy.hasPassword,
    )

    fun FProxySettings.toLogic(): ProxySettings = ProxySettings(
        mode = when (mode) {
            FProxyMode.SYSTEM -> ProxyMode.System
            FProxyMode.NONE -> ProxyMode.None
            FProxyMode.CUSTOM -> ProxyMode.Custom
        },
        address = address,
        name = name,
        hasPassword = hasPassword,
    )

    // ---- The library ----

    fun FLibraryRevisions.toLogic(): LibraryRevisions = LibraryRevisions(
        all = all.toLong(),
        songs = songs.toLong(),
        playlists = playlists.toLong(),
        favorites = favorites.toLong(),
        plays = plays.toLong(),
    )
}
