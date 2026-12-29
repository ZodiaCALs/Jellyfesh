package org.jellyfesh.android.ui.player

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import org.jellyfesh.android.images.ArtKey
import org.jellyfesh.android.ui.components.ArtworkImage
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.MiniProgressLine
import org.jellyfesh.android.ui.theme.MistyField
import org.jellyfesh.android.ui.time.LocalPlaybackTime
import org.jellyfesh.android.ui.time.TimeDemandEffect
import org.jellyfesh.logic.core.MiniPlayerLayout
import org.jellyfesh.logic.core.MiniWindow
import org.jellyfesh.logic.core.MiniWindowLines
import org.jellyfesh.logic.lyrics.LyricsBars
import org.jellyfesh.logic.player.MiniPlayerPip
import org.jellyfesh.logic.player.PlayerModel
import org.jellyfesh.logic.seek.SeekGeometry
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.logic.time.TimeDemand

/**
 * The mini player in Android's picture-in-picture window (ADR-0026 §4, ADR-0049; docs/ui.md, "The
 * player bar and the mini player"), at the lengths the core gives for the size Android gives it. The
 * Card has the cover with the title, the artist and the line being sung beside it, and a progress line along
 * the bottom that moves only by whole pixels; the Cover has the cover alone. The controls are the media
 * session's, which Android draws over the window when it is tapped.
 */
@Composable
fun PipPlayer(state: CoreState) {
    val track = PlayerModel.track(state)
    val client = LocalGraph.current.client
    val look = Jf.look.state.miniWindow
    val layout = MiniPlayerPip.layout(state.settings.miniPlayer)
    BoxWithConstraints(Modifier.fillMaxSize()) {
        MistyField(Modifier.fillMaxSize())
        if (track == null) return@BoxWithConstraints
        val density = LocalDensity.current
        val pip = remember(client, look, layout, maxWidth, maxHeight, density.fontScale) {
            MiniPlayerPip.window(look, layout, maxWidth.value, maxHeight.value, density.fontScale) { window, width, height ->
                client?.miniWindowSized(window, width, height) ?: window
            }
        }
        val art = ArtKey.of(track.artwork)
        CompositionLocalProvider(LocalDensity provides Density(density.density * pip.scale, pip.fontScale)) {
            if (layout == MiniPlayerLayout.Cover) {
                ArtworkImage(art, track.title, pip.window.cover.dp, RectangleShape)
            } else {
                PipCard(state, pip.window, art, track.title, track.artist ?: track.subtitle)
            }
        }
    }
}

@Composable
private fun PipCard(state: CoreState, window: MiniWindow, art: ArtKey?, title: String, artist: String?) {
    val colors = Jf.colors
    val lineHeight = MiniPlayerPip.LINE_HEIGHT.em
    fun line(style: TextStyle, size: Float) = style.copy(fontSize = size.sp, lineHeight = lineHeight)
    // The lyrics bar's line, where there is a place for it.
    val sings = window.lyrics && LyricsBars.shows(state.settings.showLyricsBar, state.currentLyrics, PlayerModel.isRemote(state))
    Box(Modifier.fillMaxSize()) {
        Row(
            Modifier.fillMaxSize().padding(start = window.padding.dp, end = window.endPadding.dp, top = window.padding.dp),
            horizontalArrangement = Arrangement.spacedBy(window.gap.dp),
        ) {
            // Its corners are the core's, at the look's scale already.
            ArtworkImage(art, title, window.cover.dp, RoundedCornerShape(window.coverCorner.dp))
            Column(Modifier.weight(1f).height(window.cover.dp), verticalArrangement = Arrangement.Center) {
                JfText(title, style = line(JfType.listTitle, window.title).copy(fontWeight = FontWeight.SemiBold), maxLines = 1)
                // Where there is room for two lines, the one being sung takes the artist's place.
                if (artist != null && (window.lines == MiniWindowLines.Three || !sings)) {
                    JfText(artist, style = line(JfType.listSecondary, window.second), color = colors.ink70, maxLines = 1)
                }
                if (sings) MiniLyricsLine(state, window.lyric)
            }
        }
        PipProgress(state, window, Modifier.align(Alignment.BottomCenter))
    }
}

/** The song's progress along the window's bottom edge, which wakes only when it moves by a pixel. */
@Composable
private fun PipProgress(state: CoreState, window: MiniWindow, modifier: Modifier) {
    val time = LocalPlaybackTime.current
    val durationUs = PlayerModel.durationUs(state)
    val density = LocalDensity.current.density
    val steps = SeekGeometry.miniSteps(window.width * density, density)
    TimeDemandEffect(if (PlayerModel.isPlaying(PlayerModel.status(state))) TimeDemand.Steps(steps) else null)
    val fraction = {
        if (durationUs == null || durationUs <= 0) 0f else (time.positionUs.toFloat() / durationUs).coerceIn(0f, 1f)
    }
    MiniProgressLine(fraction, modifier.padding(bottom = 1.dp), inset = window.progressInset.dp)
}
