package org.jellyfesh.android.ui.settings

import android.net.Uri
import androidx.browser.customtabs.CustomTabsIntent
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.CompositionLocalProvider
import org.jellyfesh.android.ui.theme.ButtonKind
import org.jellyfesh.android.ui.theme.CheckMark
import org.jellyfesh.android.ui.theme.DISABLED_ALPHA
import org.jellyfesh.android.ui.theme.Ground
import org.jellyfesh.android.ui.theme.IconKind
import org.jellyfesh.android.ui.theme.LocalGround
import org.jellyfesh.android.ui.theme.spaced
import androidx.compose.ui.semantics.heading
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import org.jellyfesh.android.ui.LocalWindowWidthDp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.jellyfesh.android.BuildConfig
import org.jellyfesh.android.QueryResult
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.ChoiceRow
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.HeadingAction
import org.jellyfesh.android.ui.components.JfIcon
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.Notice
import org.jellyfesh.android.ui.components.ScreenTitle
import org.jellyfesh.android.ui.components.SettingRow
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.data.ok
import org.jellyfesh.android.ui.data.rememberQuery
import org.jellyfesh.android.ui.library.listPadding
import org.jellyfesh.android.ui.library.rememberLibraryAccess
import org.jellyfesh.android.ui.nav.LocalNav
import org.jellyfesh.android.ui.sources.AllowUnofficialSwitch
import org.jellyfesh.android.ui.sources.InstalledSource
import org.jellyfesh.android.ui.sources.PresetRow
import org.jellyfesh.android.ui.sources.rememberConnectSheet
import org.jellyfesh.android.ui.sources.rememberPluginInstaller
import org.jellyfesh.android.ui.theme.ProBadge
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.GlassGrade
import org.jellyfesh.android.ui.theme.GlassSurface
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfSlider
import org.jellyfesh.android.ui.theme.JfSwitch
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.MistyField
import org.jellyfesh.android.ui.theme.SegmentedControl
import org.jellyfesh.android.ui.theme.PillTabs
import org.jellyfesh.android.ui.theme.statusBarFade
import org.jellyfesh.android.ui.theme.TouchTarget
import org.jellyfesh.android.ui.theme.pressScale
import org.jellyfesh.android.ui.theme.VerticalBandSlider
import org.jellyfesh.logic.core.AppearancePref
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.HueSource
import org.jellyfesh.logic.core.LyricsAlign
import org.jellyfesh.logic.core.LyricsSize
import org.jellyfesh.logic.core.MiniPlayerLayout
import org.jellyfesh.logic.core.ReplayGainMode
import org.jellyfesh.logic.core.ScanStatus
import android.text.format.Formatter
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.collectAsState
import kotlinx.coroutines.delay
import org.jellyfesh.android.ui.theme.JfTextField
import org.jellyfesh.logic.core.DownloadQuality
import org.jellyfesh.logic.settings.DownloadSettingsModel
import org.jellyfesh.logic.settings.NameDraft
import org.jellyfesh.logic.core.NameEdit
import org.jellyfesh.logic.core.NameField
import org.jellyfesh.logic.core.NameIssue
import org.jellyfesh.logic.core.NamePart
import org.jellyfesh.logic.core.NameSeparator
import org.jellyfesh.logic.core.ShownTemplate
import org.jellyfesh.android.ui.components.SheetAction
import androidx.compose.foundation.selection.toggleable
import androidx.compose.ui.semantics.selected
import org.jellyfesh.logic.core.RadioExplore
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.StreamingQuality
import org.jellyfesh.android.ui.player.streamingQualityName
import org.jellyfesh.logic.core.HomeLayout
import org.jellyfesh.logic.core.Navigation
import org.jellyfesh.logic.nav.Layout
import org.jellyfesh.logic.nav.SettingsSection
import org.jellyfesh.logic.player.MiniPlayerPip
import org.jellyfesh.logic.player.PlayerModel
import org.jellyfesh.logic.settings.AboutInfo
import org.jellyfesh.logic.settings.EqChoice
import org.jellyfesh.logic.settings.EqLabels
import org.jellyfesh.logic.settings.EqPresets
import org.jellyfesh.logic.settings.SettingsEdits
import org.jellyfesh.logic.settings.TrialModel
import org.jellyfesh.logic.settings.SettingsGroup
import org.jellyfesh.logic.settings.SettingsLayout
import org.jellyfesh.logic.sources.YourSources
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.logic.theme.AccentChoices
import org.jellyfesh.logic.theme.Palette
import org.jellyfesh.logic.player.QualityMenus
import org.jellyfesh.logic.player.RadioModel
import org.jellyfesh.logic.core.NowPlayingBackground
import org.jellyfesh.logic.theme.PanelMaterial
import org.jellyfesh.tokens.Tokens
import org.jellyfesh.android.ui.theme.rounded

/**
 * Settings, one page as on Jellyfesh Web (docs/ui.md, "Settings"; ADR-0023): its title, the
 * sections as pills at the top (Appearance, Playback, Library, Downloads, Sources, Extensions,
 * About), then the chosen section's groups. The core owns every setting: a change sends a
 * modified copy of the slice (`SetSettings`) or the narrower command the core offers (EQ,
 * ReplayGain, crossfade, output), and the page shows the slice the core sends back. The groups
 * come in the order every app uses ([SettingsLayout]). Appearance's looks are tried on the whole
 * app first (ADR-0046): the floating trial bar keeps or undoes them, and leaving the section undoes
 * what was not kept.
 */
@Composable
fun SettingsScreen(section: SettingsSection, state: CoreState) {
    val nav = LocalNav.current
    if (section == SettingsSection.Appearance) UndoTrialWhenLeft(section, state.trial)
    LazyColumn(Modifier.fillMaxSize().statusBarFade(), contentPadding = listPadding()) {
        item(key = "title") {
            val guide = rememberPluginGuide()
            ScreenTitle(stringResource(R.string.settings_title), Modifier.windowInsetsPadding(WindowInsets.statusBars).readingWidth()) {
                // Where the plugins are, their guide is a button away (ADR-0048).
                if (section == SettingsSection.Sources || section == SettingsSection.Extensions) JfButton(stringResource(R.string.about_plugin_guide), guide::open)
            }
        }
        item(key = "sections") {
            PillTabs(
                options = SettingsSection.entries,
                selected = section,
                label = { stringResource(sectionTitle(it)) },
                onSelect = nav::showSettingsSection,
                description = stringResource(R.string.settings_title),
                modifier = Modifier.readingWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 12.dp),
            )
        }
        SettingsLayout.groups(section).forEach { group(it, state) }
    }
}

/** Settings keep to Jellyfesh Web's reading width (layout.reading, 704) and its 16 dp sides. */
internal fun Modifier.readingWidth(): Modifier = widthIn(max = Tokens.Layout.reading.dp + 32.dp)

/**
 * A group of Settings as Jellyfesh Web draws it (Luminous): a card of Mist glass, without a live
 * blur layer of its own, with the group's heading inside ([title]; an [action] at its end, such as
 * Install from File…), then its rows.
 */
@Composable
internal fun SettingsCard(
    title: String?,
    modifier: Modifier = Modifier,
    action: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = rounded(Tokens.Radius.r2xl.dp)
    GlassSurface(
        modifier.readingWidth().fillMaxWidth().padding(horizontal = 16.dp, vertical = spaced(10.dp)),
        grade = GlassGrade.Mist,
        shape = shape,
        blur = false,
        raised = true,
    ) {
        CompositionLocalProvider(LocalGround provides Ground.Card) {
            // As the Mac's cards: 20 dp above the heading, 24 dp at the sides (with the rows' 16), 8 dp below.
            Column(Modifier.fillMaxWidth().clip(shape).padding(start = 8.dp, end = 8.dp, top = if (title != null) 20.dp else 4.dp, bottom = 8.dp)) {
                if (title != null) {
                    Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        JfText(title, style = JfType.section, maxLines = 2, modifier = Modifier.weight(1f).semantics { heading() })
                        if (action != null) HeadingAction { action() }
                    }
                }
                content()
            }
        }
    }
}

fun sectionTitle(section: SettingsSection): Int = when (section) {
    SettingsSection.Appearance -> R.string.settings_appearance
    SettingsSection.Playback -> R.string.settings_playback
    SettingsSection.Library -> R.string.settings_library
    SettingsSection.Downloads -> R.string.settings_downloads
    SettingsSection.Sources -> R.string.settings_sources
    SettingsSection.Extensions -> R.string.settings_extensions
    SettingsSection.About -> R.string.settings_about
}

/** One group of a settings page: its heading (when it has a name of its own) and its panel. */
private fun LazyListScope.group(group: SettingsGroup, state: CoreState) {
    when (group) {
        SettingsGroup.Theme -> theme(state)
        SettingsGroup.AccentColour -> accentColour(state.settings)
        SettingsGroup.Transparency -> transparency(state.settings, state.pro)
        SettingsGroup.Layout -> layout(state)
        SettingsGroup.NowPlayingBackdrop -> backdrop(state)
        SettingsGroup.Lyrics -> lyrics(state.settings)
        SettingsGroup.AppIcon -> item(key = "icon") { AppIconPicker(state.settings) }
        SettingsGroup.OpeningAnimation -> openingAnimation(state.settings)
        SettingsGroup.Customize -> customize(state)
        SettingsGroup.MiniPlayer -> miniPlayer(state.settings)
        SettingsGroup.Streaming -> streaming(state)
        SettingsGroup.Radio -> radio(state.settings)
        SettingsGroup.Output -> output(state)
        SettingsGroup.Crossfade -> crossfade(state.settings)
        SettingsGroup.VolumeLevelling -> volumeLevelling(state.settings)
        SettingsGroup.Equalizer -> item(key = "eq") { Equalizer(state.settings) }
        SettingsGroup.Startup -> startup(state.settings)
        SettingsGroup.MusicOnThisPhone -> musicOnThisPhone()
        SettingsGroup.MusicFolders -> musicFolders(state)
        SettingsGroup.WatchFolders -> watchFolders(state.settings)
        SettingsGroup.RescanLibrary -> rescan(state)
        SettingsGroup.DownloadFolder -> downloadFolder(state)
        SettingsGroup.DownloadQuality -> downloadQuality(state.settings)
        SettingsGroup.DownloadFileNames -> downloadFileNames()
        SettingsGroup.DownloadTags -> downloadTags(state.settings)
        SettingsGroup.DownloadExtras -> downloadExtras(state.settings)
        SettingsGroup.DownloadNetwork -> downloadNetwork(state.settings)
        SettingsGroup.DownloadSpace -> downloadSpace(state)
        SettingsGroup.AddSource -> addSource(state)
        SettingsGroup.Installed -> installed(state)
        SettingsGroup.CommunityPlugins -> communityPlugins(state)
        SettingsGroup.JellyfeshPro -> jellyfeshPro(state)
        SettingsGroup.InstalledExtensions -> installedExtensions(state)
        SettingsGroup.About -> about()
        SettingsGroup.Updates -> updates(state)
    }
}

