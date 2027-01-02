package org.jellyfesh.android.ffi

// Conversions for the core's v0.1.1 looks (ADR-0039): glass styles, the Fluid backdrop and the look's font family,
// and for Refresh and whole lists (ADR-0044), next to FfiMapping. Like it, the only code that names these
// generated types.

import org.jellyfesh.ffi.CollectionLoadingUpdate as FCollectionLoadingUpdate
import org.jellyfesh.ffi.FluidGlow as FFluidGlow
import org.jellyfesh.ffi.FluidKeyframe as FFluidKeyframe
import org.jellyfesh.ffi.FluidMotion as FFluidMotion
import org.jellyfesh.ffi.FluidSpec as FFluidSpec
import org.jellyfesh.ffi.GlassRecipe as FGlassRecipe
import org.jellyfesh.ffi.GlassStyle as FGlassStyle
import org.jellyfesh.ffi.ListNotice as FListNotice
import org.jellyfesh.ffi.NowPlayingBackground as FNowPlayingBackground
import org.jellyfesh.ffi.RefreshPage as FRefreshPage
import org.jellyfesh.ffi.TrialChange as FTrialChange
import org.jellyfesh.ffi.TrialSnapshot as FTrialSnapshot
import org.jellyfesh.logic.core.CollectionLoadingUpdate
import org.jellyfesh.logic.core.FluidGlow
import org.jellyfesh.logic.core.FluidKeyframe
import org.jellyfesh.logic.core.FluidMotion
import org.jellyfesh.logic.core.FluidSpec
import org.jellyfesh.logic.core.GlassRecipe
import org.jellyfesh.logic.core.GlassStyle
import org.jellyfesh.logic.core.ListNotice
import org.jellyfesh.logic.core.NowPlayingBackground
import org.jellyfesh.logic.core.RefreshPage
import org.jellyfesh.logic.core.TrialChange
import org.jellyfesh.logic.core.TrialSnapshot
import org.jellyfesh.logic.theme.ColorMath

object FfiMappingV11 {
    // ---- Trying looks (ADR-0046) ----

    fun FTrialSnapshot.toLogic(): TrialSnapshot = TrialSnapshot(
        version = version.toLong(),
        active = active,
        changes = changes.map { it.toLogic() },
        plugin = plugin,
        pluginSettingsJson = pluginSettingsJson,
        needsPro = needsPro,
        keeping = keeping,
    )

    fun FTrialChange.toLogic(): TrialChange = when (this) {
        FTrialChange.THEME -> TrialChange.Theme
        FTrialChange.ACCENT -> TrialChange.Accent
        FTrialChange.TRANSPARENCY -> TrialChange.Transparency
        FTrialChange.GLASS_STYLE -> TrialChange.GlassStyle
        FTrialChange.PANEL_MATERIAL -> TrialChange.PanelMaterial
        FTrialChange.BACKDROP -> TrialChange.Backdrop
        FTrialChange.FLUID_MOTION -> TrialChange.FluidMotion
        FTrialChange.LYRICS_SIZE -> TrialChange.LyricsSize
        FTrialChange.LYRICS_ALIGN -> TrialChange.LyricsAlign
        FTrialChange.TRANSLATION -> TrialChange.Translation
        FTrialChange.ROMANIZATION -> TrialChange.Romanization
        FTrialChange.LYRICS_BAR -> TrialChange.LyricsBar
        FTrialChange.LYRICS_GRADUAL -> TrialChange.LyricsGradual
        FTrialChange.LYRICS_FONT -> TrialChange.LyricsFont
        FTrialChange.LYRICS_WEIGHT -> TrialChange.LyricsWeight
        FTrialChange.LYRICS_COLOUR -> TrialChange.LyricsColour
        FTrialChange.WORD_BY_WORD -> TrialChange.WordByWord
        FTrialChange.NAVIGATION -> TrialChange.Navigation
        FTrialChange.HOME_LAYOUT -> TrialChange.HomeLayout
        FTrialChange.PLUGIN -> TrialChange.Plugin
    }

    // ---- Refresh and whole lists (ADR-0044) ----

    fun ffi(page: RefreshPage): FRefreshPage = when (page) {
        is RefreshPage.Home -> FRefreshPage.Home(forYou = page.forYou)
        RefreshPage.ForYou -> FRefreshPage.ForYou
        RefreshPage.Songs -> FRefreshPage.Songs
        RefreshPage.Albums -> FRefreshPage.Albums
        RefreshPage.Artists -> FRefreshPage.Artists
        RefreshPage.Playlists -> FRefreshPage.Playlists
        RefreshPage.Favourites -> FRefreshPage.Favourites
        is RefreshPage.Playlist -> FRefreshPage.Playlist(id = page.id)
        is RefreshPage.Album -> FRefreshPage.Album(id = page.id)
        is RefreshPage.Artist -> FRefreshPage.Artist(id = page.id)
        is RefreshPage.Search -> FRefreshPage.Search(query = page.query, scope = FfiMapping.ffi(page.scope))
        is RefreshPage.Discover -> FRefreshPage.Discover(source = page.source)
        is RefreshPage.Source -> FRefreshPage.Source(plugin = page.plugin, node = page.node, itemKind = page.kind?.let(FfiMappingV7::ffi))
    }

