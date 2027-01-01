package org.jellyfesh.android.ui.player

import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import org.jellyfesh.android.ui.components.Coverable
import org.jellyfesh.logic.lyrics.LyricsLook
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import org.jellyfesh.android.R
import org.jellyfesh.android.images.ArtKey
import org.jellyfesh.android.images.rememberArtwork
import org.jellyfesh.android.ui.actions.TrackTarget
import org.jellyfesh.android.ui.actions.rememberTrackActions
import org.jellyfesh.android.ui.components.ArtworkImage
import org.jellyfesh.android.ui.components.EmptyState
import org.jellyfesh.android.ui.components.JfIcon
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.SheetAction
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.data.rememberQuery
import org.jellyfesh.android.ui.theme.GlassBackdrop
import org.jellyfesh.android.ui.theme.GlassGrade
import org.jellyfesh.android.ui.theme.GlassSurface
import org.jellyfesh.android.ui.theme.Ground
import org.jellyfesh.android.ui.theme.IconKind
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfToggleIconButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.LocalGround
import org.jellyfesh.android.ui.theme.MistyField
import org.jellyfesh.android.ui.theme.PlayKind
import org.jellyfesh.android.ui.theme.PlayPauseButton
import org.jellyfesh.android.ui.theme.SeekBar
import org.jellyfesh.android.ui.theme.SegmentedControl
import org.jellyfesh.android.ui.theme.VolumeBar
import org.jellyfesh.android.ui.theme.jfShadow
import org.jellyfesh.android.ui.time.LocalPlaybackTime
import org.jellyfesh.android.ui.time.TimeDemandEffect
import org.jellyfesh.android.ui.time.rememberPositionSeconds
import org.jellyfesh.logic.sources.CommentsModel
import org.jellyfesh.logic.library.DetailsModel
import org.jellyfesh.logic.library.DownloadsModel
import org.jellyfesh.logic.player.NowPlayingLayouts
import org.jellyfesh.logic.player.NowPlayingBackdrops
import org.jellyfesh.logic.player.NowPlayingBackdrop
import org.jellyfesh.logic.player.NowPlayingArrangement
import org.jellyfesh.logic.player.NowPlayingPanel
import org.jellyfesh.logic.lyrics.LyricsMakingModel
import org.jellyfesh.logic.core.SongRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.RepeatMode
import org.jellyfesh.logic.core.TrackRef
import org.jellyfesh.logic.format.TimeFormat
import org.jellyfesh.logic.player.NowPlayingMotion
import org.jellyfesh.logic.player.NowPlayingNames
import org.jellyfesh.logic.player.PlayingNames
import org.jellyfesh.logic.player.VinylSpin
import org.jellyfesh.android.ui.settings.rememberProSheets
import org.jellyfesh.logic.player.PlayerModel
import org.jellyfesh.logic.player.PlayerTrack
import org.jellyfesh.logic.player.RadioModel
import org.jellyfesh.logic.player.RemoteModel
import org.jellyfesh.logic.player.RemoteSession
import org.jellyfesh.logic.seek.SeekGeometry
import org.jellyfesh.logic.seek.SeekModel
import org.jellyfesh.logic.seek.SeekState
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.logic.theme.Luminous
import org.jellyfesh.logic.time.TimeDemand
import org.jellyfesh.tokens.Tokens
import org.jellyfesh.android.ui.theme.rounded
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.key
import org.jellyfesh.android.ui.motion.LocalSongSide
import org.jellyfesh.android.ui.motion.Perch
import org.jellyfesh.android.ui.motion.Pops
import org.jellyfesh.android.ui.motion.Switch
import org.jellyfesh.android.ui.motion.part
import org.jellyfesh.android.ui.motion.perch
import org.jellyfesh.android.ui.motion.rememberGlide
import org.jellyfesh.android.ui.nav.SongSwitch
import org.jellyfesh.logic.motion.PageTurns
import org.jellyfesh.logic.motion.Side


/**
 * Now Playing as a stage (Luminous, v0.0.6): the core's baked, contrast-safe artwork backdrop
 * behind everything in the Artwork style (crossfading over dur-4 on track change), or the Misty
 * field in the Misty style (ADR-0013); large artwork with shadow-3; the title and, for a remote
 * session, "Playing on {Device}" with its error in a quieter line; and every control in one
 * floating Veil dock: the scrubber with its times, shuffle, previous, play, next, repeat, the
 * volume, the device button and More (a rounded card on phones, an 80 dp bar on wide windows).
 * Wide windows show a panel beside the artwork (lyrics by default); phones show the artwork, or one
 * panel with the dock under it, chosen with the round buttons at the top. The dock is the screen's
 * one live glass layer; the top controls take the tint alone. While a remote session runs, the
 * views show its song (PlayerModel.track) and its controls reach the service's player (the core
 * routes the usual commands). [requestedPanel] is the panel the player bar's Lyrics or Queue
 * button asked for. ADR-0038: the artists and the album under the title open their pages (the
 * library's, or the song's source's as the core says), closing Now Playing; the top controls add
 * Show Translations (while the lyrics have a translation) and Vinyl, which turns the artwork into
 * a record turning while music plays (Pro: the Pro sheet without it).
 */
@Composable
fun NowPlayingScreen(state: CoreState, onClose: () -> Unit, requestedPanel: NowPlayingPanel? = null) {
    var panel by rememberSaveable { mutableStateOf<NowPlayingPanel?>(null) }
    LaunchedEffect(requestedPanel) {
        if (requestedPanel != null) panel = requestedPanel
    }
    // Over the backdrop the stage's buttons stand on Veil.
    CompositionLocalProvider(LocalGround provides Ground.Stage) { Stage(state, onClose, panel) { panel = it } }
}

