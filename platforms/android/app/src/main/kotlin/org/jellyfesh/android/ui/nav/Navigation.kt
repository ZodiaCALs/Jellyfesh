package org.jellyfesh.android.ui.nav

import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import org.jellyfesh.android.ui.LocalPointerCanHover
import org.jellyfesh.android.ui.actions.rememberHeart
import org.jellyfesh.android.ui.actions.rememberNames
import org.jellyfesh.android.ui.actions.rememberTrackActions
import org.jellyfesh.android.ui.components.HeartButton
import org.jellyfesh.android.ui.components.SongNamesLine
import org.jellyfesh.android.ui.player.playerTarget
import org.jellyfesh.android.ui.theme.IconKind
import org.jellyfesh.android.ui.theme.PlayKind
import org.jellyfesh.android.ui.theme.focusRing
import org.jellyfesh.android.ui.theme.panelSurface
import org.jellyfesh.logic.player.VolumeScroll
import androidx.compose.ui.unit.IntOffset
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import org.jellyfesh.logic.player.PlayerBarLayout
import org.jellyfesh.logic.player.MiniPlayerPip
import org.jellyfesh.android.ui.player.QualityBadge
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.layout.Layout
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import org.jellyfesh.android.R
import org.jellyfesh.android.images.ArtKey
import org.jellyfesh.android.ui.components.ArtworkImage
import org.jellyfesh.android.ui.components.JfIcon
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.theme.GlassGrade
import org.jellyfesh.android.ui.theme.GlassSurface
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfToggleIconButton
import org.jellyfesh.android.ui.theme.MiniProgressLine
import org.jellyfesh.android.ui.theme.PlayPauseButton
import org.jellyfesh.android.ui.player.DeviceButton
import org.jellyfesh.android.ui.player.MoreButton
import org.jellyfesh.android.ui.player.DockVolume
import org.jellyfesh.android.ui.player.BarLyricsLine
import org.jellyfesh.android.ui.player.LyricsBarStrip
import org.jellyfesh.android.ui.player.SeekWithTimes
import org.jellyfesh.android.ui.time.LocalPlaybackTime
import org.jellyfesh.android.ui.time.TimeDemandEffect
import org.jellyfesh.logic.player.MiniPlayerKind
import org.jellyfesh.logic.player.NowPlayingPanel
import org.jellyfesh.logic.nav.LibrarySection
import org.jellyfesh.logic.nav.NavState
import org.jellyfesh.logic.nav.Navigator
import org.jellyfesh.logic.nav.ReturnFocus
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.SettingsSection
import org.jellyfesh.logic.nav.PhoneTabs
import org.jellyfesh.logic.nav.Sidebar
import org.jellyfesh.logic.nav.SidebarPlace
import org.jellyfesh.logic.nav.Tab
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.RepeatMode
import org.jellyfesh.logic.player.PlayerModel
import org.jellyfesh.logic.player.PlayerTrack
import org.jellyfesh.logic.player.RadioModel
import org.jellyfesh.logic.player.RemoteModel
import org.jellyfesh.logic.player.RemoteSession
import org.jellyfesh.logic.seek.SeekGeometry
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.logic.time.TimeDemand
import org.jellyfesh.tokens.Tokens
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.android.ui.motion.marked
import org.jellyfesh.android.ui.motion.marks
import org.jellyfesh.android.ui.motion.rememberMark
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.shape.RoundedCornerShape
import org.jellyfesh.android.ui.motion.LocalSongSide
import org.jellyfesh.android.ui.motion.Opens
import org.jellyfesh.android.ui.motion.Perch
import org.jellyfesh.android.ui.motion.Switch
import org.jellyfesh.android.ui.motion.perch
import org.jellyfesh.logic.motion.Turn

/** Moves through :logic's [Navigator] over the app's navigation state. Main thread. */
@Stable
class NavController(private val state: MutableStateFlow<NavState>, private val returns: FocusReturns? = null) {
    val current: NavState get() = state.value

