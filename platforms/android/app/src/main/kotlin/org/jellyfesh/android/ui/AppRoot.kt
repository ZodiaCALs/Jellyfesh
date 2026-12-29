package org.jellyfesh.android.ui

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideIn
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.windowInsetsPadding
import org.jellyfesh.android.ui.nav.IconRail
import org.jellyfesh.android.ui.nav.RailWidth
import org.jellyfesh.android.ui.nav.SidebarPanel
import org.jellyfesh.android.ui.nav.SidebarWidth
import org.jellyfesh.android.ui.nav.TopBarPanel
import org.jellyfesh.android.ui.nav.TopBarRoom
import org.jellyfesh.android.ui.search.LocalSearchQuery
import org.jellyfesh.logic.nav.Layout
import org.jellyfesh.logic.nav.PlacesAt
import org.jellyfesh.logic.nav.Sidebar
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.SharedFlow
import org.jellyfesh.android.AppGraph
import org.jellyfesh.android.CoreStartup
import org.jellyfesh.android.R
import org.jellyfesh.android.system.DeviceEffects
import org.jellyfesh.android.system.PointerDevices
import org.jellyfesh.android.ui.components.Coverable
import org.jellyfesh.android.ui.components.EmptyState
import org.jellyfesh.android.billing.StoreNotice
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.OverlayHost
import org.jellyfesh.android.ui.components.Overlays
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.home.HomeScreen
import org.jellyfesh.android.ui.library.AlbumScreen
import org.jellyfesh.android.ui.library.ArtistScreen
import org.jellyfesh.android.ui.library.LibraryScreen
import org.jellyfesh.android.ui.library.PlaylistScreen
import org.jellyfesh.android.ui.nav.BottomChrome
import org.jellyfesh.android.ui.nav.LocalNav
import org.jellyfesh.android.ui.nav.NavController
import org.jellyfesh.android.ui.nav.chromeHeight
import org.jellyfesh.android.ui.opening.OpeningOverlay
import org.jellyfesh.android.ui.player.NowPlayingScreen
import org.jellyfesh.android.ui.player.PipPlayer
import org.jellyfesh.android.ui.player.lyricsBarHeight
import org.jellyfesh.android.ui.player.lyricsBarTranslates
import org.jellyfesh.android.ui.search.SearchScreen
import org.jellyfesh.android.ui.settings.ExtensionScreen
import org.jellyfesh.android.ui.settings.SettingsScreen
import org.jellyfesh.android.ui.settings.TrialBar
import org.jellyfesh.android.ui.settings.rememberPluginGuide
import org.jellyfesh.android.ui.settings.rememberSignInDevice
import org.jellyfesh.android.ui.settings.rememberWelcomeGuide
import org.jellyfesh.logic.settings.PluginGuideModel
import org.jellyfesh.logic.settings.SignInDeviceModel
import org.jellyfesh.logic.settings.WelcomeModel
import org.jellyfesh.android.ui.signals.SignalMessages
import org.jellyfesh.android.ui.sources.SourceBrowseScreen
import org.jellyfesh.android.ui.sources.DiscoverScreen
import org.jellyfesh.android.ui.sources.ProvideLocalNetwork
import org.jellyfesh.android.ui.library.ProvideDownloadGate
import org.jellyfesh.android.ui.sources.SourcesScreen
import org.jellyfesh.android.ui.theme.GlassBackdrop
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfEffects
import org.jellyfesh.android.ui.theme.JfMotion
import org.jellyfesh.android.ui.theme.JfTheme
import org.jellyfesh.android.ui.theme.LocalPlaybackRunning
import org.jellyfesh.android.ui.nav.FocusReturns
import org.jellyfesh.android.ui.nav.LocalFocusReturns
import org.jellyfesh.android.ui.nav.LocalPageKey
import org.jellyfesh.android.ui.nav.LocalTouchExploration
import org.jellyfesh.android.ui.nav.pageKey
import org.jellyfesh.android.ui.theme.LocalPanelBackdrops
import org.jellyfesh.android.ui.theme.MistyField
import org.jellyfesh.android.ui.theme.PanelBackdrops
import org.jellyfesh.android.ui.theme.fadeOutAbove
import org.jellyfesh.android.ui.time.LocalPlaybackTime
import org.jellyfesh.android.ui.time.rememberPlaybackTime
import org.jellyfesh.logic.player.MiniPlayerKind
import org.jellyfesh.logic.player.NowPlayingLayouts
import org.jellyfesh.logic.lyrics.LyricsBars
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.SwitchMotion
import org.jellyfesh.logic.player.PlayerModel
import org.jellyfesh.logic.seek.SeekGeometry
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.logic.theme.LookStyle
import org.jellyfesh.logic.theme.AppearanceRule
import org.jellyfesh.tokens.Tokens