    fun FCollectionLoadingUpdate.toLogic(): CollectionLoadingUpdate = CollectionLoadingUpdate(
        request = request.toLong(),
        loaded = loaded.toInt(),
        total = total?.toInt(),
        limit = limit.toInt(),
        done = done,
        capped = capped,
        notice = notice?.toLogic(),
    )

    fun FListNotice.toLogic(): ListNotice = when (this) {
        is FListNotice.Busy -> ListNotice.Busy(service)
        is FListNotice.Unreachable -> ListNotice.Unreachable(service)
        is FListNotice.Failed -> ListNotice.Failed(service, error)
    }

    fun ffi(style: GlassStyle): FGlassStyle = when (style) {
        GlassStyle.Standard -> FGlassStyle.STANDARD
        GlassStyle.Clear -> FGlassStyle.CLEAR
        GlassStyle.Frosted -> FGlassStyle.FROSTED
        GlassStyle.Smoked -> FGlassStyle.SMOKED
        GlassStyle.Milky -> FGlassStyle.MILKY
        GlassStyle.Deep -> FGlassStyle.DEEP
    }

    fun FGlassStyle.toLogic(): GlassStyle = when (this) {
        FGlassStyle.STANDARD -> GlassStyle.Standard
        FGlassStyle.CLEAR -> GlassStyle.Clear
        FGlassStyle.FROSTED -> GlassStyle.Frosted
        FGlassStyle.SMOKED -> GlassStyle.Smoked
        FGlassStyle.MILKY -> GlassStyle.Milky
        FGlassStyle.DEEP -> GlassStyle.Deep
    }

    fun ffi(motion: FluidMotion): FFluidMotion = when (motion) {
        FluidMotion.Calm -> FFluidMotion.CALM
        FluidMotion.Flowing -> FFluidMotion.FLOWING
        FluidMotion.Lively -> FFluidMotion.LIVELY
    }

    fun FFluidMotion.toLogic(): FluidMotion = when (this) {
        FFluidMotion.CALM -> FluidMotion.Calm
        FFluidMotion.FLOWING -> FluidMotion.Flowing
        FFluidMotion.LIVELY -> FluidMotion.Lively
    }

    fun ffi(background: NowPlayingBackground): FNowPlayingBackground = when (background) {
        NowPlayingBackground.Artwork -> FNowPlayingBackground.ARTWORK
        NowPlayingBackground.BlurredCover -> FNowPlayingBackground.BLURRED_COVER
        NowPlayingBackground.Misty -> FNowPlayingBackground.MISTY
        NowPlayingBackground.Fluid -> FNowPlayingBackground.FLUID
    }

    fun FNowPlayingBackground.toLogic(): NowPlayingBackground = when (this) {
        FNowPlayingBackground.ARTWORK -> NowPlayingBackground.Artwork
        FNowPlayingBackground.BLURRED_COVER -> NowPlayingBackground.BlurredCover
        FNowPlayingBackground.MISTY -> NowPlayingBackground.Misty
        FNowPlayingBackground.FLUID -> NowPlayingBackground.Fluid
    }

    fun FGlassRecipe.toLogic(): GlassRecipe = GlassRecipe(alpha, blur, saturation, tint, thickness.toInt())

    fun FFluidSpec.toLogic(): FluidSpec = FluidSpec(
        motion = motion.toLogic(),
        glows = glows.map { it.toLogic() },
    )

    private fun FFluidGlow.toLogic(): FluidGlow = FluidGlow(
        color = color.toInt(),
        x = x,
        y = y,
        radius = radius,
        periodMs = periodMs.toLong(),
        travelX = travelX,
        travelY = travelY,
        pulse = pulse,
        phaseX = phaseX,
        phaseY = phaseY,
        path = path.map { it.toLogic() },
    )

    private fun FFluidKeyframe.toLogic(): FluidKeyframe = FluidKeyframe(dx, dy, scale)

    /** The Fluid backdrop's colours: 0xRRGGBBAA from the core, as ARGB. */
    fun fluidColours(colours: List<UInt>): List<Int> = colours.map { ColorMath.rgbaToArgb(it.toLong()) }
}