@Composable
private fun Stage(state: CoreState, onClose: () -> Unit, wanted: NowPlayingPanel?, onPanel: (NowPlayingPanel?) -> Unit) {
    var look by rememberSaveable { mutableStateOf(false) }
    val track = PlayerModel.track(state)
    val dark = Jf.colors.dark
    // Comments are for a song from a source that shows them (docs/ui.md, "Comments"); the next song may
    // have none, and the pane then goes back to the layout's own.
    val comments = CommentsModel.offered(state.sources, track?.local?.track)
    val panel = wanted.takeIf { it != NowPlayingPanel.Comments || comments }
    SideEffect { if (panel != wanted) onPanel(panel) }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val width = maxWidth
        val height = maxHeight
        val wide = width >= 720.dp && width > height
        // The look says the backdrop to draw (Fluid needs Pro, ADR-0039). The Fluid backdrop moves, so it stays out of
        // the glass's capture (taken once per theme): the dock shows it live through its tint, with no stale blur.
        val backdrop = NowPlayingBackdrops.of(state.settings, state.theme, dark, PlayerModel.isRemote(state), Jf.look.state)
        if (backdrop is NowPlayingBackdrop.Fluid) {
            org.jellyfesh.android.ui.theme.FluidBackdrop(backdrop.spec, backdrop.colours, moving = !Jf.effects.reduceMotion)
        }
        // The look's layout (ADR-0020): Stage (v0.0.6), Artwork or Lyrics.
        val arrangement = NowPlayingLayouts.arrangement(Jf.look.nowPlaying, wide, panel)
        // Lyrics Look is there while lyrics are (ADR-0059).
        val lyrics = NowPlayingLayouts.chosen(arrangement) == NowPlayingPanel.Lyrics && LyricsLook.offered(state)
        val compact = width < 600.dp
        if (!lyrics && look) SideEffect { look = false }
        Coverable(look) {
            GlassBackdrop(Modifier.fillMaxSize().then(if (look) Modifier.clearAndSetSemantics {} else Modifier), invalidateKey = state.theme) {
                // Now Playing Background (v0.0.10): the artwork backdrop, the Blurred Cover or the field. The core
                // bakes none for a remote session's song: the field stands in rather than another song's.
                if (backdrop !is NowPlayingBackdrop.Fluid) Backdrop(backdrop)
                Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars)) {
                    TopControls(
                        panel = NowPlayingLayouts.chosen(arrangement),
                        compact = compact,
                        onPanel = { chosen -> onPanel(if (!wide && panel == chosen) null else chosen) },
                        onClose = onClose,
                        panels = NowPlayingPanel.entries.filter { it != NowPlayingPanel.Comments || comments },
                        // On a phone the lyrics are in the artwork's place: no Vinyl, whose room their own button has.
                        tools = { NowPlayingTools(state, vinyl = !(compact && lyrics), onLook = if (lyrics) ({ look = true }) else null) },
                    )
                    Box(Modifier.weight(1f).fillMaxWidth().windowInsetsPadding(WindowInsets.navigationBars)) {
                        if (track == null) {
                            EmptyState(R.drawable.ic_song, stringResource(R.string.np_nothing_title), stringResource(R.string.np_nothing_body), Modifier.align(Alignment.Center))
                        } else {
                            Arranged(state, track, arrangement, wide, width)
                        }
                    }
                }
            }
        }
        val top = if (wide) Modifier.windowInsetsPadding(WindowInsets.statusBars).padding(top = TOP_CONTROLS) else Modifier
        Box(top.fillMaxSize()) {
            LyricsMenu(
                open = look && lyrics,
                state,
                when {
                    !wide -> LyricsMenuPlace.Below
                    arrangement is NowPlayingArrangement.Side -> LyricsMenuPlace.Beside(SIDE_EDGE + (width - SIDE_EDGE * 2 - SIDE_GAP) / (1f + SIDE_PANE) + SIDE_GAP)
                    else -> LyricsMenuPlace.AtEnd
                },
            ) { look = false }
        }
    }
}

/** The room of the top controls, and of the two columns of a wide window's stage: its edges, what is between them, and the pane's share of the artwork's. */
private val TOP_CONTROLS = 60.dp
private val SIDE_EDGE = 32.dp
private val SIDE_GAP = 48.dp
private const val SIDE_PANE = 1.3f

/** The stage in the look's layout: its parts stay, and a pane comes in from the side its button is on. */
@Composable
private fun Arranged(state: CoreState, track: PlayerTrack, arrangement: NowPlayingArrangement, wide: Boolean, width: Dp) {
    val moves = Jf.effects.moves
    val heart = rememberSongHeart(state, track)
    when (arrangement) {
        is NowPlayingArrangement.Side -> Column(Modifier.fillMaxSize().padding(start = SIDE_EDGE, end = SIDE_EDGE, top = 8.dp, bottom = 16.dp)) {
            Row(Modifier.weight(1f).fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(SIDE_GAP), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f).widthIn(max = 420.dp).fillMaxHeight(), verticalArrangement = Arrangement.Center) {
                    HeroArea(state, track, artMax = 380.dp)
                    Spacer(Modifier.size(20.dp))
                    TitleBlock(state, track, heart, width.value, Modifier.part(NAMES))
                }
                Panes(arrangement.panel, state, track, Modifier.weight(SIDE_PANE).fillMaxHeight().part(PANE))
            }
            Spacer(Modifier.size(12.dp))
            Dock(state, track, wide = true, Modifier.part(CONTROLS))
        }
        // A phone's: the artwork, or a pane in its place, over the one dock.
        NowPlayingArrangement.Hero, is NowPlayingArrangement.Pane -> Column(Modifier.fillMaxSize()) {
            val panel = (arrangement as? NowPlayingArrangement.Pane)?.panel
            Switch(panel, { from, to -> moves.section(paneSide(from, to)) }, Modifier.weight(1f).fillMaxWidth(), key = { it ?: Unit }) { pane ->
                if (pane == null) {
                    Column(Modifier.fillMaxSize().padding(start = 24.dp, end = 24.dp, top = 8.dp)) {
                        HeroArea(state, track, artMax = 560.dp)
                        Spacer(Modifier.size(18.dp))
                        TitleBlock(state, track, heart, width.value, Modifier.part(NAMES))
                        Spacer(Modifier.size(14.dp))
                    }
                } else {
                    Box(Modifier.fillMaxSize().part(NAMES)) { PanelContent(pane, state, track) }
                }
            }
            Dock(state, track, wide = false, Modifier.padding(start = 16.dp, end = 16.dp, top = if (panel == null) 0.dp else 8.dp, bottom = 8.dp).part(CONTROLS), title = if (panel != null) DockTitle(heart) else null)
        }
        // A large cover with the line being sung below it.
        NowPlayingArrangement.CoverAndLine -> Column(
            Modifier.fillMaxSize().padding(horizontal = if (wide) 32.dp else 16.dp, vertical = 8.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(Modifier.weight(1f).widthIn(max = 640.dp)) {
                HeroArea(state, track, artMax = if (wide) 480.dp else 560.dp, Modifier.padding(horizontal = 8.dp))
                Spacer(Modifier.size(14.dp))
                TitleBlock(state, track, heart, width.value, Modifier.padding(horizontal = 8.dp).part(NAMES))
                if (!PlayerModel.isRemote(state)) SungLine(state, Modifier.padding(top = 12.dp).part(NAMES))
            }
            Spacer(Modifier.size(12.dp))
            Dock(state, track, wide = wide, Modifier.part(CONTROLS))
        }
        // The pane across the screen, a small cover and the title in its corner.
        is NowPlayingArrangement.Across -> Column(Modifier.fillMaxSize().padding(horizontal = if (wide) 32.dp else 0.dp, vertical = 8.dp)) {
            CornerCover(state, track, heart, Modifier.padding(horizontal = 16.dp))
            Panes(arrangement.panel, state, track, Modifier.weight(1f).fillMaxWidth().part(PANE))
            Dock(state, track, wide = wide, Modifier.padding(horizontal = if (wide) 0.dp else 16.dp, vertical = 8.dp).part(CONTROLS))
        }
    }
}