    /** Opens [screen]; the page left notes the card or row that opened it (PRI-06). */
    fun push(screen: Screen) {
        val before = state.value
        returns?.leaving(pageKey(before.tab, before.screen), screen)
        state.update { Navigator.push(it, screen) }
    }

    fun replaceTop(screen: Screen) = state.update { Navigator.replaceTop(it, screen) }

    fun select(tab: Tab) = state.update { Navigator.select(it, tab) }

    /**
     * Back, unless there is nowhere left (the system then leaves the app). Back to a page of the
     * same tab focuses the card or row that opened the page left (PRI-06).
     */
    fun back() {
        val before = state.value
        state.update { Navigator.back(it) ?: it }
        val after = state.value
        ReturnFocus.returnedTo(before, after)?.let { (page, _) -> returns?.returnedTo(pageKey(after.tab, page)) }
    }

    fun openNowPlaying(panel: NowPlayingPanel? = null) = state.update { Navigator.openNowPlaying(it, panel) }

    fun closeNowPlaying() = state.update(Navigator::closeNowPlaying)

    fun openAlbum(id: Long, title: String) = push(Screen.Album(id, title))

    fun openArtist(id: Long, name: String) = push(Screen.Artist(id, name))

    fun openPlaylist(id: Long, name: String) = push(Screen.Playlist(id, name))

    /** Settings at [section] (Sources Settings…): the Settings tab, or the sidebar's foot. */
    fun openSettings(section: SettingsSection = SettingsSection.Appearance) = state.update { Navigator.openSettings(it, section) }

    /** An extension's page in Settings › Extensions (Open AI Lyrics Settings). */
    fun openExtension(pluginId: String) = state.update { Navigator.openExtension(it, pluginId) }

    /** Another section at the top of the Settings page. */
    fun showSettingsSection(section: SettingsSection) = state.update { Navigator.showSettingsSection(it, section) }

    /** A library section from the switcher or the sidebar. */
    fun openLibrary(section: LibrarySection) = state.update { Navigator.openLibrary(it, section) }

    /** A place of a wide window: its sidebar, icon rail or top bar (761 dp and wider). */
    fun select(place: SidebarPlace) = state.update { Sidebar.select(it, place) }

    /** Typing in the top bar's search field: Search's results, over the page on screen. */
    fun openSearch() = state.update(Navigator::openSearch)
}

val LocalNav = staticCompositionLocalOf<NavController> { error("NavController is missing") }

/** The mini-player pill's height (Luminous phone screens: 64, half of it the pill's radius). */
val MiniPlayerHeight = 64.dp

/** The floating tab bar capsule's height. */
val TabBarHeight = 68.dp

/** The player bar's height (player.bar-height), for windows 900 dp and wider. */
val PlayerBarHeight = Tokens.Player.barHeight.dp

/** The look's Floating mini-player: a smaller capsule at the trailing side (ADR-0020). */
val FloatingPlayerHeight = 52.dp
private val FloatingPlayerWidth = 320.dp

/** The capsule's and the full bar's widest (Jellyfesh Web's 560 and 1280). */
private val CapsuleMaxWidth = 560.dp
private val BarMaxWidth = 1280.dp

/** The player's height for its kind. */
fun playerHeight(kind: MiniPlayerKind): Dp = when (kind) {
    MiniPlayerKind.Bar -> PlayerBarHeight
    MiniPlayerKind.Mini -> MiniPlayerHeight
    MiniPlayerKind.Floating -> FloatingPlayerHeight
}

/** Between the floating capsules and the screen's sides, and between the two capsules. */
private val ChromeSide = 14.dp
private val ChromeGap = 8.dp

/** Below the tab bar capsule, above the system navigation bar. */
private val ChromeBottom = 10.dp

/** Below the bar beside the sidebar, where no tab bar is (Jellyfesh Web's dock: 16). */
private val DockBottom = Tokens.Space.s4.dp