/** Sends a modified copy of the settings slice. */
@Composable
private fun rememberEdit(settings: Settings): (Settings.() -> Settings) -> Unit {
    val graph = LocalGraph.current
    return { change -> graph.send(SettingsEdits.set(settings, change)) }
}

/** Tries a look on the whole app (ADR-0046): the trial bar keeps it or undoes it. */
@Composable
private fun rememberTry(settings: Settings): (Settings.() -> Settings) -> Unit {
    val graph = LocalGraph.current
    return { change -> graph.send(TrialModel.tryLooks(settings, change)) }
}

// ---- Appearance (docs/ui.md; docs/design-controls.md, "Preferences → Appearance") ----------------
// Grouped cards; every look is tried on the whole app first (TrySettings, ADR-0046), sliders while
// they move; Reduce Motion and Transparency and the mini player apply at once (SetSettings).

private fun LazyListScope.theme(state: CoreState) {
    val settings = state.settings
    item(key = "mode") {
        val edit = rememberTry(settings)
        SettingsCard(stringResource(R.string.appearance_theme)) {
            SettingColumn(null, stringResource(R.string.appearance_theme_desc)) {
                Row(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    AppearancePref.entries.forEach { pref ->
                        val label = stringResource(
                            when (pref) {
                                AppearancePref.System -> R.string.appearance_system
                                AppearancePref.Light -> R.string.appearance_light
                                AppearancePref.Dark -> R.string.appearance_dark
                            },
                        )
                        PreviewChoice(label, settings.appearance == pref, { edit { copy(appearance = pref) } }) {
                            ThemePreview(state, pref)
                        }
                    }
                }
            }
        }
    }
}

private fun LazyListScope.accentColour(settings: Settings) {
    item(key = "colour") {
        val edit = rememberTry(settings)
        val fixed = settings.hueSource as? HueSource.Fixed
        val dark = Jf.colors.dark
        val themeHue = Jf.colors.hue
        // The slider tries each hue while it moves; the slice's echo does not move it meanwhile.
        var hue by remember { mutableStateOf(fixed?.hue ?: themeHue) }
        var dragging by remember { mutableStateOf(false) }
        LaunchedEffect(fixed?.hue) { if (!dragging) hue = fixed?.hue ?: themeHue }
        val chosen = AccentChoices.swatchIndex(settings.hueSource)
        SettingsCard(stringResource(R.string.accent_title)) {
            SettingRow(stringResource(R.string.accent_follow_artwork), description = stringResource(R.string.accent_desc)) {
                JfSwitch(fixed == null, { follow -> edit { copy(hueSource = SettingsEdits.hue(if (follow) null else hue)) } })
            }
            if (fixed != null) {
                Divider()
                val swatchesLabel = stringResource(R.string.accent_title)
                Row(
                    Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 12.dp, vertical = 8.dp)
                        .selectableGroup()
                        .semantics { contentDescription = swatchesLabel },
                ) {
                    AccentChoices.SWATCH_HUES.forEachIndexed { i, swatch ->
                        Swatch(
                            colour = Color(AccentChoices.accent(swatch, dark)),
                            label = stringResource(swatchName(AccentChoices.SWATCH_NAMES[i])),
                            selected = i == chosen,
                            onClick = { edit { copy(hueSource = SettingsEdits.hue(swatch)) } },
                        )
                    }
                }
                Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    JfText(stringResource(R.string.accent_custom), style = JfType.settingTitle)
                    JfSlider(
                        value = hue,
                        range = 0f..359f,
                        step = 1f,
                        onChange = {
                            dragging = true
                            hue = it
                            edit { copy(hueSource = SettingsEdits.hue(it)) }
                        },
                        onChangeFinished = {
                            dragging = false
                            edit { copy(hueSource = SettingsEdits.hue(hue)) }
                        },
                        description = stringResource(R.string.colour_hue),
                        valueText = stringResource(R.string.hue_value, hue.toInt()),
                        track = Brush.horizontalGradient(AccentChoices.hueTrack(dark).map { Color(it) }),
                        modifier = Modifier.weight(1f),
                    )
                    Box(Modifier.size(28.dp).clip(CircleShape).background(Color(AccentChoices.accent(hue, dark))).border(2.dp, Jf.colors.glassEdge, CircleShape))
                }
            }
        }
    }
}

/** A swatch's name, by its id in [AccentChoices.SWATCH_NAMES]. */
private fun swatchName(id: String): Int = when (id) {
    "blue" -> R.string.accent_blue
    "cyan" -> R.string.accent_cyan
    "teal" -> R.string.accent_teal
    "green" -> R.string.accent_green
    "olive" -> R.string.accent_olive
    "orange" -> R.string.accent_orange
    "red" -> R.string.accent_red
    "rose" -> R.string.accent_rose
    "magenta" -> R.string.accent_magenta
    else -> R.string.accent_violet
}

private fun LazyListScope.transparency(settings: Settings, pro: org.jellyfesh.logic.core.ProSnapshot) {
    item(key = "transparency") {
        val edit = rememberEdit(settings)
        val look = rememberTry(settings)
        // The slider tries each value while it moves; the slice's echo does not move it meanwhile.
        var percent by remember { mutableStateOf(SettingsEdits.transparencyPercent(settings.transparency).toFloat()) }
        var dragging by remember { mutableStateOf(false) }
        LaunchedEffect(settings.transparency) { if (!dragging) percent = SettingsEdits.transparencyPercent(settings.transparency).toFloat() }
        SettingsCard(stringResource(R.string.transparency_title)) {
            SettingColumn(null, stringResource(R.string.transparency_desc)) {
                TransparencyPreview()
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    JfText(stringResource(R.string.transparency_solid), style = JfType.caption, color = Jf.colors.ink50)
                    JfSlider(
                        value = percent,
                        range = 0f..100f,
                        step = 5f,
                        enabled = !settings.reduceEffects,
                        onChange = {
                            dragging = true
                            percent = it
                            look { copy(transparency = SettingsEdits.transparency(it)) }
                        },
                        onChangeFinished = {
                            dragging = false
                            look { copy(transparency = SettingsEdits.transparency(percent)) }
                        },
                        description = stringResource(R.string.transparency_title),
                        valueText = stringResource(R.string.transparency_value, percent.toInt()),
                        modifier = Modifier.weight(1f),
                    )
                    JfText(stringResource(R.string.transparency_clear), style = JfType.caption, color = Jf.colors.ink50)
                }
            }
            Divider()
            GlassStyleChoice(settings, pro)
            Divider()
            PanelMaterialChoice(settings, solidOnly = settings.reduceEffects)
            Divider()
            SettingRow(stringResource(R.string.reduce_effects), description = stringResource(R.string.reduce_effects_desc)) {
                JfSwitch(settings.reduceEffects, { on -> edit { copy(reduceEffects = on) } })
            }
        }
    }
}

/**
 * Layout (v0.1.2, ADR-0050), two looks to try: Navigation, where the places are in a wide window, each with
 * a small picture, and Home, its sections as shelves or as columns of small rows. A window that has the tab
 * bar has nothing to choose of the first: a phone, but not one turned on its side.
 */
private fun LazyListScope.layout(state: CoreState) {
    val settings = state.settings
    item(key = "layout") {
        val edit = rememberTry(settings)
        SettingsCard(stringResource(R.string.layout_title)) {
            if (Layout.isWide(LocalWindowWidthDp.current)) {
                SettingColumn(stringResource(R.string.navigation_title), stringResource(R.string.navigation_desc)) {
                    Row(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Navigation.entries.forEach { navigation ->
                            PreviewChoice(stringResource(navigationName(navigation)), settings.navigation == navigation, {
                                if (navigation != settings.navigation) edit { copy(navigation = navigation) }
                            }) { NavigationPreview(navigation) }
                        }
                    }
                }
                Divider()
            }
            val home = stringResource(R.string.tab_home)
            SettingColumn(home, stringResource(R.string.home_layout_desc)) {
                SegmentedControl(
                    options = HomeLayout.entries,
                    selected = settings.homeLayout,
                    label = { stringResource(if (it == HomeLayout.Compact) R.string.home_layout_compact else R.string.home_layout_shelves) },
                    onSelect = { layout -> if (layout != settings.homeLayout) edit { copy(homeLayout = layout) } },
                    description = home,
                )
            }
        }
    }
}

private fun navigationName(navigation: Navigation): Int = when (navigation) {
    Navigation.Sidebar -> R.string.navigation_sidebar
    Navigation.TopBar -> R.string.navigation_top_bar
    Navigation.Rail -> R.string.navigation_rail
}