/** The UI: the theme from the core's slices, the screens, Now Playing and the overlays. */
@Composable
fun AppRoot(graph: AppGraph, authRedirects: SharedFlow<String>) {
    val state by graph.store.state.collectAsStateWithLifecycle()
    val startup by graph.startup.collectAsStateWithLifecycle()
    val context = LocalContext.current
    // Until the core has said its settings, the theme is the one the last start kept (ADR-0047 §4).
    val appearance = if (state.ready) state.settings.appearance else graph.openingCopy.value.appearance
    val dark = AppearanceRule.isDark(appearance, isSystemInDarkTheme())
    // The system's "Remove animations", its blur and contrast settings and battery saver change
    // without telling the app: read them again whenever it comes back to the foreground.
    var systemReducesMotion by remember { mutableStateOf(DeviceEffects.systemReducesMotion(context)) }
    var systemChecks by remember { mutableIntStateOf(0) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            systemReducesMotion = DeviceEffects.systemReducesMotion(context)
            systemChecks++
        }
    }
    val reduceEffects = state.settings.reduceEffects
    val look = remember(state.look) { LookStyle(state.look) }
    // The look's glass scales the Transparency setting, which (with Reduce Transparency) still wins.
    val transparency = look.transparency(state.settings.transparency)
    val panelMaterial = state.settings.panelMaterial
    val effects = remember(reduceEffects, systemReducesMotion, transparency, systemChecks, panelMaterial) {
        JfEffects(
            glassTier = DeviceEffects.glassTier(context, reduceEffects),
            reduceMotion = systemReducesMotion || reduceEffects,
            systemReducesMotion = systemReducesMotion,
            transparency = transparency,
            panelMaterial = panelMaterial,
        )
    }
    SystemBars(dark)
    // A mouse, touchpad or trackball connected: cards show More on hover or focus, else always.
    var pointerCanHover by remember { mutableStateOf(PointerDevices.canHover(context)) }
    DisposableEffect(context) {
        val stop = PointerDevices.watch(context) { pointerCanHover = PointerDevices.canHover(context) }
        onDispose { stop() }
    }
    val overlays = remember { Overlays() }
    // The pages a frosted menu can blur (the library's, and Now Playing's while it is open).
    val panels = remember { PanelBackdrops() }
    CompositionLocalProvider(
        LocalGraph provides graph,
        LocalOverlays provides overlays,
        LocalPanelBackdrops provides panels,
        LocalAuthRedirects provides authRedirects,
        LocalPointerCanHover provides pointerCanHover,
    ) {
        JfTheme(theme = state.theme, dark = dark, effects = effects, look = look) {
            // A Shuffle gathering a source's whole list says how far it got (ADR-0044).
            org.jellyfesh.android.ui.components.GatheringNotices()
            val time = rememberPlaybackTime(graph)
            CompositionLocalProvider(LocalPlaybackTime provides time) {
                val pictureInPicture by graph.pictureInPicture.collectAsStateWithLifecycle()
                Box(Modifier.fillMaxSize()) {
                    when (val s = startup) {
                        CoreStartup.Starting -> MistyField(Modifier.fillMaxSize())
                        is CoreStartup.Failed -> StartupFailed(s.message)
                        // The mini player in picture-in-picture: the window shows nothing else.
                        CoreStartup.Ready -> if (pictureInPicture) PipPlayer(state) else MainUi(graph, state, overlays)
                    }
                    // Over all of it, once at a cold start; what lies under it knows nothing of it.
                    if (!pictureInPicture) OpeningOverlay(graph.opening)
                }
            }
        }
    }
}