/**
 * How much of the screen's bottom the floating chrome covers (the system navigation bar not
 * included): the tab bar in the phone layout ([tabs]), the bar when it shows ([player], its kind),
 * and the lyrics bar above it ([lyricsBar], its height). Screens leave this free under their last
 * rows, and their content fades out just above it.
 */
fun chromeHeight(tabs: Boolean, player: MiniPlayerKind?, lyricsBar: Dp? = null): Dp {
    val floor = if (tabs) ChromeBottom + TabBarHeight + ChromeGap else DockBottom
    if (player == null) return if (tabs) ChromeBottom + TabBarHeight else 0.dp
    return floor + playerHeight(player) + (if (lyricsBar != null) ChromeGap + lyricsBar else 0.dp)
}

/**
 * The floating chrome at the bottom of every page (Luminous; ADR-0023 §2): the bar (when something
 * plays, [player]: the full bar from 900 dp, else the capsule) above the
 * phone layout's tab bar capsule ([tabs]), each a floating Veil glass layer: the two live blur
 * layers Android's budget allows (Tokens.GlassBudget.liveLayersMobile). Beside the sidebar there
 * is no tab bar, and the bar keeps the page's gutter ([sides]). The bar comes up from below the window's edge with
 * the first song and goes back there when the queue ends; while Now Playing has it all [covered] it is not there.
 */
@Composable
fun BottomChrome(
    state: CoreState,
    tab: Tab,
    kind: MiniPlayerKind,
    onSelect: (Tab) -> Unit,
    onOpenNowPlaying: (NowPlayingPanel?) -> Unit,
    modifier: Modifier = Modifier,
    tabs: Boolean = true,
    player: Boolean = true,
    covered: Boolean = false,
    lyricsBar: Boolean = false,
    sides: Dp? = null,
) {
    // What it showed last, for the way down.
    val last = remember { arrayOf(state) }
    if (PlayerModel.track(state) != null) last[0] = state
    val below = (if (tabs) ChromeBottom + TabBarHeight + ChromeGap else DockBottom) + playerHeight(kind) + WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    Column(
        modifier
            .fillMaxWidth()
            .windowInsetsPadding(WindowInsets.navigationBars)
            .padding(start = sides ?: ChromeSide, end = sides ?: ChromeSide, bottom = if (tabs) ChromeBottom else DockBottom),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(ChromeGap),
    ) {
        Opens(player, Jf.effects.moves.player(below.value)) {
            if (covered) return@Opens
            val shown = last[0]
            Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(ChromeGap)) {
                // The line being sung above the capsule (Show Lyrics Bar); the full bar shows it under the title.
                if (lyricsBar && kind != MiniPlayerKind.Bar) LyricsBarStrip(shown, { onOpenNowPlaying(NowPlayingPanel.Lyrics) }, Modifier.widthIn(max = CapsuleMaxWidth))
                // The look's style: the full bar (from 900 dp), the capsule, or a floating capsule.
                when (kind) {
                    MiniPlayerKind.Bar -> PlayerBar(shown, onOpenNowPlaying, Modifier.widthIn(max = BarMaxWidth), lyricsLine = lyricsBar)
                    MiniPlayerKind.Mini -> MiniPlayer(shown, { onOpenNowPlaying(null) }, Modifier.widthIn(max = CapsuleMaxWidth))
                    MiniPlayerKind.Floating -> Box(Modifier.fillMaxWidth().widthIn(max = CapsuleMaxWidth), contentAlignment = Alignment.CenterEnd) {
                        MiniPlayer(shown, { onOpenNowPlaying(null) }, Modifier.widthIn(max = FloatingPlayerWidth), floating = true)
                    }
                }
            }
        }
        if (tabs) TabBar(tab, onSelect, Modifier.widthIn(max = 600.dp))
    }
}