/** The app's window with its places in the panel, the rail or the bar, drawn small: the first one shown, and a page's lines. */
@Composable
private fun NavigationPreview(navigation: Navigation) {
    val colors = Jf.colors
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    Canvas(Modifier.fillMaxSize().graphicsLayer { scaleX = if (rtl) -1f else 1f }) {
        fun pill(x: Float, y: Float, w: Float, h: Float, colour: Color) =
            drawRoundRect(colour, Offset(x.dp.toPx(), y.dp.toPx()), Size(w.dp.toPx(), h.dp.toPx()), CornerRadius(h.dp.toPx() / 2))
        fun place(x: Float, y: Float, w: Float, first: Boolean) = pill(x, y, w, 3f, if (first) colors.accent else colors.ink30)
        drawRect(colors.sky)
        // Where the page begins, beside or under the places.
        val (left, top) = when (navigation) {
            Navigation.Sidebar -> {
                drawRect(colors.cloud, size = Size(20.dp.toPx(), size.height))
                repeat(4) { place(5f, 8f + it * 7f, if (it == 0) 11f else 9f, it == 0) }
                20f to 0f
            }
            Navigation.Rail -> {
                drawRect(colors.cloud, size = Size(11.dp.toPx(), size.height))
                repeat(4) { place(4f, 8f + it * 7f, 3f, it == 0) }
                11f to 0f
            }
            Navigation.TopBar -> {
                drawRect(colors.cloud, size = Size(size.width, 12.dp.toPx()))
                place(6f, 4.5f, 8f, true)
                repeat(3) { place(17f + it * 8f, 4.5f, 5f, false) }
                // The search field.
                drawRoundRect(colors.ink30, Offset(47.dp.toPx(), 3.dp.toPx()), Size(19.dp.toPx(), 6.dp.toPx()), CornerRadius(3.dp.toPx()), style = Stroke(1.dp.toPx()))
                0f to 12f
            }
        }
        pill(left + 6f, top + 7f, 22f, 4f, colors.ink70)
        pill(left + 6f, top + 15f, 32f, 3f, colors.ink30)
        pill(left + 6f, top + 22f, 28f, 3f, colors.ink30)
        drawCircle(colors.accent, 4.dp.toPx(), Offset(size.width - 9.dp.toPx(), size.height - 8.dp.toPx()))
    }
}

/**
 * Panel Material (v0.0.10): Solid or Frosted, for menus, sheets and popovers, which the core keeps
 * (`Settings.panel_material`). While Reduce Motion and Transparency is on (or the system asks for
 * less transparency) menus stay solid, and it says so.
 */
@Composable
private fun PanelMaterialChoice(settings: Settings, solidOnly: Boolean) {
    val edit = rememberTry(settings)
    val context = androidx.compose.ui.platform.LocalContext.current
    val chosen = settings.panelMaterial
    val systemSolid = remember(context) { org.jellyfesh.android.system.DeviceEffects.systemReducesTransparency(context) }
    val solid = solidOnly || systemSolid
    val title = stringResource(R.string.panel_material)
    SettingColumn(title, stringResource(if (solid) R.string.panel_material_solid_only else R.string.panel_material_desc)) {
        SegmentedControl(
            options = PanelMaterial.entries,
            selected = PanelMaterial.inUse(chosen, solid),
            label = { stringResource(if (it == PanelMaterial.Frosted) R.string.panel_frosted else R.string.transparency_solid) },
            onSelect = { material -> if (material != settings.panelMaterial) edit { copy(panelMaterial = material) } },
            description = title,
            enabled = !solid,
        )
    }
}

/**
 * Glass Style (ADR-0039, Jellyfesh Pro): a recipe over Misty's grades, each tile a pane in its style over the same
 * colours. Without Pro a style is tried all the same (ADR-0046): keeping one other than Standard opens the Pro sheet.
 */
@Composable
private fun GlassStyleChoice(settings: Settings, pro: org.jellyfesh.logic.core.ProSnapshot) {
    val edit = rememberTry(settings)
    val colors = Jf.colors
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            JfText(stringResource(R.string.glass_style), style = JfType.settingTitle)
            if (!org.jellyfesh.logic.settings.ProModel.allows(pro)) ProBadge()
        }
        JfText(stringResource(R.string.glass_style_desc), style = JfType.settingHelp, color = colors.ink70)
        Row(Modifier.selectableGroup().horizontalScroll(rememberScrollState()).padding(end = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            org.jellyfesh.logic.theme.GlassStyles.ALL.forEach { style ->
                val label = stringResource(glassStyleName(style))
                PreviewChoice(label, settings.glassStyle == style, {
                    if (style != settings.glassStyle) edit { copy(glassStyle = style) }
                }) { GlassStylePreview(style) }
            }
        }
    }
}

internal fun glassStyleName(style: org.jellyfesh.logic.core.GlassStyle): Int = when (style) {
    org.jellyfesh.logic.core.GlassStyle.Standard -> R.string.glass_standard
    org.jellyfesh.logic.core.GlassStyle.Clear -> R.string.glass_clear
    org.jellyfesh.logic.core.GlassStyle.Frosted -> R.string.panel_frosted
    org.jellyfesh.logic.core.GlassStyle.Smoked -> R.string.glass_smoked
    org.jellyfesh.logic.core.GlassStyle.Milky -> R.string.glass_milky
    org.jellyfesh.logic.core.GlassStyle.Deep -> R.string.glass_deep
}

/** A pane in [style] over two colours: the style's tint (its own or Veil's) at its alpha, no live blur. */
@Composable
private fun GlassStylePreview(style: org.jellyfesh.logic.core.GlassStyle) {
    val colors = Jf.colors
    val recipe = org.jellyfesh.android.ui.theme.previewRecipe(style)
    val veil = colors[org.jellyfesh.tokens.Tokens.Glass.tintVeil]
    val tint = org.jellyfesh.logic.theme.GlassStyles.tint(veil.toArgb(), recipe) { key -> colors.argb(key) }
    Box(Modifier.fillMaxSize().background(colors.sky)) {
        Box(Modifier.padding(start = 6.dp, top = 6.dp).size(30.dp).background(colors.accent, androidx.compose.foundation.shape.CircleShape))
        Box(Modifier.align(Alignment.BottomEnd).padding(end = 4.dp).size(34.dp).background(colors[org.jellyfesh.tokens.Tokens.Field.aurora2], androidx.compose.foundation.shape.CircleShape))
        Box(Modifier.fillMaxSize().padding(start = 18.dp, top = 10.dp, end = 8.dp, bottom = 10.dp).background(androidx.compose.ui.graphics.Color(tint), rounded(Tokens.Radius.rMd.dp)))
    }
}

/**
 * Now Playing Backdrop (ADR-0029 §6): Artwork, Blurred Cover or Misty, written as the core's Now
 * Playing Background (the core keeps the older style in step). The previews show the song's own
 * bakes where the core has them. Fluid (ADR-0039, Jellyfesh Pro) is tried without Pro too (ADR-0046:
 * keeping it opens the Pro sheet), and while it is drawn its motion follows.
 */