/** The order in which the parts of Now Playing rise as it opens. */
private const val NAMES = 0
private const val CONTROLS = 1
private const val PANE = 2

/** One pane in the place of another: from the side its button is on. */
@Composable
private fun Panes(panel: NowPlayingPanel, state: CoreState, track: PlayerTrack, modifier: Modifier) {
    val moves = Jf.effects.moves
    Switch(panel, { from, to -> moves.section(paneSide(from, to)) }, modifier) { PanelContent(it, state, track) }
}

/** The artwork stands before the first pane. */
private fun paneSide(from: NowPlayingPanel?, to: NowPlayingPanel?): Side = PageTurns.side(listOf(null) + NowPlayingPanel.entries, from, to)

/**
 * The baked artwork backdrop, the Blurred Cover (ADR-0029 §6) or the Misty field, crossfading
 * between songs (dur-4 Fluid). Both bakes come from the core, small and already blurred and toned
 * for the appearance: they are drawn filling the screen, scaled up smoothly, never blurred here.
 */
@Composable
private fun Backdrop(backdrop: NowPlayingBackdrop) {
    val moves = Jf.effects.moves
    val graph = LocalGraph.current
    Switch(backdrop, { _, _ -> moves.backdrop }, Modifier.fillMaxSize()) { shown ->
        when (shown) {
            NowPlayingBackdrop.Misty -> MistyField(Modifier.fillMaxSize())
            // Drawn behind the glass's capture instead (see above).
            is NowPlayingBackdrop.Fluid -> Unit
            is NowPlayingBackdrop.Image -> {
                val image = rememberArtwork(graph.images, ArtKey.File(shown.path), 256)
                if (image == null) {
                    MistyField(Modifier.fillMaxSize())
                } else {
                    // The Blurred Cover is a 96 px bake: the smoothest scaling keeps it free of blocks.
                    val quality = if (shown.blurredCover) FilterQuality.High else FilterQuality.Low
                    Image(image, contentDescription = null, contentScale = ContentScale.Crop, filterQuality = quality, modifier = Modifier.fillMaxSize())
                }
            }
        }
    }
}

/**
 * The top controls, floating over the backdrop, all of one height: close, Show Translations and Vinyl
 * as circles, and the panel switch, a segmented control: Lyrics, Queue and Info as icons on phones, in
 * words on wider windows. They take the Veil tint alone: nothing scrolls under them, so a live blur
 * would cost a layer for nothing.
 */
@Composable
private fun TopControls(
    panel: NowPlayingPanel?,
    compact: Boolean,
    onPanel: (NowPlayingPanel) -> Unit,
    onClose: () -> Unit,
    panels: List<NowPlayingPanel> = NowPlayingPanel.entries,
    tools: @Composable () -> Unit = {},
) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TOP_CONTROLS)
            .padding(horizontal = if (compact) 12.dp else 16.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        JfIconButton(R.drawable.ic_chevron_down, stringResource(R.string.np_close), onClose, kind = IconKind.Bar, ground = Ground.Stage)
        Spacer(Modifier.weight(1f))
        // Show Translations and Vinyl (ADR-0038), before the panels.
        tools()
        SegmentedControl(
            options = panels,
            selected = panel,
            label = { stringResource(panelLabel(it)) },
            onSelect = onPanel,
            description = stringResource(R.string.np_views),
            icon = if (compact) ::panelIcon else null,
        )
    }
}

private fun panelLabel(panel: NowPlayingPanel): Int = when (panel) {
    NowPlayingPanel.Lyrics -> R.string.np_lyrics
    NowPlayingPanel.Queue -> R.string.np_queue
    NowPlayingPanel.Info -> R.string.np_info
    NowPlayingPanel.Comments -> R.string.np_comments
}

private fun panelIcon(panel: NowPlayingPanel): Int = when (panel) {
    NowPlayingPanel.Lyrics -> R.drawable.ic_lyrics
    NowPlayingPanel.Queue -> R.drawable.ic_queue
    NowPlayingPanel.Info -> R.drawable.ic_info
    NowPlayingPanel.Comments -> R.drawable.ic_comment
}

/**
 * A panel's content. While a remote session runs, Lyrics and Queue say where they are instead
 * ("Lyrics aren't shown while {Service} plays.", "Up Next is in {Service}.").
 */
