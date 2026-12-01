package org.jellyfesh.logic.player

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.Appearance
import org.jellyfesh.logic.core.NowPlayingBackground
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.Theme
import org.jellyfesh.logic.core.ThemeSnapshot

/** Now Playing Background: Artwork, Blurred Cover or Misty (docs/ui.md v0.0.10; ADR-0029 §6). */
class NowPlayingBackdropsTest {
    private fun theme(blurred: Boolean = true) = ThemeSnapshot(
        uid = 1, hue = 250f, fromArtwork = true,
        light = Theme(250f, Appearance.Light, emptyMap()), dark = Theme(250f, Appearance.Dark, emptyMap()),
        backdropLight = "/cache/backdrop-light.jpg", backdropDark = "/cache/backdrop-dark.jpg",
        blurredCoverLight = "/cache/blurred-light.jpg".takeIf { blurred }, blurredCoverDark = "/cache/blurred-dark.jpg".takeIf { blurred },
    )

    private fun settings(background: NowPlayingBackground) = Settings(nowPlayingBackground = background)

    @Test
    fun eachBackgroundDrawsItsBakeForTheAppearanceInUse() {
        assertEquals(NowPlayingBackdrop.Image("/cache/backdrop-dark.jpg", blurredCover = false), NowPlayingBackdrops.of(settings(NowPlayingBackground.Artwork), theme(), dark = true, remote = false))
        assertEquals(NowPlayingBackdrop.Image("/cache/blurred-light.jpg", blurredCover = true), NowPlayingBackdrops.of(settings(NowPlayingBackground.BlurredCover), theme(), dark = false, remote = false))
        assertEquals(NowPlayingBackdrop.Image("/cache/blurred-dark.jpg", blurredCover = true), NowPlayingBackdrops.of(settings(NowPlayingBackground.BlurredCover), theme(), dark = true, remote = false))
        assertEquals(NowPlayingBackdrop.Misty, NowPlayingBackdrops.of(settings(NowPlayingBackground.Misty), theme(), dark = true, remote = false))
    }

    @Test
    fun withoutItsBakeTheMistyFieldStandsIn() {
        // A song without a cover: no Blurred Cover baked.
        assertEquals(NowPlayingBackdrop.Misty, NowPlayingBackdrops.of(settings(NowPlayingBackground.BlurredCover), theme(blurred = false), dark = true, remote = false))
        // A remote session's song, or no theme yet.
        assertEquals(NowPlayingBackdrop.Misty, NowPlayingBackdrops.of(settings(NowPlayingBackground.Artwork), theme(), dark = true, remote = true))
        assertEquals(NowPlayingBackdrop.Misty, NowPlayingBackdrops.of(settings(NowPlayingBackground.BlurredCover), null, dark = true, remote = false))
    }

    @Test
    fun onlyMistyFramesTheArtwork() {
        assertTrue(NowPlayingBackdrops.framesArtwork(settings(NowPlayingBackground.Misty)))
        assertFalse(NowPlayingBackdrops.framesArtwork(settings(NowPlayingBackground.BlurredCover)))
        assertFalse(NowPlayingBackdrops.framesArtwork(settings(NowPlayingBackground.Artwork)))
    }
}