private fun LazyListScope.backdrop(state: CoreState) {
    val settings = state.settings
    item(key = "background") {
        val edit = rememberTry(settings)
        val dark = Jf.colors.dark
        val proActive = org.jellyfesh.logic.settings.ProModel.allows(state.pro)
        SettingsCard(stringResource(R.string.style_title)) {
            SettingColumn(null, stringResource(R.string.style_desc)) {
                Row(Modifier.selectableGroup().horizontalScroll(rememberScrollState()).padding(end = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    NowPlayingBackground.entries.forEach { background ->
                        val name = stringResource(
                            when (background) {
                                NowPlayingBackground.Artwork -> R.string.style_artwork
                                NowPlayingBackground.BlurredCover -> R.string.style_blurred_cover
                                NowPlayingBackground.Misty -> R.string.style_misty
                                NowPlayingBackground.Fluid -> R.string.style_fluid
                            },
                        )
                        val fluid = background == NowPlayingBackground.Fluid
                        // Fluid is tried without Pro too; keeping it opens the Pro sheet (ADR-0046).
                        PreviewChoice(name, settings.nowPlayingBackground == background, {
                            edit { copy(nowPlayingBackground = background) }
                        }, pro = fluid && !proActive) {
                            when (background) {
                                NowPlayingBackground.Misty -> MistyField(Modifier.fillMaxSize())
                                NowPlayingBackground.BlurredCover -> BakePreview(state.theme?.blurredCover(dark))
                                NowPlayingBackground.Artwork -> BakePreview(state.theme?.backdrop(dark))
                                NowPlayingBackground.Fluid -> org.jellyfesh.android.ui.theme.FluidPreview(state.theme, dark)
                            }
                        }
                    }
                }
                JfText(stringResource(R.string.style_fluid_desc), style = JfType.settingHelp, color = Jf.colors.ink70)
            }
            if (state.look.backdrop == NowPlayingBackground.Fluid) {
                Divider()
                val title = stringResource(R.string.fluid_motion)
                SettingColumn(title, null) {
                    SegmentedControl(
                        options = org.jellyfesh.logic.core.FluidMotion.entries,
                        selected = settings.fluidMotion,
                        label = {
                            stringResource(
                                when (it) {
                                    org.jellyfesh.logic.core.FluidMotion.Calm -> R.string.fluid_calm
                                    org.jellyfesh.logic.core.FluidMotion.Flowing -> R.string.fluid_flowing
                                    org.jellyfesh.logic.core.FluidMotion.Lively -> R.string.fluid_lively
                                },
                            )
                        },
                        onSelect = { motion -> if (motion != settings.fluidMotion) edit { copy(fluidMotion = motion) } },
                        description = title,
                    )
                }
            }
        }
    }
}

/** A backdrop's preview: the core's bake for the song playing, else a quiet stand-in. */
@Composable
private fun BakePreview(path: String?) {
    val image = path?.let { org.jellyfesh.android.images.rememberArtwork(LocalGraph.current.images, org.jellyfesh.android.images.ArtKey.File(it), 128) }
    if (image != null) {
        androidx.compose.foundation.Image(image, contentDescription = null, contentScale = androidx.compose.ui.layout.ContentScale.Crop, modifier = Modifier.fillMaxSize())
    } else {
        Box(Modifier.fillMaxSize().background(Jf.colors.ink30))
    }
}

/**
 * Settings › Appearance › Mini Player (ADR-0026 §4): on Android, Mini Player in Picture-in-Picture,
 * off by default, and the layout of its window (ADR-0049), at once and not a look to try: the page
 * does not show it. A device without picture-in-picture (low-RAM devices) says so, and has no Layout.
 */
private fun LazyListScope.miniPlayer(settings: Settings) {
    item(key = "mini-player") {
        val edit = rememberEdit(settings)
        val supported = LocalGraph.current.pictureInPictureSupported
        SettingsCard(stringResource(R.string.mini_player_title)) {
            SettingRow(
                stringResource(R.string.mini_player_pip),
                description = stringResource(if (supported) R.string.mini_player_pip_desc else R.string.mini_player_pip_unsupported),
            ) {
                JfSwitch(
                    settings.miniPlayer.androidPip && supported,
                    { on -> edit { copy(miniPlayer = miniPlayer.copy(androidPip = on)) } },
                    enabled = supported,
                )
            }
            if (supported) {
                val chosen = MiniPlayerPip.layout(settings.miniPlayer)
                Divider()
                SettingColumn(stringResource(R.string.layout_title), null) {
                    Row(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        MiniPlayerPip.LAYOUTS.forEach { layout ->
                            PreviewChoice(stringResource(if (layout == MiniPlayerLayout.Cover) R.string.mini_player_cover else R.string.mini_player_card), chosen == layout, {
                                if (layout != chosen) edit { copy(miniPlayer = miniPlayer.copy(layout = layout)) }
                            }) { MiniPlayerPreview(layout) }
                        }
                    }
                }
            }
        }
    }
}

/** The mini player over the field, drawn small: the cover with two lines and the progress line, or the cover alone. */
@Composable
private fun MiniPlayerPreview(layout: MiniPlayerLayout) {
    val colors = Jf.colors
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    Canvas(Modifier.fillMaxSize().background(colors.sky).graphicsLayer { scaleX = if (rtl) -1f else 1f }) {
        fun Float.px() = dp.toPx()
        val (width, height) = if (layout == MiniPlayerLayout.Cover) 32f to 32f else 54f to 22.6f
        val at = Offset((size.width - width.px()) / 2, (size.height - height.px()) / 2)
        fun box(x: Float, y: Float, w: Float, h: Float, corner: Float, brush: Brush) =
            drawRoundRect(brush, at + Offset(x.px(), y.px()), Size(w.px(), h.px()), CornerRadius(corner.px()))
        fun cover(x: Float, y: Float, side: Float, corner: Float) = box(
            x, y, side, side, corner,
            Brush.linearGradient(listOf(colors.accent, colors[Tokens.Field.aurora2]), at + Offset(x.px(), y.px()), at + Offset((x + side).px(), (y + side).px())),
        )
        // A soft edge under the window, as the system gives it.
        box(0f, 1f, width, height, 5f, SolidColor(Color.Black.copy(alpha = 0.12f)))
        if (layout == MiniPlayerLayout.Cover) {
            cover(0f, 0f, 32f, 5f)
        } else {
            box(0f, 0f, width, height, 5f, SolidColor(colors.cloud))
            cover(3f, 3f, 14f, 3f)
            box(21f, 6f, 24f, 2.5f, 1.25f, SolidColor(colors.ink70))
            box(21f, 11.5f, 16f, 2.5f, 1.25f, SolidColor(colors.ink30))
            box(4f, 19.4f, 46f, 1.2f, 0.6f, SolidColor(colors.ink10))
            box(4f, 19.4f, 18f, 1.2f, 0.6f, SolidColor(colors.accent))
        }
    }
}

private fun LazyListScope.openingAnimation(settings: Settings) {
    item(key = "opening-animation") {
        val edit = rememberEdit(settings)
        val opening = LocalGraph.current.opening
        val still = Jf.effects.reduceMotion
        SettingsCard(null) {
            SettingRow(stringResource(R.string.opening_animation), description = stringResource(R.string.opening_animation_desc)) {
                JfSwitch(
                    settings.openingAnimation,
                    { on ->
                        edit { copy(openingAnimation = on) }
                        // Turning it on plays it once over the window as it is.
                        if (on) opening.play(settings.appIcon, still)
                    },
                )
            }
        }
    }
}

/** Appearance › Lyrics: the only place the lyrics settings live (docs/ui.md). */
private fun LazyListScope.lyrics(settings: Settings) {
    item(key = "lyrics") {
        val edit = rememberTry(settings)
        SettingsCard(stringResource(R.string.np_lyrics)) {
            SettingColumn(stringResource(R.string.lyrics_size), null) {
                SegmentedControl(
                    options = LyricsSize.entries,
                    selected = settings.lyricsSize,
                    label = {
                        stringResource(
                            when (it) {
                                LyricsSize.Small -> R.string.lyrics_size_small
                                LyricsSize.Medium -> R.string.lyrics_size_medium
                                LyricsSize.Large -> R.string.lyrics_size_large
                            },
                        )
                    },
                    onSelect = { edit { copy(lyricsSize = it) } },
                    description = stringResource(R.string.lyrics_size),
                )
            }
            Divider()
            SettingColumn(stringResource(R.string.lyrics_align), null) {
                SegmentedControl(
                    options = LyricsAlign.entries,
                    selected = settings.lyricsAlign,
                    label = { stringResource(if (it == LyricsAlign.Center) R.string.lyrics_align_centre else R.string.lyrics_align_start) },
                    onSelect = { edit { copy(lyricsAlign = it) } },
                    description = stringResource(R.string.lyrics_align),
                )
            }
            Divider()
            SettingRow(stringResource(R.string.show_translation), description = stringResource(R.string.show_translation_desc)) {
                JfSwitch(settings.showTranslation, { on -> edit { copy(showTranslation = on) } })
            }
            Divider()
            SettingRow(stringResource(R.string.show_romanization), description = stringResource(R.string.show_romanization_desc)) {
                JfSwitch(settings.showRomanization, { on -> edit { copy(showRomanization = on) } })
            }
            Divider()
            SettingRow(stringResource(R.string.gradual_change), description = stringResource(R.string.gradual_change_desc)) {
                JfSwitch(settings.lyricsGradual, { on -> edit { copy(lyricsGradual = on) } })
            }
            Divider()
            // Desktop Lyrics, the other v0.0.7 switch here, is for desktops (docs/ui.md, Allowed differences).
            SettingRow(stringResource(R.string.show_lyrics_bar), description = stringResource(R.string.show_lyrics_bar_desc)) {
                JfSwitch(settings.showLyricsBar, { on -> edit { copy(showLyricsBar = on) } })
            }
        }
    }
}

/**
 * A choice with a small picture above its label (Theme, Glass Style, Now Playing background), as the
 * Mac draws it: a 72 × 48 picture with r-md corners, 4 dp inside a ring with r-lg corners (line-soft;
 * the chosen one's 2 dp of accent), the name under it, 11 sp, semibold in accent text when chosen.
 * Nothing fills the choice when pressed or chosen; a choice that needs Jellyfesh Pro carries the Pro
 * badge on the ring's top end corner ([pro]). The name wraps rather than being cut off.
 */
@Composable
private fun PreviewChoice(label: String, selected: Boolean, onClick: () -> Unit, pro: Boolean = false, preview: @Composable () -> Unit) {
    val colors = Jf.colors
    val ring = rounded(Tokens.Radius.rLg.dp)
    Column(
        Modifier
            .widthIn(min = 80.dp, max = 112.dp)
            .selectable(selected, remember { MutableInteractionSource() }, indication = null, role = Role.RadioButton, onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Box {
            Box(
                Modifier
                    .border(if (selected) 2.dp else 1.dp, if (selected) colors.accent else colors.lineSoft, ring)
                    .padding(4.dp)
                    .size(width = 72.dp, height = 48.dp)
                    .clip(rounded(Tokens.Radius.rMd.dp)),
            ) { preview() }
            if (pro) ProBadge(Modifier.align(Alignment.TopEnd).offset(x = 4.dp, y = (-4).dp))
        }
        JfText(
            label,
            style = JfType.style(11f, 1.3f, if (selected) 600 else 400),
            color = if (selected) colors.accentText else colors.ink70,
            maxLines = 2,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
    }
}

/** A small window in the core's colours: the field, a card, two ink lines and the accent (light, dark, or both for System). */
@Composable
private fun ThemePreview(state: CoreState, pref: AppearancePref) {
    val palettes = when (pref) {
        AppearancePref.Light -> listOf(Palette.of(state.theme, false))
        AppearancePref.Dark -> listOf(Palette.of(state.theme, true))
        AppearancePref.System -> listOf(Palette.of(state.theme, false), Palette.of(state.theme, true))
    }
    Canvas(Modifier.fillMaxSize()) {
        val part = size.width / palettes.size
        palettes.forEachIndexed { i, p ->
            val x = i * part
            drawRect(Color(p[Tokens.Field.sky.name]), Offset(x, 0f), Size(part, size.height))
            val card = 6.dp.toPx()
            drawRoundRect(Color(p[Tokens.Glass.cloud.name]), Offset(x + card, card), Size(part - 2 * card, size.height - 2 * card), CornerRadius(4.dp.toPx()))
            drawRoundRect(Color(p[Tokens.Ink.ink90.name]), Offset(x + 2 * card, 2 * card), Size((part - 4 * card) * 0.7f, 3.dp.toPx()), CornerRadius(2.dp.toPx()))
            drawRoundRect(Color(p[Tokens.Ink.ink50.name]), Offset(x + 2 * card, 2 * card + 6.dp.toPx()), Size((part - 4 * card) * 0.45f, 3.dp.toPx()), CornerRadius(2.dp.toPx()))
            drawCircle(Color(p[Tokens.Accent.accent.name]), 4.dp.toPx(), Offset(x + part - 2 * card, size.height - 2 * card))
        }
    }
}

/**
 * An accent swatch, as the Mac draws it: a 26 dp dot in a 48 dp target, the chosen one ringed in
 * ink-90 (2 dp, 1 dp outside the dot); a press sinks it to 92 %.
 */
@Composable
private fun Swatch(colour: Color, label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = Jf.colors
    val interaction = remember { MutableInteractionSource() }
    Box(
        Modifier
            .size(TouchTarget)
            .selectable(selected, interaction, indication = null, role = Role.RadioButton, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.size(32.dp).pressScale(interaction).then(if (selected) Modifier.border(2.dp, colors.ink90, CircleShape) else Modifier), contentAlignment = Alignment.Center) {
            Box(Modifier.size(26.dp).clip(CircleShape).background(colour))
        }
    }
}

/** The transparency's live preview: Veil glass over the Misty field with the accent behind it. */
@Composable
private fun TransparencyPreview() {
    val colors = Jf.colors
    Box(Modifier.fillMaxWidth().height(64.dp).clip(rounded(Tokens.Radius.rMd.dp))) {
        MistyField(Modifier.fillMaxSize())
        Box(Modifier.padding(start = 16.dp).size(40.dp).align(Alignment.CenterStart).clip(CircleShape).background(colors.accent))
        GlassSurface(Modifier.padding(start = 36.dp, top = 14.dp, bottom = 14.dp, end = 16.dp).fillMaxSize(), grade = GlassGrade.Veil, shape = RoundedCornerShape(Tokens.Radius.rSm.dp)) {}
    }
}

// ---- Playback -------------------------------------------------------------------------------------

private fun LazyListScope.output(state: CoreState) {
    item(key = "output") {
        val graph = LocalGraph.current
        LaunchedEffect(Unit) { graph.send(Command.RefreshDevices) }
        val devices = state.devices
        SettingsCard(stringResource(R.string.output_title)) {
            SettingColumn(stringResource(R.string.np_output_device), stringResource(R.string.output_desc)) {}
            Column(Modifier.selectableGroup()) {
                DeviceChoice(stringResource(R.string.np_system_default), PlayerModel.isSelected(devices, null)) { graph.send(Command.SetOutputDevice(null)) }
                devices.devices.forEach { d ->
                    Divider()
                    DeviceChoice(d.name, PlayerModel.isSelected(devices, d.id)) { graph.send(Command.SetOutputDevice(d.id)) }
                }
            }
        }
    }
}

private fun LazyListScope.crossfade(settings: Settings) {
    item(key = "crossfade") {
        val graph = LocalGraph.current
        val cf = settings.crossfade
        var seconds by remember(cf.durationMs) { mutableStateOf(cf.durationMs / 1_000f) }
        SettingsCard(stringResource(R.string.crossfade_title)) {
            SettingRow(stringResource(R.string.crossfade_title), description = stringResource(R.string.crossfade_desc)) {
                JfSwitch(cf.enabled, { graph.send(Command.SetCrossfade(cf.copy(enabled = it))) })
            }
            Divider()
            Column(Modifier.padding(horizontal = 16.dp, vertical = 4.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    JfText(stringResource(R.string.crossfade_length), style = JfType.listTitle, modifier = Modifier.weight(1f))
                    JfText(stringResource(R.string.seconds_value, seconds.toInt()), style = JfType.time, color = Jf.colors.ink70)
                }
                JfSlider(
                    value = seconds,
                    range = 1f..12f,
                    step = 1f,
                    enabled = cf.enabled,
                    onChange = { seconds = it },
                    onChangeFinished = { graph.send(Command.SetCrossfade(SettingsEdits.crossfade(cf, seconds))) },
                    description = stringResource(R.string.crossfade_length),
                    valueText = stringResource(R.string.seconds_value, seconds.toInt()),
                )
            }
            Divider()
            SettingRow(stringResource(R.string.album_continuity), description = stringResource(R.string.album_continuity_desc)) {
                JfSwitch(cf.albumContinuity, { graph.send(Command.SetCrossfade(cf.copy(albumContinuity = it))) }, enabled = cf.enabled)
            }
        }
    }
}

/** Volume Levelling: the ReplayGain control and its preamp. */
private fun LazyListScope.volumeLevelling(settings: Settings) {
    item(key = "rg") {
        val graph = LocalGraph.current
        var preamp by remember(settings.preampDb) { mutableStateOf(settings.preampDb) }
        SettingsCard(stringResource(R.string.replaygain_title)) {
            SettingColumn(stringResource(R.string.replaygain_control), stringResource(R.string.replaygain_desc)) {
                SegmentedControl(
                    options = ReplayGainMode.entries,
                    selected = settings.replaygainMode,
                    label = {
                        stringResource(
                            when (it) {
                                ReplayGainMode.Off -> R.string.rg_off
                                ReplayGainMode.Track -> R.string.rg_track
                                ReplayGainMode.Album -> R.string.rg_album
                            },
                        )
                    },
                    onSelect = { graph.send(Command.SetReplayGain(it, preamp)) },
                    description = stringResource(R.string.replaygain_control),
                )
            }
            DecibelSlider(
                title = stringResource(R.string.preamp),
                value = preamp,
                range = -15f..15f,
                enabled = settings.replaygainMode != ReplayGainMode.Off,
                onChange = { preamp = SettingsEdits.preamp(it) },
                onChangeFinished = { graph.send(Command.SetReplayGain(settings.replaygainMode, preamp)) },
            )
        }
    }
}

/**
 * Settings › Playback › Streaming (ADR-0026 §1): Streaming Quality, the same setting as the bar's
 * quality menu, with Master and Hi-Res where a source offers them (ADR-0029 §2). Auto is Lossless,
 * or High on a metered connection; the core decides.
 */
private fun LazyListScope.streaming(state: CoreState) {
    val settings = state.settings
    item(key = "streaming") {
        val edit = rememberEdit(settings)
        SettingsCard(stringResource(R.string.streaming_title)) {
            SettingColumn(stringResource(R.string.streaming_quality), stringResource(R.string.streaming_quality_desc)) {}
            Column(Modifier.selectableGroup()) {
                // Master and Hi-Res where a source offers them (v0.0.10), as the quality menu lists them.
                QualityMenus.settingsLevels(state.sources.plugins, settings.streamingQuality).forEachIndexed { i, level ->
                    if (i > 0) Divider()
                    ChoiceRow(stringResource(streamingQualityName(level)), level == settings.streamingQuality, {
                        if (level != settings.streamingQuality) edit { copy(streamingQuality = level) }
                    }, inset = 16.dp)
                }
            }
        }
    }
}

// ---- Downloads (ADR-0025 §2; docs/ui.md, "Settings") --------------------------------------------
// The core keeps each setting and decides what it means (the folder, the file names, whether a
// download waits); the page shows them and sends changes.

/**
 * Folder: Ask Each Time (ADR-0041: Download opens the Download sheet first), then where downloads go, the
 * core's (Music/Jellyfesh in shared storage).
 */
private fun LazyListScope.downloadFolder(state: CoreState) {
    item(key = "download-folder") {
        val edit = rememberEdit(state.settings)
        SettingsCard(stringResource(R.string.download_folder)) {
            SettingRow(stringResource(R.string.download_ask_each_time), description = stringResource(R.string.download_ask_each_time_desc)) {
                JfSwitch(state.settings.downloads.askEachTime, { on -> edit { copy(downloads = this.downloads.copy(askEachTime = on)) } })
            }
            if (state.downloads.folder.isNotBlank()) {
                Divider()
                SettingColumn(null, state.downloads.folder) {}
            }
            // Android 8 and 9 once storage access was refused (ADR-0025 §2).
            org.jellyfesh.android.ui.library.StorageOffNotice()
        }
    }
}

/** Quality: Original (the file exactly as the server keeps it), High, Normal or Low. */
private fun LazyListScope.downloadQuality(settings: Settings) {
    item(key = "download-quality") {
        val edit = rememberEdit(settings)
        val current = settings.downloads.quality
        SettingsCard(stringResource(R.string.download_quality)) {
            Column(Modifier.selectableGroup()) {
                DownloadQuality.entries.forEachIndexed { i, quality ->
                    if (i > 0) Divider()
                    val choose = { if (quality != current) edit { copy(downloads = downloads.copy(quality = quality)) } }
                    if (quality == DownloadQuality.Original) {
                        NotedChoice(stringResource(downloadQualityName(quality)), stringResource(R.string.download_original_desc), quality == current, choose)
                    } else {
                        ChoiceRow(stringResource(downloadQualityName(quality)), quality == current, choose, inset = 16.dp)
                    }
                }
            }
        }
    }
}

internal fun downloadQualityName(quality: DownloadQuality): Int = when (quality) {
    DownloadQuality.Original -> R.string.download_original
    DownloadQuality.High -> R.string.streaming_high
    DownloadQuality.Normal -> R.string.streaming_normal
    DownloadQuality.Low -> R.string.streaming_low
}

/**
 * File Names (ADR-0034 §1): the template's parts as chips (tap one for Move Left, Move Right and
 * Remove), buttons that add a part at the end, the core's preview and what is wrong, Edit as Text
 * (saved once typing pauses) and Use Default. The parts, edits and issues are the core's;
 * [NameDraft] saves only what the core says is valid, and a draft that is not stays with its issue.
 */
private fun LazyListScope.downloadFileNames() {
    item(key = "download-names") {
        val graph = LocalGraph.current
        val overlays = LocalOverlays.current
        val saved = graph.store.state.collectAsState().value.settings.downloads.nameTemplate
        var draft by remember { mutableStateOf(NameDraft.of(saved)) }
        var typing by remember { mutableStateOf(false) }
        var asText by remember { mutableStateOf(false) }
        LaunchedEffect(saved) { if (!typing) draft = draft.follow(saved) }
        val applyChange: (NameDraft.Change?) -> Unit = { change ->
            if (change != null) {
                draft = change.draft
                change.save?.let { template ->
                    val latest = graph.store.state.value.settings
                    graph.send(SettingsEdits.set(latest) { copy(downloads = downloads.copy(nameTemplate = template)) })
                }
            }
        }
        LaunchedEffect(draft.text, typing) {
            if (!typing) return@LaunchedEffect
            delay(DownloadSettingsModel.TEMPLATE_SAVE_DELAY_MS)
            typing = false
            graph.client?.let { core -> applyChange(runCatching { draft.commit(core) }.getOrNull()) }
        }
        val edit: (NameEdit) -> Unit = { e -> graph.client?.let { core -> applyChange(runCatching { draft.edit(core, e) }.getOrNull()) } }
        val shown = remember(draft.text) { runCatching { graph.client?.downloadTemplate(draft.text) }.getOrNull() ?: ShownTemplate.NONE }
        val names = shown.parts.map { namePartName(it) }
        val title = stringResource(R.string.download_file_names)
        val partsLabel = stringResource(R.string.download_name_parts)
        val moveLeft = stringResource(R.string.download_move_left)
        val moveRight = stringResource(R.string.download_move_right)
        val remove = stringResource(R.string.download_remove_part)
        val colors = Jf.colors
        SettingsCard(title) {
            Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                JfText(stringResource(R.string.download_file_names_desc), style = JfType.settingHelp, color = colors.ink70)
                Row(
                    Modifier.horizontalScroll(rememberScrollState()).semantics { contentDescription = partsLabel },
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    shown.parts.forEachIndexed { i, part ->
                        val name = names[i]
                        val actions = listOfNotNull(
                            SheetAction(moveLeft, R.drawable.ic_back) { edit(NameEdit.Move(i, i - 1)) }.takeIf { DownloadSettingsModel.canMoveLeft(i) },
                            SheetAction(moveRight, R.drawable.ic_chevron_right) { edit(NameEdit.Move(i, i + 1)) }
                                .takeIf { DownloadSettingsModel.canMoveRight(i, shown.parts.size) },
                            SheetAction(remove, R.drawable.ic_trash, destructive = true) { edit(NameEdit.Remove(i)) },
                        )
                        JfButton(namePartChip(part, name), { overlays.showActions(name, null, actions) }, kind = ButtonKind.Small, description = name)
                    }
                }
                JfText(stringResource(R.string.download_add_part), style = JfType.settingHelp, color = colors.ink70)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    DownloadSettingsModel.FIELDS.forEach { field ->
                        JfButton(nameFieldName(field), { edit(NameEdit.Add(NamePart.Field(field))) }, kind = ButtonKind.Small)
                    }
                    DownloadSettingsModel.MARKS.forEach { mark ->
                        val name = namePartName(mark)
                        JfButton("${DownloadSettingsModel.symbol(mark)}  $name", { edit(NameEdit.Add(mark)) }, kind = ButtonKind.Small, description = name)
                    }
                }
                if (shown.preview.isNotEmpty()) {
                    JfText(stringResource(R.string.download_preview, shown.preview), style = JfType.small, color = colors.ink90)
                }
                shown.issues.firstOrNull()?.let { issue ->
                    JfText(nameIssueText(issue), style = JfType.small, color = if (DownloadSettingsModel.isError(issue)) colors.danger else colors.ink70)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    JfButton(stringResource(R.string.download_edit_as_text), { asText = !asText }, kind = ButtonKind.Small, on = asText)
                    if (!draft.isDefault) {
                        JfButton(
                            stringResource(R.string.download_use_default),
                            { graph.client?.let { core -> applyChange(runCatching { draft.commit(core, NameDraft.DEFAULT_TEMPLATE) }.getOrNull()) } },
                            kind = ButtonKind.Small,
                        )
                    }
                }
                if (asText) {
                    JfTextField(draft.text, {
                        draft = draft.type(it)
                        typing = true
                    }, title)
                }
            }
        }
    }
}

/** A field's name, the same in every app (docs/translations.md, "Downloads (v0.1.0)"). */
@Composable
private fun nameFieldName(field: NameField): String = stringResource(
    when (field) {
        NameField.Artist -> R.string.download_field_artist
        NameField.AlbumArtist -> R.string.download_field_album_artist
        NameField.Album -> R.string.download_field_album
        NameField.Title -> R.string.download_field_title
        NameField.Track -> R.string.download_field_track
        NameField.Disc -> R.string.download_field_disc
        NameField.Year -> R.string.download_field_year
        NameField.Source -> R.string.download_field_source
    },
)

/** A part's name, for its chip's sheet and TalkBack: a field's name, Folder, Space, Dash, Dot, or the typed text. */
@Composable
private fun namePartName(part: NamePart): String = when (part) {
    is NamePart.Field -> nameFieldName(part.field)
    NamePart.Folder -> stringResource(R.string.download_part_folder)
    is NamePart.Separator -> stringResource(
        when (part.separator) {
            NameSeparator.Space -> R.string.download_part_space
            NameSeparator.Dash -> R.string.download_part_dash
            NameSeparator.Dot -> R.string.download_part_dot
        },
    )
    is NamePart.Text -> part.text
}

/** What a part's chip shows: a field's name, the folder break's or a separator's symbol, or typed text in quotes. */
private fun namePartChip(part: NamePart, name: String): String =
    DownloadSettingsModel.symbol(part) ?: if (part is NamePart.Text) "“${part.text}”" else name

/** What is wrong with a template, in words. */
@Composable
private fun nameIssueText(issue: NameIssue): String = when (issue) {
    NameIssue.Empty -> stringResource(R.string.download_issue_empty)
    is NameIssue.UnknownField -> stringResource(R.string.download_issue_unknown_field, "{${issue.name}}")
    NameIssue.Unclosed -> stringResource(R.string.download_issue_unclosed)
    NameIssue.EmptyFolder -> stringResource(R.string.download_issue_empty_folder)
    NameIssue.EndsWithFolder -> stringResource(R.string.download_issue_ends_with_folder)
    NameIssue.NoTitle -> stringResource(R.string.download_issue_no_title)
}

/** Tags (ADR-0034 §3): Add Missing Tags (off keeps originals byte for byte) and a checkbox per tag written. */
private fun LazyListScope.downloadTags(settings: Settings) {
    item(key = "download-tags") {
        val edit = rememberEdit(settings)
        val downloads = settings.downloads
        SettingsCard(stringResource(R.string.download_tags)) {
            JfText(
                stringResource(R.string.download_tags_desc),
                Modifier.padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 8.dp),
                style = JfType.small,
                color = Jf.colors.ink70,
            )
            SettingRow(stringResource(R.string.download_add_missing), description = stringResource(R.string.download_add_missing_desc)) {
                JfSwitch(downloads.addMissingTags, { on -> edit { copy(downloads = this.downloads.copy(addMissingTags = on)) } })
            }
            Divider()
            // Greyed while they change nothing: Original quality with Add Missing Tags off.
            val apply = DownloadSettingsModel.tagsApply(downloads)
            DownloadSettingsModel.TAGS.forEach { tag ->
                TagCheckRow(downloadTagName(tag.key), tag.of(downloads.tags), enabled = apply) { on ->
                    edit { copy(downloads = this.downloads.copy(tags = tag.with(this.downloads.tags, on))) }
                }
            }
        }
    }
}