@Composable
private fun PanelContent(panel: NowPlayingPanel, state: CoreState, track: PlayerTrack) {
    val remote = RemoteModel.session(state)
    when (panel) {
        NowPlayingPanel.Lyrics -> if (remote != null) {
            RemoteNote(R.drawable.ic_lyrics, stringResource(R.string.remote_lyrics, remote.service))
        } else if (state.lyricsPending) {
            // Its source has not answered yet: nothing says that the song has none.
            Spacer(Modifier.fillMaxSize())
        } else {
            val lyrics = state.currentLyrics
            // AI Lyrics: the song's job, or what making lyrics would take (ADR-0019).
            val step = LyricsMakingModel.step(LyricsMakingModel.jobFor(state.aiLyrics, state.nowPlaying?.uid), state.aiLyrics)
            LyricsView(
                lyrics,
                state.settings,
                playing = PlayerModel.isPlaying(PlayerModel.status(state)),
                making = if (LyricsMakingModel.shows(step, lyrics)) ({ LyricsMakingCard(step, lyrics) }) else null,
                madeBy = LyricsMakingModel.madeWith(lyrics),
            )
        }
        NowPlayingPanel.Queue -> if (remote != null) {
            RemoteNote(R.drawable.ic_queue, stringResource(R.string.remote_queue, remote.service))
        } else {
            QueueView(state.queue, radio = state.radio)
        }
        NowPlayingPanel.Info -> InfoView(track, state.currentLyrics.takeIf { remote == null }, PlayerModel.durationUs(state), lyricsKnown = remote != null || !state.lyricsPending)
        NowPlayingPanel.Comments -> CommentsView(
            DetailsModel.itemFor(track.local),
            CommentsModel.plugin(state.sources, track.local?.track)?.name,
        )
    }
}

/** What a pane says while the service plays: a glyph and one quiet sentence, centred. */
@Composable
private fun RemoteNote(icon: Int, text: String) {
    val colors = Jf.colors
    Column(
        Modifier.fillMaxSize().padding(horizontal = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
    ) {
        Box(Modifier.size(56.dp).clip(CircleShape).background(colors.accentSoft), contentAlignment = Alignment.Center) {
            JfIcon(icon, colors.accentText, size = 26.dp)
        }
        JfText(text, style = JfType.body, color = colors.ink70, textAlign = TextAlign.Center)
    }
}

/** The artwork, as large as the space the title and the dock leave (up to [artMax]). */
@Composable
private fun androidx.compose.foundation.layout.ColumnScope.HeroArea(state: CoreState, track: PlayerTrack, artMax: Dp, modifier: Modifier = Modifier) {
    Box(modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
        BoxWithConstraints {
            val artSize = minOf(maxWidth, maxHeight, artMax).coerceAtLeast(96.dp)
            val framed = NowPlayingBackdrops.framesArtwork(state.settings)
            val playing = PlayerModel.isPlaying(PlayerModel.status(state))
            // The next song's comes from the side it is on, while the one before it leaves the other way.
            SongSwitch(track, Jf.effects.moves.song(LocalSongSide.current), alignment = Alignment.Center) { song ->
                HeroArtwork(ArtKey.of(song.artwork), song.title, artSize, framed, playing, vinyl = Jf.look.vinyl)
            }
        }
    }
}

/**
 * Hero artwork: shadow-3 in the Artwork style; on a Clear frame in the Misty style. It rests at
 * 88 % while paused and comes back to full size when playing; where nothing travels it stays at
 * full size. The player's artwork grows into it.
 */
@Composable
private fun HeroArtwork(key: ArtKey?, title: String, size: Dp, framed: Boolean, playing: Boolean, vinyl: Boolean = false) {
    val colors = Jf.colors
    val scale = rememberGlide(NowPlayingMotion.artworkScale(playing, Jf.effects.reduceMotion), Jf.effects.moves.rest)
    Box(
        Modifier.graphicsLayer {
            scaleX = scale.value
            scaleY = scale.value
        },
    ) {
        if (vinyl) VinylRecord(key, title, size, playing) else HeroArtworkImage(key, title, size, framed, colors)
    }
}

/** Where the record is between frames: kept out of composition, so turning it recomposes nothing. */
private class SpinHolder {
    var spin = VinylSpin()
}

/**
 * The vinyl record (ADR-0038 §4) in place of the artwork: a #141416 disc with hairline grooves,
 * the cover as its round label with a spindle hole, the artwork's shadow. It turns once every
 * vinyl.turn (10 s) while music plays: the angle is read in a `graphicsLayer` block, so each frame
 * only turns the layer, with nothing recomposed, measured or drawn again. Paused it stays where it
 * is; with reduced motion it does not turn.
 */
@Composable
private fun VinylRecord(key: ArtKey?, title: String, size: Dp, playing: Boolean) {
    val turning = VinylSpin.turns(vinyl = true, playing = playing, reduceMotion = Jf.effects.reduceMotion)
    val holder = remember { SpinHolder() }
    val angle = remember { mutableFloatStateOf(0f) }
    LaunchedEffect(turning) {
        val now = System.nanoTime() / 1_000_000
        holder.spin = holder.spin.turning(turning, now)
        angle.floatValue = holder.spin.angle(now)
        while (turning) {
            withFrameNanos { frame -> angle.floatValue = holder.spin.angle(frame / 1_000_000) }
        }
    }
    Box(
        Modifier
            .size(size)
            .jfShadow(3, CircleShape)
            .graphicsLayer { rotationZ = angle.floatValue }
            .semantics { contentDescription = title },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.matchParentSize()) {
            val diameter = this.size.minDimension
            drawCircle(Color(VinylSpin.DISC_ARGB), radius = diameter / 2f)
            val groove = Color.White.copy(alpha = VinylSpin.GROOVE_ALPHA)
            val line = Stroke(width = 1.dp.toPx())
            for (radius in VinylSpin.grooveRadii(diameter, minGap = 2.dp.toPx())) drawCircle(groove, radius = radius, style = line)
        }
        ArtworkImage(key, title, size * VinylSpin.LABEL, CircleShape)
        Box(Modifier.size(size * VinylSpin.HOLE).background(Color(VinylSpin.DISC_ARGB), CircleShape))
    }
}

/**
 * Show Translations (while the lyrics have a translation, ADR-0038 §2), Lyrics Look while the lyrics
 * show ([onLook], ADR-0059) and, where the artwork does, [vinyl] (§4: with Pro it turns the artwork
 * into a record; without, the Pro sheet).
 */