/** The tab bar: a floating Veil capsule, each tab's glyph in its middle, the chosen one's on a pill of the accent's soft tint. */
@Composable
private fun TabBar(selected: Tab, onSelect: (Tab) -> Unit, modifier: Modifier = Modifier) {
    val colors = Jf.colors
    val mark = rememberMark()
    GlassSurface(
        modifier.fillMaxWidth().height(TabBarHeight),
        grade = GlassGrade.Veil,
        shape = rounded(TabBarHeight / 2),
        floating = true,
    ) {
        Row(
            Modifier
                .fillMaxSize()
                .marks(mark, colors.accentSoft)
                .padding(horizontal = 6.dp)
                .selectableGroup(),
            horizontalArrangement = Arrangement.SpaceEvenly,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            PhoneTabs.tabs(Jf.look).forEach { tab ->
                val isSelected = tab == selected
                val label = stringResource(tabLabel(tab))
                val interaction = remember { MutableInteractionSource() }
                Column(
                    Modifier
                        .weight(1f)
                        .selectable(isSelected, interaction, indication = null, role = Role.Tab) { onSelect(tab) }
                        .padding(vertical = 4.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(3.dp),
                ) {
                    // The Mac's tab: the glyph in a capsule (whatever the look's corners), its name
                    // 11 sp semibold.
                    Box(
                        Modifier.size(width = 54.dp, height = 30.dp).focusRing(interaction).then(if (isSelected) Modifier.marked(mark, tab) else Modifier),
                        contentAlignment = Alignment.Center,
                    ) {
                        JfIcon(tabIcon(tab), if (isSelected) colors.accentText else colors.ink70, size = 21.dp)
                    }
                    JfText(label, style = JfType.style(11f, 1.3f, 600), color = if (isSelected) colors.accentText else colors.ink70, maxLines = 1)
                }
            }
        }
    }
}

fun tabLabel(tab: Tab): Int = when (tab) {
    Tab.Home -> R.string.tab_home
    Tab.Library -> R.string.tab_library
    Tab.Search -> R.string.tab_search
    Tab.Sources -> R.string.tab_sources
    Tab.Settings -> R.string.settings_title
    Tab.ForYou -> R.string.discover_for_you
}

private fun tabIcon(tab: Tab): Int = when (tab) {
    Tab.Home -> R.drawable.ic_home
    Tab.Library -> R.drawable.ic_library
    Tab.Search -> R.drawable.ic_search
    Tab.Sources -> R.drawable.ic_sources
    Tab.Settings -> R.drawable.ic_settings
    Tab.ForYou -> R.drawable.ic_sparkle
}

/** The song that plays, in the place of the one before it: it comes from the side it was on ([turn]). */
@Composable
internal fun SongSwitch(track: PlayerTrack, turn: Turn, modifier: Modifier = Modifier, alignment: Alignment = Alignment.CenterStart, content: @Composable (PlayerTrack) -> Unit) {
    Switch(track, { _, _ -> turn }, modifier, key = { it.key }, alignment = alignment, content = content)
}

/** The player's artwork, out of which Now Playing's grows. */
@Composable
private fun PlayerCover(track: PlayerTrack, size: Dp, radius: Dp) {
    val art = ArtKey.of(track.artwork)
    val perch = remember { Perch(Perch.PLAYER, Perch.OWN) }
    ArtworkImage(art, track.title, size, RoundedCornerShape(radius), Modifier.perch(perch, art, track.title, radius))
}

/**
 * The line under the title in the mini-player and the player bar: "Playing on {Device}" while a
 * remote session names its device, else `Artist · Album`.
 */
@Composable
fun playerSecondLine(track: PlayerTrack, remote: RemoteSession?): String? =
    remote?.device?.let { stringResource(R.string.remote_playing_on, it.name) } ?: track.subtitle

/**
 * The capsule under 900 dp (docs/ui.md, "The player bar and the mini player"; Luminous): a
 * floating Veil pill with round artwork, two lines of type ("Playing on {Device}" for a remote
 * session, its error in a quieter third line), the rows' heart (v0.0.10), play or pause (never
 * accent-filled, COL-04) and next, and a straight 2 dp progress line along its bottom edge, inset
 * by its round ends, redrawn only when it grows by a pixel. Tapping or swiping it up opens Now
 * Playing.
 */
@Composable
fun MiniPlayer(state: CoreState, onOpen: () -> Unit, modifier: Modifier = Modifier, floating: Boolean = false) {
    val track = PlayerModel.track(state) ?: return
    val remote = RemoteModel.session(state)
    val graph = LocalGraph.current
    val colors = Jf.colors
    val moves = Jf.effects.moves
    val time = LocalPlaybackTime.current
    val status = PlayerModel.status(state)
    val playing = PlayerModel.isPlaying(status)
    val durationUs = PlayerModel.durationUs(state)
    val density = LocalDensity.current
    var steps by remember { androidx.compose.runtime.mutableIntStateOf(300) }
    TimeDemandEffect(if (playing) TimeDemand.Steps(steps) else null)
    val fraction = {
        val d = durationUs
        if (d == null || d <= 0) 0f else (time.positionUs.toFloat() / d).coerceIn(0f, 1f)
    }
    val openLabel = stringResource(R.string.a11y_open_now_playing)
    val subtitle = playerSecondLine(track, remote)
    val percent by remember(durationUs) {
        derivedStateOf {
            val d = durationUs
            if (d == null || d <= 0) 0 else (time.positionUs * 100 / d).toInt().coerceIn(0, 100)
        }
    }
    val buttonLabel = stringResource(
        R.string.mini_play_progress,
        stringResource(if (playing) R.string.a11y_pause else R.string.a11y_play),
        percent,
    )
    val height = if (floating) FloatingPlayerHeight else MiniPlayerHeight
    val shape = rounded(height / 2)
    val interaction = remember { MutableInteractionSource() }
    GlassSurface(
        modifier
            .fillMaxWidth()
            .height(height)
            .onSizeChanged { steps = SeekGeometry.miniSteps(it.width.toFloat(), density.density) }
            .pointerInput(Unit) {
                detectVerticalDragGestures { _, dragAmount -> if (dragAmount < -12f) onOpen() }
            },
        grade = GlassGrade.Veil,
        shape = shape,
        floating = true,
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .height(height)
                .clickable(interaction, indication = null, role = Role.Button, onClick = onOpen)
                .focusRing(interaction, shape)
                .semantics(mergeDescendants = false) {
                    contentDescription = openLabel
                    onClick(openLabel) {
                        onOpen()
                        true
                    }
                }
                .padding(start = 10.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            val side = LocalSongSide.current
            SongSwitch(track, moves.barSong(side)) { song -> PlayerCover(song, if (floating) 36.dp else 44.dp, if (floating) 18.dp else 22.dp) }
            SongSwitch(track, moves.names(side), Modifier.weight(1f)) { song ->
                // Only the song that plays has a device and an error.
                val here = song.key == track.key
                Column {
                    JfText(song.title, style = JfType.listTitle.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold), maxLines = 1)
                    val second = if (here) subtitle else song.subtitle
                    if (second != null && !floating) JfText(second, style = JfType.listSecondary, color = colors.ink70, maxLines = 1)
                    if (here) remote?.error?.let { JfText(it, style = JfType.listSecondary.copy(fontSize = 11.sp), color = colors.ink70, maxLines = 1) }
                }
            }
            // The rows' heart, between the title and play (v0.0.10).
            track.local?.let { HeartButton(rememberHeart(it.track), track.title) }
            PlayPauseButton(playing, buttonLabel, { graph.send(PlayerModel.playPause(status)) }, PlayKind.Capsule)
            JfIconButton(R.drawable.ic_next, stringResource(R.string.a11y_next), { graph.send(Command.Next) }, kind = IconKind.Stage, tint = colors.ink90)
        }
        MiniProgressLine(fraction, Modifier.align(Alignment.BottomCenter).padding(bottom = 1.dp), inset = height / 2 + 2.dp)
    }
}