/** A tag's name: the fields' names, Genre, Cover and Lyrics. */
@Composable
internal fun downloadTagName(key: String): String = stringResource(
    when (key) {
        "title" -> R.string.download_field_title
        "artist" -> R.string.download_field_artist
        "album" -> R.string.download_field_album
        "album_artist" -> R.string.download_field_album_artist
        "track" -> R.string.download_field_track
        "disc" -> R.string.download_field_disc
        "year" -> R.string.download_field_year
        "genre" -> R.string.download_tag_genre
        "cover" -> R.string.download_tag_cover
        else -> R.string.download_lyrics
    },
)

/** A checkbox row: the whole row toggles, and TalkBack reads it as a checkbox; greyed and inert when not [enabled]. */
@Composable
internal fun TagCheckRow(label: String, checked: Boolean, enabled: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .toggleable(checked, enabled = enabled, role = Role.Checkbox, onValueChange = onChange)
            .graphicsLayer { alpha = if (enabled) 1f else DISABLED_ALPHA }
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        CheckMark(checked)
        JfText(label, style = JfType.body, color = Jf.colors.ink90)
    }
}

/** Lyrics and Cover Files (ADR-0034 §2): an .lrc file beside each song, and each album's cover image. */
private fun LazyListScope.downloadExtras(settings: Settings) {
    item(key = "download-extras") {
        val edit = rememberEdit(settings)
        val downloads = settings.downloads
        SettingsCard(stringResource(R.string.download_extras)) {
            SettingRow(stringResource(R.string.download_lrc_files), description = stringResource(R.string.download_lrc_files_desc)) {
                JfSwitch(downloads.saveLrcFiles, { on -> edit { copy(downloads = this.downloads.copy(saveLrcFiles = on)) } })
            }
            Divider()
            SettingRow(stringResource(R.string.download_cover_image), description = stringResource(R.string.download_cover_image_desc)) {
                JfSwitch(downloads.saveCoverImage, { on -> edit { copy(downloads = this.downloads.copy(saveCoverImage = on)) } })
            }
        }
    }
}