@Composable
private fun NowPlayingTools(state: CoreState, vinyl: Boolean, onLook: (() -> Unit)?) {
    val graph = LocalGraph.current
    val pro = rememberProSheets()
    val translatable = !PlayerModel.isRemote(state) && NowPlayingNames.hasTranslation(state.currentLyrics?.doc)
    val turns = Jf.look.vinyl
    val on = stringResource(R.string.state_on)
    val off = stringResource(R.string.state_off)
    if (translatable) {
        val shown = state.settings.showTranslation
        JfToggleIconButton(
            icon = R.drawable.ic_translate,
            description = stringResource(R.string.show_translation),
            stateText = if (shown) on else off,
            checked = shown,
            onToggle = { graph.send(Command.SetSettings(state.settings.copy(showTranslation = it))) },
            kind = IconKind.Bar,
            ground = Ground.Stage,
        )
    }
    if (onLook != null) {
        JfIconButton(R.drawable.ic_lyrics, stringResource(R.string.lyrics_look), onLook, kind = IconKind.Bar, ground = Ground.Stage) {
            // As large as an icon, whatever the size of the text.
            val size = with(LocalDensity.current) { 15.dp.toSp() }
            JfText("Aa", Modifier.clearAndSetSemantics {}, JfType.settingTitle.copy(fontSize = size, lineHeight = size, fontWeight = FontWeight.SemiBold), maxLines = 1)
        }
    }
    if (vinyl) {
        JfToggleIconButton(
            icon = R.drawable.ic_vinyl,
            description = stringResource(R.string.np_vinyl),
            stateText = if (turns) on else off,
            checked = turns,
            onToggle = { if (pro.require(state.pro)) graph.send(Command.SetSettings(state.settings.copy(vinyl = !turns))) },
            kind = IconKind.Bar,
            ground = Ground.Stage,
        )
    }
}

/**
 * The names under the title (ADR-0038 §3): the artist line in pieces and the album, " · " between,
 * each name with a page a link (underlined while hovered or focused) that opens it, closing Now
 * Playing. Plain text for what has no page.
 */
@Composable
private fun NamesText(state: CoreState, track: PlayerTrack, style: TextStyle, maxLines: Int) {
    val actions = rememberTrackActions()
    val names: PlayingNames = NowPlayingNames.of(state) ?: run {
        track.subtitle?.let { JfText(it, style = style, color = Jf.colors.ink70, maxLines = maxLines) }
        return
    }
    val unknown = stringResource(R.string.unknown_artist)
    val linkStyles = TextLinkStyles(
        style = SpanStyle(),
        focusedStyle = SpanStyle(textDecoration = TextDecoration.Underline),
        hoveredStyle = SpanStyle(textDecoration = TextDecoration.Underline),
    )
    val text = buildAnnotatedString {
        if (names.artists.none { it.text.isNotBlank() }) append(unknown)
        names.artists.forEachIndexed { i, part ->
            val place = part.goTo
            if (place == null) {
                append(part.text)
            } else {
                withLink(LinkAnnotation.Clickable("artist$i", linkStyles) { actions.goTo(place) }) { append(part.text) }
            }
        }
        names.album?.let { album ->
            append(" · ")
            val place = album.goTo
            if (place == null) {
                append(album.text)
            } else {
                withLink(LinkAnnotation.Clickable("album", linkStyles) { actions.goTo(place) }) { append(album.text) }
            }
        }
    }
    BasicText(text, style = style.copy(color = Jf.colors.ink70), maxLines = maxLines, overflow = TextOverflow.Ellipsis)
}

@Composable
private fun HeroArtworkImage(key: ArtKey?, title: String, size: Dp, framed: Boolean, colors: org.jellyfesh.android.ui.theme.JfColors) {
    // The Misty background frames the artwork in Clear glass.
    val perch = remember { Perch(Perch.STAGE, Perch.OWN) }
    val radius = Tokens.Artwork.radiusHero.dp * Jf.look.cornerScale
    if (framed) {
        val frame = rounded(36.dp)
        // A Clear surface drawn with its tint and edge only: the field behind is a smooth gradient,
        // so a live blur would cost a glass layer for no visible change.
        Box(
            Modifier
                .jfShadow(1, frame)
                .background(colors[Tokens.Glass.tintClear], frame)
                .border(1.dp, colors.glassEdgeSoft, frame)
                .padding(12.dp),
        ) {
            ArtworkImage(key, title, size - 24.dp, rounded(Tokens.Artwork.radiusHero.dp), Modifier.perch(perch, key, title, radius))
        }
    } else {
        val shape = rounded(Tokens.Artwork.radiusHero.dp)
        ArtworkImage(key, title, size, shape, Modifier.perch(perch, key, title, radius).jfShadow(3, shape))
    }
}

/**
 * The title (type-roles.now-playing-title, 32, scaled for phones), `Artist · Album`, and for a
 * remote session "Playing on {Device}" with its error in a quieter line; the heart.
 */
@Composable
private fun TitleBlock(state: CoreState, track: PlayerTrack, heart: SongHeart?, widthDp: Float, modifier: Modifier = Modifier) {
    val colors = Jf.colors
    val remote = RemoteModel.session(state)
    val titleSize = Luminous.nowPlayingTitleSp(widthDp, Tokens.TypeRoles.nowPlayingTitle.size)
    val titleStyle = JfType.nowPlayingTitle.copy(fontSize = titleSize.sp, lineHeight = (titleSize * Tokens.TypeRoles.nowPlayingTitle.lineHeight).sp)
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        SongSwitch(track, Jf.effects.moves.names(LocalSongSide.current), Modifier.weight(1f)) { song ->
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                JfText(song.title, style = titleStyle, maxLines = 2, modifier = Modifier.semantics { heading() })
                if (song.key != track.key) {
                    // The song on its way out: its names, which open nothing any more.
                    song.subtitle?.let { JfText(it, style = JfType.nowPlayingArtist, color = colors.ink70, maxLines = 2) }
                    return@Column
                }
                NamesText(state, track, JfType.nowPlayingArtist, maxLines = 2)
                RemoteLines(remote)
                if (remote == null && state.isBuffering) JfText(stringResource(R.string.np_buffering), style = JfType.caption, color = colors.ink50)
            }
        }
        Favourite(heart)
    }
}