/**
 * The full player bar from 900 dp (docs/ui.md, "The player bar and the mini player"; Jellyfesh
 * Web's): a floating Veil bar 80 dp high with r-2xl corners, in the web's three columns
 * ([BarColumns]). Start: the artwork and two lines, or the lyrics bar's line under the title
 * ([lyricsLine]); they open Now Playing, except the artist and the album, which open their pages
 * where something can hover (v0.0.10; on touch screens More has Go to Album and Go to Artist); then
 * the rows' heart. Middle: shuffle, previous, play (the only accent fill), next and repeat above
 * the scrubber with its times. End: the quality badge, Lyrics and Queue, the device button while a
 * remote source plays, the volume, the mini player button (with Mini Player in Picture-in-Picture
 * on, where the device has it) and More. A bar short of room folds the volume's slider into its
 * button, then the mini player button into More, then drops Lyrics and Queue, then the volume
 * ([PlayerBarLayout]: the title keeps its v0.0.9 room with the heart).
 */
@Composable
fun PlayerBar(state: CoreState, onOpen: (NowPlayingPanel?) -> Unit, modifier: Modifier = Modifier, lyricsLine: Boolean = false) {
    val track = PlayerModel.track(state) ?: return
    val remote = RemoteModel.session(state)
    val graph = LocalGraph.current
    val colors = Jf.colors
    val moves = Jf.effects.moves
    val status = PlayerModel.status(state)
    val playing = PlayerModel.isPlaying(status)
    val shuffle = PlayerModel.shuffle(state)
    val repeat = PlayerModel.repeat(state)
    val openLabel = stringResource(R.string.a11y_open_now_playing)
    val actions = rememberTrackActions()
    val target = playerTarget(state, track)
    // The names are links only where something can hover (the rows' rule), and not for a remote session.
    val links = LocalPointerCanHover.current && remote == null
    GlassSurface(
        modifier.fillMaxWidth().height(PlayerBarHeight),
        grade = GlassGrade.Veil,
        shape = rounded(Tokens.Radius.r2xl.dp),
        floating = true,
    ) {
        BoxWithConstraints(Modifier.fillMaxWidth().height(PlayerBarHeight)) {
            val tools = PlayerBarLayout.tools(maxWidth.value)
            BarColumns(
                Modifier.fillMaxSize().padding(start = Tokens.Space.s2.dp, end = Tokens.Space.s4.dp),
                gap = Tokens.Space.s4.dp,
                start = {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        val interaction = remember { MutableInteractionSource() }
                        Row(
                            Modifier
                                .weight(1f)
                                .height(68.dp)
                                .clickable(interaction, indication = null, role = Role.Button) { onOpen(null) }
                                .focusRing(interaction, rounded(Tokens.Radius.rLg.dp + 6.dp))
                                .semantics(mergeDescendants = true) { contentDescription = openLabel }
                                .padding(start = 6.dp, end = Tokens.Space.s2.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(Tokens.Space.s3.dp),
                        ) {
                            val side = LocalSongSide.current
                            SongSwitch(track, moves.barSong(side)) { song -> PlayerCover(song, 56.dp, Tokens.Radius.rLg.dp * Jf.look.cornerScale) }
                            SongSwitch(track, moves.names(side), Modifier.weight(1f)) { song ->
                                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                    JfText(song.title, style = JfType.listTitle.copy(fontSize = 15.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold), maxLines = 1)
                                    val secondStyle = JfType.listSecondary.copy(fontSize = 12.5.sp)
                                    when {
                                        // The song on its way out: its names alone.
                                        song.key != track.key -> song.subtitle?.let { JfText(it, style = secondStyle, color = colors.ink70, maxLines = 1) }
                                        // The lyrics bar's line: the links are in More (Go to Album, Go to Artist).
                                        lyricsLine && remote == null -> BarLyricsLine(state)
                                        // The artist and the album open their pages and leave Now Playing closed.
                                        links && target != null -> SongNamesLine(rememberNames(actions, target), links = true, style = secondStyle)
                                        else -> {
                                            playerSecondLine(track, remote)?.let { JfText(it, style = secondStyle, color = colors.ink70, maxLines = 1) }
                                            remote?.error?.let { JfText(it, style = JfType.listSecondary.copy(fontSize = 11.sp), color = colors.ink70, maxLines = 1) }
                                        }
                                    }
                                }
                            }
                        }
                        // The rows' heart after the lines, its place kept at every width (v0.0.10).
                        Box(Modifier.width(PlayerBarLayout.HEART_DP.dp), contentAlignment = Alignment.Center) {
                            track.local?.let { HeartButton(rememberHeart(it.track), track.title) }
                        }
                    }
                },
                middle = {
                    // The buttons' circles are as far from the bar's top as the times are from its foot.
                    Column(Modifier.fillMaxWidth().padding(top = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                            JfToggleIconButton(
                                R.drawable.ic_shuffle,
                                stringResource(R.string.a11y_shuffle),
                                stringResource(if (shuffle) R.string.state_on else R.string.state_off),
                                shuffle,
                                { graph.send(Command.SetShuffle(it)) },
                                kind = IconKind.Bar,
                            )
                            JfIconButton(R.drawable.ic_previous, stringResource(R.string.a11y_previous), { graph.send(Command.Previous) }, kind = IconKind.Bar, tint = colors.ink90)
                            PlayPauseButton(playing, stringResource(if (playing) R.string.a11y_pause else R.string.a11y_play), { graph.send(PlayerModel.playPause(status)) }, PlayKind.Bar)
                            JfIconButton(R.drawable.ic_next, stringResource(R.string.a11y_next), { graph.send(Command.Next) }, kind = IconKind.Bar, tint = colors.ink90)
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
                                kind = IconKind.Bar,
                            )
                        }
                        SeekWithTimes(state, Modifier.height(28.dp))
                    }
                },
                end = {
                    Row(horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.CenterVertically) {
                        // While Radio plays (ADR-0035): its glyph, "Playing from Radio", opening the queue.
                        if (RadioModel.playing(state.radio)) {
                            JfIconButton(R.drawable.ic_radio, stringResource(R.string.radio_playing), { onOpen(NowPlayingPanel.Queue) }, kind = IconKind.Bar)
                        }
                        QualityBadge(state, Modifier.padding(end = Tokens.Space.s1.dp))
                        if (tools.paneButtons) {
                            JfIconButton(R.drawable.ic_lyrics, stringResource(R.string.np_lyrics), { onOpen(NowPlayingPanel.Lyrics) }, kind = IconKind.Bar)
                            JfIconButton(R.drawable.ic_queue, stringResource(R.string.np_queue), { onOpen(NowPlayingPanel.Queue) }, kind = IconKind.Bar)
                        }
                        // The device button while a remote source plays (its devices; Stop Controlling is in More).
                        if (remote != null) DeviceButton(state, kind = IconKind.Bar)
                        if (tools.volume) {
                            // Under 1,100 dp the slider folds into its button, which opens it in a popover.
                            if (tools.volumeLine) DockVolume(state, Modifier.width(PlayerBarLayout.VOLUME_DP.dp)) else FoldedVolume(state)
                        }
                        val miniPlayer = MiniPlayerPip.showsButton(state, state.settings.miniPlayer.androidPip, graph.pictureInPictureSupported)
                        if (miniPlayer && tools.miniPlayerButton) {
                            JfIconButton(R.drawable.ic_mini_player, stringResource(R.string.mini_player_open), graph::openMiniPlayer, kind = IconKind.Bar)
                        }
                        // Short of room, More has Open Mini Player.
                        MoreButton(state, track, IconKind.Bar, openMiniPlayer = graph::openMiniPlayer.takeIf { miniPlayer && !tools.miniPlayerButton })
                    }
                },
            )
        }
    }
}