/** Network: Pause on Metered Connections (downloads wait on a metered connection; the core's `wifi_only`) and Downloads at Once, 1 to 4. */
private fun LazyListScope.downloadNetwork(settings: Settings) {
    item(key = "download-network") {
        val edit = rememberEdit(settings)
        val downloads = settings.downloads
        SettingsCard(stringResource(R.string.download_network)) {
            SettingRow(stringResource(R.string.download_pause_metered), description = stringResource(R.string.download_pause_metered_desc)) {
                JfSwitch(downloads.wifiOnly, { on -> edit { copy(downloads = this.downloads.copy(wifiOnly = on)) } })
            }
            Divider()
            SettingColumn(stringResource(R.string.download_at_once), null) {
                SegmentedControl(
                    options = DownloadSettingsModel.AT_ONCE,
                    selected = DownloadSettingsModel.atOnce(downloads.atOnce),
                    label = { it.toString() },
                    onSelect = { n -> edit { copy(downloads = this.downloads.copy(atOnce = n)) } },
                    description = stringResource(R.string.download_at_once),
                )
            }
        }
    }
}

/** Space Used, and Remove All Downloads…, which asks first. */
private fun LazyListScope.downloadSpace(state: CoreState) {
    item(key = "download-space") {
        val graph = LocalGraph.current
        val overlays = LocalOverlays.current
        val context = LocalContext.current
        val downloads = state.downloads
        val title = stringResource(R.string.download_remove_all_title)
        val message = stringResource(R.string.download_remove_all_message)
        val confirm = stringResource(R.string.download_remove_all_confirm)
        SettingsCard(null) {
            SettingRow(stringResource(R.string.download_space), description = Formatter.formatFileSize(context, downloads.bytesUsed))
            Divider()
            Row(Modifier.padding(16.dp)) {
                JfButton(
                    stringResource(R.string.download_remove_all),
                    { overlays.confirm(title, message, confirm, destructive = true) { graph.send(Command.RemoveAllDownloads) } },
                    style = ButtonStyle.Danger,
                    enabled = DownloadSettingsModel.canRemoveAll(downloads),
                )
            }
        }
    }
}