/** The look's Lyrics layout: a small cover in the corner, with the title and the artist beside it. */
@Composable
private fun CornerCover(state: CoreState, track: PlayerTrack, heart: SongHeart?, modifier: Modifier = Modifier) {
    Row(modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        SmallCover(track, 56.dp)
        SongSwitch(track, Jf.effects.moves.names(LocalSongSide.current), Modifier.weight(1f)) { song ->
            Column {
                JfText(song.title, style = JfType.listTitle, maxLines = 1, modifier = Modifier.semantics { heading() })
                if (song.key == track.key) {
                    NamesText(state, track, JfType.listSecondary, maxLines = 1)
                } else {
                    song.subtitle?.let { JfText(it, style = JfType.listSecondary, color = Jf.colors.ink70, maxLines = 1) }
                }
            }
        }
        Favourite(heart)
    }
}

/** The cover beside the names where the stage has a pane: the player's grows into it too, and it changes as the player's does. */
@Composable
private fun SmallCover(track: PlayerTrack, size: Dp) {
    val perch = remember { Perch(Perch.STAGE, Perch.OWN) }
    val radius = Tokens.Radius.rMd.dp * Jf.look.cornerScale
    SongSwitch(track, Jf.effects.moves.barSong(LocalSongSide.current)) { song ->
        val art = ArtKey.of(song.artwork)
        ArtworkImage(art, song.title, size, RoundedCornerShape(radius), Modifier.perch(perch, art, song.title, radius))
    }
}

/** "Playing on {Device}", and under it, quieter, what went wrong last talking to the service. */
@Composable
private fun RemoteLines(remote: RemoteSession?) {
    if (remote == null) return
    val colors = Jf.colors
    remote.device?.let { JfText(stringResource(R.string.remote_playing_on, it.name), style = JfType.label, color = colors.ink90, maxLines = 1) }
    // Quieter, yet never below ink-70 on glass and the backdrop (Luminous contrast).
    remote.error?.let { JfText(it, style = JfType.small, color = colors.ink70, maxLines = 2) }
}

/** The heart of the song that plays: whether it is a favourite, and what makes it one. The stage has one for both of its places. */
private class SongHeart(val uid: Long, val on: Boolean, val toggle: (Boolean) -> Unit) {
    /** It pops where it was pressed; the next song's is simply there. */
    var pressed by mutableStateOf(false)
}

@Composable
private fun rememberSongHeart(state: CoreState, track: PlayerTrack?): SongHeart? {
    val now = track?.local ?: return null
    val ref = now.track
    val graph = LocalGraph.current
    val favourite by rememberQuery(now.uid, state.library.favorites) { it.isFavorite(ref) }
    val on = (favourite as? org.jellyfesh.android.QueryResult.Ok)?.value ?: false
    val last = remember { arrayOfNulls<SongHeart>(1) }
    return remember(now.uid, on) {
        SongHeart(now.uid, on) { graph.send(Command.SetFavorite(ref, it)) }.also { heart -> last[0]?.takeIf { it.uid == heart.uid }?.let { heart.pressed = it.pressed } }
    }.also { last[0] = it }
}

/**
 * The heart beside the title: Jellyfesh's favourites, for every song playing here, a source's too
 * (v0.0.10, as the rows' and the bar's heart; the source's own likes stay read-only).
 */
@Composable
private fun Favourite(heart: SongHeart?) {
    if (heart == null) return
    JfToggleIconButton(
        icon = R.drawable.ic_heart,
        description = stringResource(R.string.a11y_favourite),
        stateText = stringResource(if (heart.on) R.string.state_on else R.string.state_off),
        checked = heart.on,
        onToggle = {
            heart.pressed = true
            heart.toggle(it)
        },
        glyph = { ink, size -> key(heart.uid) { Pops(heart.on, heart.pressed) { filled -> JfIcon(if (filled) R.drawable.ic_heart_filled else R.drawable.ic_heart, ink, size = size) } } },
    )
}

/**
 * The dock (Luminous): every control in one floating Veil surface. On phones a rounded card: (with
 * a panel open, a small title row), the scrubber with its times, the transport, then the volume,
 * the device button, the quality badge and More. On wide windows one 80 dp bar with a 40 dp
 * radius. The quality badge sits beside More, as in Jellyfesh Web's dock.
 */
@Composable
private fun Dock(state: CoreState, track: PlayerTrack, wide: Boolean, modifier: Modifier = Modifier, title: DockTitle? = null) {
    val shape = rounded(if (wide) 40.dp else 32.dp)
    GlassSurface(modifier.fillMaxWidth(), grade = GlassGrade.Veil, shape = shape, floating = true) {
        if (wide) {
            Row(
                Modifier.fillMaxWidth().height(80.dp).padding(start = 20.dp, end = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Transport(state, PlayKind.Dock, spaced = false)
                SeekWithTimes(state, Modifier.weight(1f))
                DockVolume(state, Modifier.width(180.dp))
                DeviceButton(state)
                QualityBadge(state)
                MoreButton(state, track)
            }
        } else {
            Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 12.dp, top = 12.dp, bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                if (title != null) CompactTitle(state, track, title.heart)
                SeekWithTimes(state)
                Transport(state, PlayKind.Stage, spaced = true)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    DockVolume(state, Modifier.weight(1f))
                    DeviceButton(state)
                    QualityBadge(state, Modifier.padding(start = 4.dp))
                    MoreButton(state, track)
                }
            }
        }
    }
}

/** The dock has the song's names and its [heart] while a panel is open on a phone. */
private class DockTitle(val heart: SongHeart?)