/**
 * The volume of a bar short of room (v0.0.10, "Room for the title"): its button opens the slider
 * in a popover on the Panel Material (solid: a popup is a window of its own, which cannot blur the
 * one under it). Scrolling over the button changes the volume, as the volume keys do.
 */
@Composable
private fun FoldedVolume(state: CoreState) {
    val graph = LocalGraph.current
    val current by rememberUpdatedState(state)
    var open by remember { mutableStateOf(false) }
    val gap = with(LocalDensity.current) { Tokens.Space.s1.dp.roundToPx() }
    Box {
        JfIconButton(
            R.drawable.ic_volume_low,
            stringResource(R.string.a11y_volume),
            { open = !open },
            Modifier.pointerInput(Unit) {
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent()
                        if (event.type != PointerEventType.Scroll) continue
                        val now = current
                        val remote = RemoteModel.session(now)
                        val from = if (remote != null) remote.volume else now.playback.volume
                        val to = from?.let { VolumeScroll.next(it, event.changes.firstOrNull()?.scrollDelta?.y ?: 0f) } ?: continue
                        event.changes.forEach { it.consume() }
                        if (remote != null) {
                            graph.send(RemoteModel.volume(to))
                        } else {
                            graph.send(Command.SetVolume(to))
                            if (now.muted) graph.send(Command.SetMuted(false))
                        }
                    }
                }
            },
            kind = IconKind.Bar,
        )
        if (open) {
            Popup(
                popupPositionProvider = remember(gap) { AboveAnchor(gap) },
                onDismissRequest = { open = false },
                properties = PopupProperties(focusable = true),
            ) {
                // Room around the panel for its shadow, inside the popup's window.
                Box(Modifier.padding(12.dp)) {
                    Box(Modifier.panelSurface(rounded(Tokens.Radius.rLg.dp), blur = false).padding(horizontal = 8.dp, vertical = 4.dp)) {
                        DockVolume(state, Modifier.width(PlayerBarLayout.VOLUME_DP.dp + 40.dp))
                    }
                }
            }
        }
    }
}