@Composable
private fun StartupFailed(message: String) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        MistyField(Modifier.fillMaxSize())
        EmptyState(
            icon = R.drawable.ic_warning,
            title = stringResource(R.string.startup_failed_title),
            body = stringResource(R.string.startup_failed_body, message),
        )
    }
}

@Composable
private fun MainUi(graph: AppGraph, state: CoreState, overlays: Overlays) {
    // Back to a gallery focuses the card or row that opened the page (PRI-06).
    val returns = remember { FocusReturns() }
    // What Search's field and the top bar's hold, one and the same.
    val searchQuery = rememberSaveable { mutableStateOf("") }
    val nav = remember { NavController(graph.nav, returns) }
    val touchExploration = rememberTouchExploration()
    // What the store says about a purchase the person asked for (Google Play builds).
    val context = LocalContext.current
    LaunchedEffect(graph.purchases) {
        graph.purchases?.notices?.collect { notice ->
            overlays.toast(
                context.getString(
                    when (notice) {
                        StoreNotice.Pending -> R.string.pro_pending
                        StoreNotice.NothingToRestore -> R.string.pro_nothing_to_restore
                        StoreNotice.Failed -> R.string.pro_store_failed
                    },
                ),
            )
        }
    }
    val navState by graph.nav.collectAsStateWithLifecycle()
    val reduce = Jf.effects.reduceMotion
    val hasPlayer = PlayerModel.track(state) != null
    // Show Lyrics Bar: the line being sung above the player, while the song playing here has timed lyrics.
    val lyricsBar = hasPlayer && LyricsBars.shows(state.settings.showLyricsBar, state.currentLyrics, PlayerModel.isRemote(state))
    val navigationInset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    SignalMessages(graph, overlays)
    // What opens by itself waits until the opening animation has gone.
    val opening by graph.opening.run.collectAsStateWithLifecycle()
    // The welcome guide, once the core's settings are in, until it has been seen (ADR-0042).
    val welcome = rememberWelcomeGuide()
    val welcomeDue = WelcomeModel.due(state) && opening == null
    LaunchedEffect(welcomeDue) { if (welcomeDue) welcome.open() }
    // Then the plugin guide, once too (ADR-0048), when nothing else is open.
    val pluginGuide = rememberPluginGuide()
    var pluginGuideShown by rememberSaveable { mutableStateOf(false) }
    val pluginGuideDue = PluginGuideModel.due(state) && !pluginGuideShown && !overlays.isOpen && opening == null
    LaunchedEffect(pluginGuideDue) {
        if (!pluginGuideDue) return@LaunchedEffect
        // The sheet before it has slid away.
        delay(GUIDE_PAUSE_MS)
        pluginGuideShown = true
        pluginGuide.open()
    }
    // Then the offer to sign this device in, once, over nothing else and not while Now Playing opens (ADR-0054).
    val signInDevice = rememberSignInDevice()
    var offerClosedAt by rememberSaveable { mutableStateOf<Long?>(null) }
    val offerDue = SignInDeviceModel.due(state, offerClosedAt) && !overlays.isOpen && opening == null
    val pro by rememberUpdatedState(state.pro)
    LaunchedEffect(offerDue, navState.nowPlayingOpen) {
        if (!offerDue) return@LaunchedEffect
        delay(GUIDE_PAUSE_MS)
        signInDevice.open { offerClosedAt = pro.version }
    }
    // A CSV import's progress and result (v0.0.10).
    org.jellyfesh.android.ui.library.PlaylistImportSheets()
    val rise = with(LocalDensity.current) { SwitchMotion.PAGE_RISE_DP.dp.roundToPx() }
    CompositionLocalProvider(
        LocalNav provides nav,
        LocalPlaybackRunning provides (PlayerModel.isPlaying(state.playback.status) && !PlayerModel.isRemote(state)),
        LocalLibraryRevision provides state.libraryRevision,
        LocalFocusReturns provides returns,
        LocalTouchExploration provides touchExploration,
        LocalSearchQuery provides searchQuery,
    ) {
        BackHandler(enabled = navState.canGoBack && !overlays.isOpen) { nav.back() }
        val saveable = rememberSaveableStateHolder()
        // Android 17: Local Network access before connecting to a source on the home network;
        // Android 8 and 9: storage access before the first download (ADR-0025 §2).
        ProvideLocalNetwork(state.sources.plugins) { ProvideDownloadGate {
            BoxWithConstraints(Modifier.fillMaxSize()) {
                val windowWidth = maxWidth.value
                // ADR-0023: the phone layout's tab bar up to 760 dp; wider windows have the places where
                // the person chose, in the sidebar, the icon rail or the top bar (ADR-0050).
                val places = Layout.places(windowWidth, state.settings.navigation)
                val wideLayout = places != PlacesAt.Tabs
                // From 900 dp (tablets, desktop mode) the full player bar replaces the capsule.
                val wide = SeekGeometry.usesPlayerBar(windowWidth)
                // The look's player style (ADR-0020): v0.0.6's Bar unless an appearance plugin chose another.
                val playerKind = NowPlayingLayouts.miniPlayer(Jf.look.miniPlayer, wide)
                // The bar floats over every page, Settings included, and hides only under Now Playing.
                val showsPlayer = hasPlayer && !navState.nowPlayingOpen
                // The pages keep the bar's room while something plays, Now Playing open or not, so
                // opening and closing it lays nothing out again under it (ADR-0045).
                val chromeHeight: Dp = chromeHeight(
                    tabs = !wideLayout,
                    player = playerKind.takeIf { hasPlayer },
                    // The strip above the capsule; the full bar shows the line under the title.
                    lyricsBar = lyricsBarHeight(lyricsBarTranslates(state)).takeIf { lyricsBar && hasPlayer && playerKind != MiniPlayerKind.Bar },
                )
                // The bar of a look being tried stands on the player and the tab bar (ADR-0046): the pages
                // end above it, as they do above those.
                var trialBar by remember { mutableStateOf(0.dp) }
                val density = LocalDensity.current
                val foot = chromeHeight + navigationInset + trialBar
                // Library screens and their chrome. Hidden from accessibility, and no place for the keyboard's focus, while a layer covers them.
                val covered = navState.nowPlayingOpen || overlays.isOpen
                Coverable(covered) {
                    GlassBackdrop(
                        Modifier.fillMaxSize().then(if (covered) Modifier.clearAndSetSemantics {} else Modifier),
                        invalidateKey = state.theme,
                    ) {
                        MistyField(Modifier.fillMaxSize())
                        val here = Sidebar.selected(navState)
                        val appIcon = state.settings.appIcon
                        val underStatusBar = Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))
                        if (places == PlacesAt.TopBar) {
                            TopBarPanel(here, appIcon, nav::select, underStatusBar.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal)))
                        }
                        // The pages stay the same ones in every layout: a layout being tried is chosen on one of them.
                        Row(Modifier.fillMaxSize().then(if (places == PlacesAt.TopBar) underStatusBar.padding(top = TopBarRoom) else Modifier)) {
                            val panel = Modifier.fillMaxHeight().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Start + WindowInsetsSides.Vertical))
                            when (places) {
                                PlacesAt.Sidebar -> SidebarPanel(here, appIcon, nav::select, panel.width(SidebarWidth))
                                PlacesAt.Rail -> IconRail(here, appIcon, nav::select, panel.width(RailWidth))
                                PlacesAt.TopBar, PlacesAt.Tabs -> Unit
                            }
                            Box(Modifier.weight(1f).fillMaxHeight()) {
                                CompositionLocalProvider(
                                    LocalChromePadding provides PaddingValues(bottom = foot),
                                    LocalWindowWidthDp provides windowWidth,
                                    LocalPlacesAt provides places,
                                ) {
                                    // Pages fade in and rise 8 dp (switching.page-in, Fluid; ADR-0045); going back
                                    // fades (switching.page-back); the page left fades out as quickly, so the two
                                    // overlap briefly. Under reduced motion both are a fade of at most dur-1.
                                    // Settings' sections change in place.
                                    AnimatedContent(
                                        targetState = Triple(navState.tab, navState.screen, navState.stack.size),
                                        contentKey = { (tab, screen, depth) -> Triple(tab, if (screen is Screen.Settings) SETTINGS_PAGE else screen, depth) },
                                        transitionSpec = {
                                            val back = targetState.first == initialState.first && targetState.third < initialState.third
                                            val inMs = SwitchMotion.pageMs(back, reduce)
                                            val outMs = SwitchMotion.pageMs(back = true, reduceMotion = reduce)
                                            when {
                                                reduce -> fadeIn(JfMotion.fade(inMs, true)) togetherWith fadeOut(JfMotion.fadeOut(outMs, true))
                                                back -> fadeIn(JfMotion.fluid(inMs, false)) togetherWith fadeOut(JfMotion.exit(outMs, false))
                                                else -> (fadeIn(JfMotion.fluid(inMs, false)) + slideIn(JfMotion.fluid(inMs, false)) { IntOffset(0, rise) }) togetherWith
                                                    fadeOut(JfMotion.exit(outMs, false))
                                            }
                                        },
                                        label = "screen",
                                        // The content fades out just above the floating chrome (Luminous), and
                                        // in a wide window its sides follow the web's fluid gutter.
                                        modifier = Modifier
                                            .fadeOutAbove(foot)
                                            .then(
                                                if (wideLayout) {
                                                    Modifier.padding(horizontal = pageInset(windowWidth)).padding(top = if (places == PlacesAt.TopBar) Tokens.Space.s1.dp else Tokens.Space.s4.dp)
                                                } else {
                                                    Modifier
                                                },
                                            ),
                                    ) { (tab, target, _) ->
                                        val page = pageKey(tab, target)
                                        saveable.SaveableStateProvider(page) {
                                            CompositionLocalProvider(LocalPageKey provides page) {
                                                ScreenContent(target, state)
                                            }
                                            LaunchedEffect(page) { returns.restore(page) }
                                        }
                                    }
                                }
                                TrialBar(
                                    state.trial,
                                    Modifier
                                        .align(Alignment.BottomCenter)
                                        .padding(bottom = chromeHeight + navigationInset)
                                        .onSizeChanged { trialBar = with(density) { it.height.toDp() } },
                                )
                                BottomChrome(
                                    state = state,
                                    tab = navState.tab,
                                    kind = playerKind,
                                    tabs = !wideLayout,
                                    player = showsPlayer,
                                    onSelect = nav::select,
                                    lyricsBar = lyricsBar,
                                    sides = if (wideLayout) gutter(windowWidth) else null,
                                    onOpenNowPlaying = nav::openNowPlaying,
                                    modifier = Modifier.align(Alignment.BottomCenter),
                                )
                            }
                        }
                    }
                }
                AnimatedVisibility(
                    visible = navState.nowPlayingOpen,
                    enter = slideInVertically(JfMotion.fluid(JfMotion.OPEN_NOW_PLAYING_MS, reduce)) { it / 6 } +
                        fadeIn(JfMotion.fade(JfMotion.OPEN_NOW_PLAYING_MS, reduce)),
                    exit = slideOutVertically(JfMotion.exit(JfMotion.CLOSE_NOW_PLAYING_MS, reduce)) { it / 6 } +
                        fadeOut(JfMotion.fadeOut(JfMotion.CLOSE_NOW_PLAYING_MS, reduce)),
                ) {
                    Coverable(overlays.isOpen) {
                        Box(Modifier.fillMaxSize().then(if (overlays.isOpen) Modifier.clearAndSetSemantics {} else Modifier)) {
                            CompositionLocalProvider(LocalWindowWidthDp provides windowWidth) {
                                NowPlayingScreen(state, onClose = nav::closeNowPlaying, requestedPanel = navState.nowPlayingPanel)
                            }
                        }
                    }
                }
                OverlayHost(overlays, bottomInset = if (navState.nowPlayingOpen) 0.dp else chromeHeight + trialBar)
            }
        }
        }
    }
}