/** A choice with a line under its label (Original: "The file exactly as your server keeps it."). */
@Composable
private fun NotedChoice(label: String, note: String, selected: Boolean, onClick: () -> Unit) {
    val colors = Jf.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .selectable(selected, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            JfText(label, style = JfType.listTitle.copy(fontSize = JfType.body.fontSize), color = if (selected) colors.accentText else colors.ink90, maxLines = 1)
            JfText(note, style = JfType.settingHelp, color = colors.ink70)
        }
        if (selected) JfIcon(R.drawable.ic_check, colors.accentText, size = 20.dp)
    }
}

/**
 * Settings › Playback › Radio (ADR-0040): Explore, how far Radio reaches from the liked songs, from
 * Familiar to Adventurous. The core keeps it and applies it from Radio's next refill.
 */
private fun LazyListScope.radio(settings: Settings) {
    item(key = "radio") {
        val graph = LocalGraph.current
        SettingsCard(stringResource(R.string.radio)) {
            val title = stringResource(R.string.radio_explore)
            SettingColumn(title, stringResource(R.string.radio_explore_desc)) {
                SegmentedControl(
                    options = RadioModel.exploreSteps,
                    selected = settings.radioExplore,
                    label = { stringResource(exploreName(it)) },
                    onSelect = { step -> RadioModel.explore(settings, step)?.let(graph::send) },
                    description = title,
                )
            }
        }
    }
}

/** An Explore step's name. */
private fun exploreName(step: RadioExplore): Int = when (step) {
    RadioExplore.Familiar -> R.string.radio_explore_familiar
    RadioExplore.Balanced -> R.string.radio_explore_balanced
    RadioExplore.Adventurous -> R.string.radio_explore_adventurous
}

private fun LazyListScope.startup(settings: Settings) {
    item(key = "startup") {
        val edit = rememberEdit(settings)
        SettingsCard(stringResource(R.string.startup_title)) {
            SettingRow(stringResource(R.string.resume_title), description = stringResource(R.string.resume_desc)) {
                JfSwitch(settings.resumeOnLaunch, { on -> edit { copy(resumeOnLaunch = on) } })
            }
        }
    }
}

@Composable
private fun DeviceChoice(name: String, selected: Boolean, onClick: () -> Unit) {
    ChoiceRow(name, selected, onClick, inset = 16.dp)
}

/** A title, the value in dB and a slider in 0.5 dB steps (the preamps). */
@Composable
private fun DecibelSlider(
    title: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    enabled: Boolean,
    onChange: (Float) -> Unit,
    onChangeFinished: () -> Unit,
) {
    Column(Modifier.padding(horizontal = 16.dp, vertical = 4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            JfText(title, style = JfType.listTitle, modifier = Modifier.weight(1f))
            JfText(stringResource(R.string.db_value, EqLabels.gain(value)), style = JfType.time, color = Jf.colors.ink70)
        }
        JfSlider(
            value = value,
            range = range,
            step = 0.5f,
            enabled = enabled,
            onChange = onChange,
            onChangeFinished = onChangeFinished,
            description = title,
            valueText = stringResource(R.string.db_value, EqLabels.gain(value)),
        )
    }
}

/**
 * The equalizer (docs/ui.md): the switch, the Preset picker (the core's `eq_presets()`, and
 * Custom once a band moves), the preamp, the ten bands (±12 dB in 0.5 dB steps) and Reset to
 * Flat. Sliders send while dragging at most every 60 ms, and once when the finger lifts.
 */
@Composable
private fun Equalizer(settings: Settings) {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val presets by rememberQuery(Unit) { it.eqPresets() }
    val known = (presets as? QueryResult.Ok)?.value.orEmpty()
    var eq by remember(settings.eq) { mutableStateOf(settings.eq) }
    var lastSent by remember { mutableStateOf(0L) }
    fun send(force: Boolean) {
        val now = System.currentTimeMillis()
        if (force || now - lastSent >= 60) {
            lastSent = now
            graph.send(Command.SetEq(eq))
        }
    }
    val presetTitle = stringResource(R.string.eq_preset)
    SettingsCard(stringResource(R.string.eq_title)) {
        SettingRow(stringResource(R.string.eq_title)) {
            JfSwitch(eq.enabled, {
                eq = eq.copy(enabled = it)
                send(true)
            })
        }
        Divider()
        val choose = {
            overlays.showSheet(presetTitle) { dismiss ->
                val current = EqPresets.choice(eq, known)
                Column(Modifier.selectableGroup().padding(top = 4.dp)) {
                    EqPresets.options(eq, known).forEach { option ->
                        ChoiceRow(eqChoiceLabel(option), option == current, {
                            dismiss()
                            if (option != current) {
                                eq = EqPresets.select(eq, option, known)
                                send(true)
                            }
                        })
                    }
                }
            }
        }
        SettingRow(presetTitle) {
            // Nothing until the core's presets have answered, rather than a passing "Custom".
            if (presets is QueryResult.Ok) {
                val chosen = eqChoiceLabel(EqPresets.choice(eq, known))
                JfButton(chosen, choose, menu = true, enabled = eq.enabled && known.isNotEmpty(), description = "$presetTitle, $chosen")
            }
        }
        Divider()
        DecibelSlider(
            title = stringResource(R.string.preamp),
            value = eq.preampDb,
            range = -SettingsEdits.EQ_RANGE_DB..SettingsEdits.EQ_RANGE_DB,
            enabled = eq.enabled,
            onChange = {
                eq = SettingsEdits.eqPreamp(eq, it)
                send(false)
            },
            onChangeFinished = { send(true) },
        )
        Row(
            Modifier.fillMaxWidth().height(220.dp).padding(horizontal = 4.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
        ) {
            eq.bands.forEachIndexed { i, band ->
                Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                    JfText(EqLabels.gain(band.gainDb), style = JfType.micro, color = Jf.colors.ink50, maxLines = 1)
                    VerticalBandSlider(
                        value = band.gainDb,
                        range = -SettingsEdits.EQ_RANGE_DB..SettingsEdits.EQ_RANGE_DB,
                        step = 0.5f,
                        enabled = eq.enabled,
                        onChange = {
                            eq = SettingsEdits.eqGain(eq, i, it)
                            send(false)
                        },
                        onChangeFinished = { send(true) },
                        description = stringResource(R.string.eq_band, EqLabels.frequency(band.freqHz)),
                        valueText = stringResource(R.string.db_value, EqLabels.gain(band.gainDb)),
                        modifier = Modifier.weight(1f),
                    )
                    JfText(EqLabels.frequency(band.freqHz), style = JfType.micro, color = Jf.colors.ink70, maxLines = 1)
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp), horizontalArrangement = Arrangement.End) {
            JfButton(stringResource(R.string.eq_reset), {
                eq = EqPresets.resetToFlat(eq, known)
                send(true)
            }, enabled = eq.enabled)
        }
    }
}

/** A preset's name, translated by its stable id; a preset this version does not know shows its id. */
@Composable
private fun eqChoiceLabel(choice: EqChoice): String = when (choice) {
    EqChoice.Custom -> stringResource(R.string.eq_preset_custom)
    is EqChoice.Preset -> when (choice.id) {
        "flat" -> stringResource(R.string.eq_preset_flat)
        "bass_boost" -> stringResource(R.string.eq_preset_bass_boost)
        "vocal" -> stringResource(R.string.eq_preset_vocal)
        "treble" -> stringResource(R.string.eq_preset_treble)
        else -> EqLabels.presetName(choice.id)
    }
}

// ---- Library --------------------------------------------------------------------------------------

/** Android's own first group (an allowed difference): access to music, and Find Music on This Phone. */
private fun LazyListScope.musicOnThisPhone() {
    item(key = "access") {
        val graph = LocalGraph.current
        val access = rememberLibraryAccess()
        val overlays = LocalOverlays.current
        val context = LocalContext.current
        val scope = rememberCoroutineScope()
        SettingsCard(stringResource(R.string.music_access_title)) {
            if (!access.hasMusicPermission) {
                SettingRow(stringResource(R.string.action_allow_music), description = stringResource(R.string.music_access_desc)) {
                    JfButton(stringResource(R.string.action_allow), access.requestMusic, style = ButtonStyle.Accent)
                }
            } else {
                JfText(stringResource(R.string.music_access_granted), style = JfType.settingHelp, color = Jf.colors.ink70, modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp))
                Divider()
                SettingRow(stringResource(R.string.find_music), description = stringResource(R.string.find_music_desc)) {
                    JfButton(stringResource(R.string.action_find), {
                        scope.launch {
                            val added = graph.library.addMediaStoreRoots()
                            overlays.toast(
                                if (added > 0) {
                                    context.resources.getQuantityString(R.plurals.toast_folders_added, added, added)
                                } else {
                                    context.getString(R.string.toast_no_new_folders)
                                },
                            )
                        }
                    })
                }
            }
        }
    }
}