/** Places a popover just above its anchor, centred on it, inside the window. */
private class AboveAnchor(private val gap: Int) : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
        val x = anchorBounds.left + (anchorBounds.width - popupContentSize.width) / 2
        val y = anchorBounds.top - gap - popupContentSize.height
        return IntOffset(x.coerceIn(0, (windowSize.width - popupContentSize.width).coerceAtLeast(0)), y.coerceAtLeast(0))
    }
}

/**
 * The full bar's three columns as Jellyfesh Web lays them out (v0.0.9): the tools as wide as they
 * need, then the artwork and lines and the transport sharing the rest title-first
 * ([PlayerBarLayout.columns]: the title to 280 dp, then the transport to 340, then the title). Each
 * slot is one layout node; right to left, the columns mirror.
 */
@Composable
private fun BarColumns(
    modifier: Modifier,
    gap: Dp,
    start: @Composable () -> Unit,
    middle: @Composable () -> Unit,
    end: @Composable () -> Unit,
) {
    Layout(
        content = {
            start()
            middle()
            end()
        },
        modifier = modifier,
    ) { measurables, constraints ->
        val (startPart, middlePart, endPart) = measurables
        val width = constraints.maxWidth
        val height = constraints.maxHeight
        val gapPx = gap.roundToPx()
        val tools = endPart.measure(Constraints(maxWidth = width, maxHeight = height))
        val free = (width - tools.width - 2 * gapPx).coerceAtLeast(0)
        // Title-first: the artwork and lines to 280 dp, then the transport to 340, then the title.
        val split = PlayerBarLayout.columns(free.toDp().value)
        val middleWidth = split.middle.dp.roundToPx().coerceIn(0, free)
        val transport = middlePart.measure(Constraints(minWidth = middleWidth, maxWidth = middleWidth, maxHeight = height))
        val startWidth = (free - middleWidth).coerceAtLeast(0)
        val title = startPart.measure(Constraints(minWidth = startWidth, maxWidth = startWidth, maxHeight = height))
        layout(width, height) {
            title.placeRelative(0, (height - title.height) / 2)
            transport.placeRelative(startWidth + gapPx, (height - transport.height) / 2)
            tools.placeRelative(width - tools.width, (height - tools.height) / 2)
        }
    }
}