/** Whether TalkBack's touch exploration is on, following the system as it changes. */
@Composable
private fun rememberTouchExploration(): Boolean {
    val context = LocalContext.current
    val manager = remember(context) { context.getSystemService(android.view.accessibility.AccessibilityManager::class.java) }
    var on by remember(manager) { mutableStateOf(manager?.isTouchExplorationEnabled == true) }
    DisposableEffect(manager) {
        val listener = android.view.accessibility.AccessibilityManager.TouchExplorationStateChangeListener { on = it }
        manager?.addTouchExplorationStateChangeListener(listener)
        onDispose { manager?.removeTouchExplorationStateChangeListener(listener) }
    }
    return on
}

/** Between a sheet that closed and the guide that opens by itself after it. */
private const val GUIDE_PAUSE_MS = 400L

/** Settings' page, whatever section it shows: changing sections is no page change. */
private object SETTINGS_PAGE

/** Jellyfesh Web's fluid gutter beside the sidebar: 4 % of the window, from 18 to 32 dp. */
private fun gutter(windowWidthDp: Float): Dp =
    (windowWidthDp * (Tokens.Layout.gutterFluid.vw ?: 4f) / 100f).coerceIn(Tokens.Layout.gutterFluid.min, Tokens.Layout.gutterFluid.max).dp