/** Music Folders: each folder with Remove Folder… (asks first), then Add Folder…. */
private fun LazyListScope.musicFolders(state: CoreState) {
    item(key = "folders") {
        val graph = LocalGraph.current
        val overlays = LocalOverlays.current
        val access = rememberLibraryAccess()
        val roots by rememberQuery(state.libraryRevision) { it.roots() }
        val removeBody = stringResource(R.string.folder_remove_body)
        val removeAsk = stringResource(R.string.action_remove_folder_ask)
        val removeLabel = stringResource(R.string.action_remove_folder)
        val context = LocalContext.current
        SettingsCard(stringResource(R.string.folders_title)) {
            JfText(stringResource(R.string.folders_desc), style = JfType.settingHelp, color = Jf.colors.ink70, modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp))
            when (val r = roots) {
                QueryResult.Loading -> Unit
                is QueryResult.NotAvailable -> Notice(stringResource(R.string.not_available_yet))
                is QueryResult.Failed -> Notice(stringResource(R.string.query_failed, r.message), warning = true)
                is QueryResult.Ok -> {
                    if (r.value.isEmpty()) {
                        JfText(stringResource(R.string.folders_empty), style = JfType.small, color = Jf.colors.ink50, modifier = Modifier.padding(16.dp))
                    }
                    r.value.forEach { path ->
                        val name = path.substringAfterLast('/').ifEmpty { path }
                        Divider()
                        SettingRow(name, description = path) {
                            JfIconButton(R.drawable.ic_trash, removeAsk, {
                                overlays.confirm(context.getString(R.string.folder_remove_title, name), removeBody, removeLabel, destructive = true) {
                                    graph.send(Command.RemoveRoot(path))
                                }
                            }, kind = IconKind.Page)
                        }
                    }
                }
            }
            Divider()
            SettingRow(stringResource(R.string.action_add_folder), onClick = access.addFolder) {
                JfIcon(R.drawable.ic_add, Jf.colors.accentText, size = 20.dp)
            }
        }
    }
}

private fun LazyListScope.watchFolders(settings: Settings) {
    item(key = "watch") {
        val edit = rememberEdit(settings)
        SettingsCard(null) {
            SettingRow(stringResource(R.string.watch_title), description = stringResource(R.string.watch_desc)) {
                JfSwitch(settings.watchFolders, { on -> edit { copy(watchFolders = on) } })
            }
        }
    }
}

/**
 * Rescan Library, as every app shows it: the sentence beside the Rescan Library button (off while
 * a scan runs), the scan's progress while it runs, and what the last scan did.
 */
private fun LazyListScope.rescan(state: CoreState) {
    item(key = "scan") {
        val graph = LocalGraph.current
        SettingsCard(null) {
            val progress = state.lastScan as? ScanStatus.Progress
            SettingRow(
                stringResource(R.string.rescan_desc),
                description = if (state.scanning && progress != null) stringResource(R.string.scanning, progress.filesSeen.toInt()) else null,
            ) {
                JfButton(stringResource(R.string.rescan_title), { graph.send(Command.Rescan) }, icon = R.drawable.ic_refresh, enabled = !state.scanning)
            }
            val last = when (val scan = state.lastScan) {
                is ScanStatus.Finished -> stringResource(R.string.last_scan_value, scan.added, scan.updated, scan.removed)
                is ScanStatus.Failed -> scan.message
                is ScanStatus.Progress, null -> null
            }
            if (last != null) {
                Divider()
                SettingRow(stringResource(R.string.last_scan), description = last)
            }
        }
    }
}

// ---- Sources --------------------------------------------------------------------------------------

/** Add a Source: the core's services, as on the Sources tab; choosing one asks for its address and sign-in. */
private fun LazyListScope.addSource(state: CoreState) {
    // Android 17: sources on the home network need Local Network access.
    item(key = "local-network") { org.jellyfesh.android.ui.sources.LocalNetworkNotice(state.sources.plugins) }
    val presets = state.sources.presets
    if (presets.isEmpty()) return
    item(key = "add") {
        val connect = rememberConnectSheet()
        SettingsCard(stringResource(R.string.sources_add)) {
            presets.forEachIndexed { i, preset ->
                if (i > 0) Divider()
                PresetRow(preset, state.sources.plugins) { connect.open(preset) }
            }
        }
    }
}

/**
 * Installed, with Install from File… in its heading (docs/ui.md, Settings › Sources): each source
 * inline, as on Jellyfesh Web ([InstalledSource]). Store builds install no plugins from files (the
 * core's `can_install_plugins`), so their heading has no button (docs/ui.md, Allowed differences).
 */
private fun LazyListScope.installed(state: CoreState) {
    item(key = "installed") {
        val install = if (state.sources.canInstallPlugins) rememberPluginInstaller() else null
        val sources = YourSources.sources(state.sources.plugins)
        SettingsCard(
            stringResource(R.string.sources_installed),
            action = install?.let { { JfButton(stringResource(R.string.action_install_plugin), it, kind = ButtonKind.Small, icon = R.drawable.ic_add) } },
        ) {
            if (sources.isEmpty()) {
                SettingRow(stringResource(R.string.sources_empty_title), description = stringResource(R.string.sources_empty_body))
            }
            sources.forEachIndexed { i, plugin ->
                if (i > 0) Divider()
                InstalledSource(plugin)
            }
        }
    }
}

/**
 * Unofficial Plugins: what they are, and Allow Unofficial Plugins ([AllowUnofficialSwitch]). Not in store builds, which allow no unofficial plugins (`can_install_plugins` false).
 */
private fun LazyListScope.communityPlugins(state: CoreState) {
    if (!state.sources.canInstallPlugins) return
    item(key = "community") {
        SettingsCard(stringResource(R.string.community_plugins)) {
            SettingRow(stringResource(R.string.allow_community), description = stringResource(R.string.allow_community_desc)) { AllowUnofficialSwitch(state) }
        }
    }
}

// ---- About ----------------------------------------------------------------------------------------

/**
 * About: the version from the build (never typed in), Welcome Guide… (ADR-0042), and the website
 * with its third-party notices, the Licence Agreement and the Privacy Policy when the build knows
 * the website (BuildConfig.WEBSITE, app/build.gradle.kts).
 */
private fun LazyListScope.about() {
    item(key = "about") {
        val context = LocalContext.current
        val core = rememberQuery(Unit) { it.libraryVersion() }
        val links = remember { AboutInfo.links(BuildConfig.WEBSITE) }
        val welcome = rememberWelcomeGuide()
        val plugins = rememberPluginGuide()
        SettingsCard(null) {
            SettingRow(stringResource(R.string.about_version_title)) {
                JfText(AboutInfo.version(BuildConfig.VERSION_NAME, core.ok), style = JfType.small, color = Jf.colors.ink70)
            }
            Divider()
            SettingRow(stringResource(R.string.about_welcome_guide), onClick = welcome::open) {
                JfIcon(R.drawable.ic_chevron_right, Jf.colors.ink30, size = 18.dp)
            }
            Divider()
            SettingRow(stringResource(R.string.about_plugin_guide), onClick = plugins::open) {
                JfIcon(R.drawable.ic_chevron_right, Jf.colors.ink30, size = 18.dp)
            }
            if (links != null) {
                Divider()
                SettingRow(stringResource(R.string.about_website), description = links.website, onClick = { openLink(context, links.website) }) {
                    JfIcon(R.drawable.ic_external, Jf.colors.ink50, size = 20.dp)
                }
                Divider()
                LinkRow(stringResource(R.string.about_licences)) { openLink(context, links.licences) }
                Divider()
                LinkRow(stringResource(R.string.about_licence_agreement)) { openLink(context, links.licenceAgreement) }
                Divider()
                LinkRow(stringResource(R.string.about_privacy_policy)) { openLink(context, links.privacyPolicy) }
            }
        }
    }
    item(key = "about-design") {
        JfText(stringResource(R.string.about_design), style = JfType.caption, color = Jf.colors.ink50, modifier = Modifier.padding(horizontal = 24.dp, vertical = 12.dp))
    }
}

/**
 * Direct downloads (the Update slice's `supported`; store builds are updated by their store):
 * "Jellyfesh {version} Is Available" with View Release, Check for Updates and Check for Updates
 * Automatically. The core checks; nothing is installed.
 */
private fun LazyListScope.updates(state: CoreState) {
    val update = state.update
    if (!update.supported) return
    item(key = "updates") {
        val graph = LocalGraph.current
        val context = LocalContext.current
        val edit = rememberEdit(state.settings)
        SettingsCard(stringResource(R.string.update_title)) {
            val available = update.available
            if (available != null) {
                SettingRow(stringResource(R.string.update_available, available.version)) {
                    JfButton(stringResource(R.string.update_view_release), { openLink(context, available.url) }, style = ButtonStyle.Accent)
                }
                Divider()
            }
            SettingRow(
                stringResource(R.string.update_check),
                description = if (update.checking) stringResource(R.string.update_checking) else update.error,
                onClick = if (update.checking) null else ({ graph.send(Command.CheckForUpdates) }),
            ) {
                JfIcon(R.drawable.ic_refresh, Jf.colors.ink50, size = 20.dp)
            }
            Divider()
            SettingRow(stringResource(R.string.update_auto)) {
                JfSwitch(state.settings.checkForUpdates, { on -> edit { copy(checkForUpdates = on) } })
            }
        }
    }
}

/** A row that opens a web page. */
@Composable
internal fun LinkRow(title: String, description: String? = null, onClick: () -> Unit) {
    SettingRow(title, description = description, onClick = onClick) {
        JfIcon(R.drawable.ic_external, Jf.colors.ink50, size = 20.dp)
    }
}

/** Opens a web page in a Custom Tab (the browser the person uses). */
internal fun openLink(context: android.content.Context, url: String) {
    runCatching { CustomTabsIntent.Builder().setShowTitle(true).build().launchUrl(context, Uri.parse(url)) }
}

/** A setting with its control under the title (segmented controls need the width); no title under a group heading that says it. */
@Composable
private fun SettingColumn(title: String?, description: String?, control: @Composable () -> Unit) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (title != null) JfText(title, style = JfType.settingTitle)
        if (description != null) JfText(description, style = JfType.settingHelp, color = Jf.colors.ink70)
        control()
    }
}