/** The small title row of the dock while a panel is open on a phone. */
@Composable
private fun CompactTitle(state: CoreState, track: PlayerTrack, heart: SongHeart?) {
    val remote = RemoteModel.session(state)
    Row(Modifier.padding(bottom = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        SmallCover(track, 48.dp)
        SongSwitch(track, Jf.effects.moves.names(LocalSongSide.current), Modifier.weight(1f)) { song ->
            val device = remote?.device.takeIf { song.key == track.key }
            Column {
                JfText(song.title, style = JfType.listTitle, maxLines = 1)
                val second = device?.let { stringResource(R.string.remote_playing_on, it.name) } ?: song.subtitle
                second?.let { JfText(it, style = JfType.listSecondary, color = Jf.colors.ink70, maxLines = 1) }
                if (song.key == track.key) remote?.error?.let { JfText(it, style = JfType.listSecondary.copy(fontSize = 11.sp), color = Jf.colors.ink70, maxLines = 1) }
            }
        }
        Favourite(heart)
    }
}

/**
 * What the song menu acts on for the song playing here: its album's and artist's pages, in the
 * library or its source (ADR-0027), and its link. Null for a remote session's song.
 */
internal fun playerTarget(state: CoreState, track: PlayerTrack): TrackTarget? {
    val local = track.local ?: return null
    return TrackTarget(
        local.track, track.title, track.subtitle, albumTitle = track.album, artist = track.artist, link = track.link, source = track.source,
        // A source's song keeps its album's and artist's pages in its source (ADR-0027).
        sourceAlbumId = (local.track as? TrackRef.Source)?.track?.albumId,
        sourceArtistId = (local.track as? TrackRef.Source)?.track?.artistId,
        downloaded = DownloadsModel.downloaded(state.downloads, local.track),
    )
}

/**
 * More: the song's menu (Open in {Service} among it, when the song has a link); while a remote
 * session runs, Open in {Service} and Stop Controlling (`Remote { End }`: the service keeps playing).
 * A full bar short of room puts Open Mini Player here ([openMiniPlayer], v0.0.10).
 */
@Composable
internal fun MoreButton(state: CoreState, track: PlayerTrack, kind: IconKind = IconKind.Stage, openMiniPlayer: (() -> Unit)? = null) {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val actions = rememberTrackActions()
    val remote = RemoteModel.session(state)
    val stop = stringResource(R.string.remote_stop)
    val playingOn = remote?.device?.let { stringResource(R.string.remote_playing_on, it.name) }
    val openIn = remote?.let { stringResource(R.string.action_open_in, it.service) }
    val maker = rememberLyricsMaker()
    val makeAgain = stringResource(R.string.ai_make_again)
    val deleteMade = stringResource(R.string.ai_delete_made)
    // While Radio plays (ADR-0035): Stop Radio.
    val stopRadioLabel = stringResource(R.string.radio_stop)
    val stopRadio = if (RadioModel.playing(state.radio)) SheetAction(stopRadioLabel, R.drawable.ic_radio) { graph.send(Command.StopRadio) } else null
    val miniPlayer = openMiniPlayer?.let { open -> SheetAction(stringResource(R.string.mini_player_open), R.drawable.ic_mini_player, onClick = open) }
    JfIconButton(R.drawable.ic_more, stringResource(R.string.action_more), {
        val link = track.link
        val target = playerTarget(state, track)
        when {
            remote != null -> overlays.showActions(
                track.title,
                playingOn ?: track.subtitle,
                listOfNotNull(
                    if (link != null && openIn != null) SheetAction(openIn, R.drawable.ic_external) { actions.openLink(link) } else null,
                    SheetAction(stop, R.drawable.ic_close) { graph.send(RemoteModel.end) },
                    miniPlayer,
                ),
            )
            target != null -> actions.showFor(
                target,
                // Lyrics AI Lyrics made: Make Again, and Delete Made Lyrics (which asks first).
                extra = listOfNotNull(stopRadio) + (
                    if (LyricsMakingModel.madeWith(state.currentLyrics) != null) {
                        listOfNotNull(
                            SheetAction(makeAgain, R.drawable.ic_sparkle) { maker.make(SongRef.Current) }.takeIf { state.aiLyrics.available },
                            SheetAction(deleteMade, R.drawable.ic_trash, destructive = true) { maker.deleteMade(SongRef.Current) },
                        )
                    } else {
                        emptyList()
                    }
                    ) + listOfNotNull(miniPlayer),
            )
        }
    }, kind = kind, tint = Jf.colors.ink90)
}

/**
 * The volume in the dock: the engine's, or the playing remote device's (hidden when it has none).
 * Without its [line], only the mute button (a narrow player bar).
 */
@Composable
internal fun DockVolume(state: CoreState, modifier: Modifier, line: Boolean = true) {
    if (!PlayerModel.isRemote(state)) {
        PlayerVolume(state, modifier, line)
        return
    }
    val volume = RemoteModel.session(state)?.volume
    when {
        volume != null && line -> RemoteVolume(volume, modifier)
        line -> Spacer(modifier)
    }
}

/**
 * The playing remote device's volume (`Remote { SetVolume }`). The service answers each change over
 * the network, so the line follows the finger and the volume goes when it lifts; the chosen value
 * shows until the service reports it (or 3 s pass).
 */
@Composable
private fun RemoteVolume(volume: Float, modifier: Modifier = Modifier) {
    val graph = LocalGraph.current
    var dragging by remember { mutableStateOf<Float?>(null) }
    var sent by remember { mutableStateOf<Float?>(null) }
    LaunchedEffect(volume) { sent = null }
    LaunchedEffect(sent) {
        if (sent != null) {
            delay(3_000)
            sent = null
        }
    }
    val shown = dragging ?: sent ?: volume
    VolumeBar(
        volume = shown,
        muted = false,
        description = stringResource(R.string.a11y_volume),
        valueText = stringResource(R.string.a11y_volume_value, (shown * 100).toInt()),
        muteDescription = null,
        onVolume = { dragging = it },
        onVolumeEnd = {
            dragging?.let {
                sent = it
                graph.send(RemoteModel.volume(it))
            }
            dragging = null
        },
        onToggleMute = null,
        modifier = modifier,
    )
}

/**
 * The seek bar with its times (elapsed, and remaining as −1:23), following the core's anchor
 * through the ticker: it redraws when the fill moves by a device pixel and the times each second.
 * While dragging, the times follow the finger. Also the player bar's.
 */
@Composable
fun SeekWithTimes(state: CoreState, modifier: Modifier = Modifier) {
    val graph = LocalGraph.current
    val time = LocalPlaybackTime.current
    val durationMs = PlayerModel.durationUs(state)?.div(1_000)
    val generation = PlayerModel.anchor(state).trackGeneration
    var seek by remember { mutableStateOf(SeekState()) }
    // A sent seek holds the thumb until the core shows it (a new generation) or 1.5 s pass.
    LaunchedEffect(seek.pendingMs, generation) {
        if (seek.pendingMs == null) return@LaunchedEffect
        seek = SeekModel.settle(seek, generation, System.currentTimeMillis())
        if (seek.pendingMs != null) {
            delay(SeekModel.SETTLE_MS)
            seek = SeekModel.settle(seek, generation, System.currentTimeMillis())
        }
    }
    val fraction = {
        SeekModel.displayFraction(seek, time.positionUs / 1_000, durationMs, generation, System.currentTimeMillis())
    }
    var barSteps by remember { mutableStateOf(300) }
    TimeDemandEffect(TimeDemand.Steps(barSteps))
    TimeDemandEffect(TimeDemand.Seconds)
    val seconds by rememberPositionSeconds()
    val elapsedMs = if (seek.dragging && durationMs != null) (seek.dragFraction * durationMs).toLong() else seconds * 1_000
    val elapsed = TimeFormat.clock(elapsedMs)
    val remaining = durationMs?.let { TimeFormat.remaining(elapsedMs, it) } ?: "−:--"
    val total = durationMs?.let { TimeFormat.clock(it) } ?: "--:--"
    SeekBar(
        fraction = fraction,
        enabled = durationMs != null && durationMs > 0,
        dragging = seek.dragging,
        valueText = stringResource(R.string.a11y_position_value, elapsed, total),
        description = stringResource(R.string.a11y_position),
        onDragStart = { seek = SeekModel.start(it) },
        onDrag = { seek = SeekModel.move(seek, it) },
        onDragEnd = {
            val (next, target) = SeekModel.end(seek, durationMs, generation, System.currentTimeMillis())
            seek = next
            target?.let { graph.send(Command.Seek(it)) }
        },
        onDragCancel = { seek = SeekModel.cancel() },
        onSeekTo = { f ->
            val d = durationMs
            if (d != null && d > 0) {
                val target = (f * d).toLong()
                seek = SeekState(pendingMs = target, pendingSinceMs = System.currentTimeMillis(), pendingGeneration = generation)
                graph.send(Command.Seek(target))
            }
        },
        modifier = modifier,
        onStep = { key ->
            val d = durationMs
            if (d != null && d > 0) {
                // From the drawn position, so quick presses add up while a seek is in flight.
                val target = SeekGeometry.keyTarget(key, (fraction() * d).toLong(), d)
                seek = SeekState(pendingMs = target, pendingSinceMs = System.currentTimeMillis(), pendingGeneration = generation)
                graph.send(Command.Seek(target))
            }
        },
        onWidthPx = { barSteps = it.coerceAtLeast(1) },
        leading = { JfText(elapsed, style = JfType.time, color = Jf.colors.ink70, maxLines = 1) },
        trailing = { JfText(remaining, style = JfType.time, color = Jf.colors.ink70, maxLines = 1) },
    )
}

/**
 * Shuffle, previous, play, next and repeat, spread over the dock's width on phones ([spaced]). They
 * send the usual commands; during a remote session the core routes them to the service.
 */
@Composable
private fun Transport(state: CoreState, play: PlayKind, spaced: Boolean) {
    val graph = LocalGraph.current
    val status = PlayerModel.status(state)
    val playing = PlayerModel.isPlaying(status)
    val shuffle = PlayerModel.shuffle(state)
    val repeat = PlayerModel.repeat(state)
    Row(
        if (spaced) Modifier.fillMaxWidth() else Modifier,
        horizontalArrangement = if (spaced) Arrangement.SpaceBetween else Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        JfToggleIconButton(
            R.drawable.ic_shuffle,
            stringResource(R.string.a11y_shuffle),
            stringResource(if (shuffle) R.string.state_on else R.string.state_off),
            shuffle,
            { graph.send(Command.SetShuffle(it)) },
        )
        JfIconButton(R.drawable.ic_previous, stringResource(R.string.a11y_previous), { graph.send(Command.Previous) }, kind = IconKind.Thumb, tint = Jf.colors.ink90)
        PlayPauseButton(playing, stringResource(if (playing) R.string.a11y_pause else R.string.a11y_play), { graph.send(PlayerModel.playPause(status)) }, play)
        JfIconButton(R.drawable.ic_next, stringResource(R.string.a11y_next), { graph.send(Command.Next) }, kind = IconKind.Thumb, tint = Jf.colors.ink90)
        JfToggleIconButton(
            if (repeat == RepeatMode.One) R.drawable.ic_repeat_one else R.drawable.ic_repeat,
            stringResource(R.string.a11y_repeat),
            stringResource(
                when (repeat) {
                    RepeatMode.Off -> R.string.state_off
                    RepeatMode.All -> R.string.repeat_all
                    RepeatMode.One -> R.string.repeat_one
                },
            ),
            repeat != RepeatMode.Off,
            { graph.send(Command.SetRepeat(PlayerModel.nextRepeat(repeat))) },
        )
    }
}

/** Volume, sent at most every 50 ms while dragging and once more when the finger lifts. Also the player bar's. */
@Composable
fun PlayerVolume(state: CoreState, modifier: Modifier = Modifier, line: Boolean = true) {
    val graph = LocalGraph.current
    var local by remember { mutableStateOf<Float?>(null) }
    var lastSent by remember { mutableStateOf(0L) }
    val shown = local ?: state.playback.volume
    VolumeBar(
        volume = shown,
        muted = state.muted,
        description = stringResource(R.string.a11y_volume),
        valueText = stringResource(R.string.a11y_volume_value, (shown * 100).toInt()),
        muteDescription = stringResource(if (state.muted) R.string.a11y_unmute else R.string.a11y_mute),
        onVolume = { v ->
            local = v
            val nowMs = System.currentTimeMillis()
            if (nowMs - lastSent >= 50) {
                lastSent = nowMs
                graph.send(Command.SetVolume(v))
                if (state.muted) graph.send(Command.SetMuted(false))
            }
        },
        onVolumeEnd = {
            local?.let { graph.send(Command.SetVolume(it)) }
            local = null
        },
        onToggleMute = { graph.send(Command.SetMuted(!state.muted)) },
        modifier = modifier,
        line = line,
    )
}