/** What the pages add to their own 16 dp sides so they sit on the gutter beside the sidebar. */
private fun pageInset(windowWidthDp: Float): Dp = (gutter(windowWidthDp) - 16.dp).coerceAtLeast(0.dp)

@Composable
private fun ScreenContent(screen: Screen, state: CoreState) {
    when (screen) {
        Screen.Home -> HomeScreen(state)
        is Screen.Library -> LibraryScreen(screen.section, state)
        Screen.Search -> SearchScreen(state)
        Screen.Sources -> SourcesScreen(state)
        Screen.ForYou -> org.jellyfesh.android.ui.home.ForYouScreen(state)
        is Screen.Album -> AlbumScreen(screen.id, screen.title, state)
        is Screen.Artist -> ArtistScreen(screen.id, screen.name, state)
        is Screen.Playlist -> PlaylistScreen(screen.id, screen.name, state)
        is Screen.Discover -> DiscoverScreen(screen.pluginId, state)
        is Screen.SourceBrowse -> SourceBrowseScreen(screen, state)
        is Screen.Settings -> SettingsScreen(screen.section, state)
        is Screen.Extension -> ExtensionScreen(screen.pluginId, state)
    }
}

/** Status and navigation bar glyphs follow the app's appearance, not only the system's. */
@Composable
private fun SystemBars(dark: Boolean) {
    val view = LocalView.current
    SideEffect {
        val window = view.context.findActivity()?.window ?: return@SideEffect
        WindowCompat.getInsetsController(window, view).apply {
            isAppearanceLightStatusBars = !dark
            isAppearanceLightNavigationBars = !dark
        }
    }
}

/** The activity a view's context belongs to (the window's, and what Play Billing launches over). */
internal tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}
