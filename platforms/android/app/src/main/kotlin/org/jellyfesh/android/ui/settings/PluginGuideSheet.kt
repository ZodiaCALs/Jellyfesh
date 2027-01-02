package org.jellyfesh.android.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.text.BasicText
import org.jellyfesh.android.AppGraph
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.JfIcon
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.LocalSheetHeight
import org.jellyfesh.android.ui.components.Overlays
import org.jellyfesh.android.ui.components.SettingRow
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.sources.AllowUnofficialSwitch
import org.jellyfesh.android.ui.sources.PluginHead
import org.jellyfesh.android.ui.sources.PresetRow
import org.jellyfesh.android.ui.sources.rememberConnectSheet
import org.jellyfesh.android.ui.sources.rememberPluginInstaller
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.fadeOutAbove
import org.jellyfesh.android.ui.theme.fontFamily
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.logic.settings.PluginGuideModel
import org.jellyfesh.logic.settings.PluginGuideModel.Page
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.tokens.Tokens
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.input.pointer.pointerInput
import kotlin.math.abs
import org.jellyfesh.android.ui.motion.Switch
import org.jellyfesh.android.ui.motion.marked
import org.jellyfesh.android.ui.motion.marks
import org.jellyfesh.android.ui.motion.rememberMark
import org.jellyfesh.logic.motion.PageTurns

/**
 * The plugin guide, "Managing Plugins" (ADR-0048; docs/ui.md, "Plugin Guide"): what plugins are, how to
 * add a source, allow unofficial plugins, turn plugins on and off, and install one from a file, a page for
 * each with the control itself. It opens once by itself (AppRoot), and closing it in any way turns the
 * core's `pluginGuideSeen` on; Plugin Guide… opens it again. A sign-in or a question opened from it comes
 * back to its page.
 */
@Stable
class PluginGuide internal constructor(
    private val overlays: Overlays,
    private val context: android.content.Context,
    private val graph: AppGraph,
) {
    /** The page shown, kept while another sheet is over the guide. */
    internal var page by mutableIntStateOf(0)

    fun open() {
        page = 0
        overlays.showSheet(context.getString(R.string.plugin_guide_title), onClose = {
            PluginGuideModel.closed(graph.store.state.value.settings)?.let(graph::send)
        }, stays = true) { dismiss -> GuideContent(this@PluginGuide, dismiss) }
    }
}

@Composable
fun rememberPluginGuide(): PluginGuide {
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val graph = LocalGraph.current
    return remember(overlays, context, graph) { PluginGuide(overlays, context, graph) }
}

/** What the sheet has besides the page: its title, the dots, the buttons and the room round them. */
private val AroundPage = 176.dp

/** The pages are of one height, so the buttons stay where they are; a longer page scrolls. */
private val PageHeight = 400.dp
private val LeastPageHeight = 160.dp

@Composable
private fun GuideContent(guide: PluginGuide, dismiss: () -> Unit) {
    val graph = LocalGraph.current
    val state by graph.store.state.collectAsState()
    val pages = PluginGuideModel.pages(state.sources)
    val shown = guide.page.coerceIn(pages.indices)
    val turn: (Int) -> Unit = { by -> if (guide.page + by in pages.indices) guide.page += by }
    // With keys, the suggested button has the focus, and the arrows turn the pages from any button.
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val suggested = remember { FocusRequester() }
    val keyboard = LocalInputModeManager.current.inputMode == InputMode.Keyboard
    LaunchedEffect(Unit) { if (keyboard) runCatching { suggested.requestFocus() } }
    Column(
        Modifier.onKeyEvent { event ->
            val by = when (event.key) {
                Key.DirectionRight -> if (rtl) -1 else 1
                Key.DirectionLeft -> if (rtl) 1 else -1
                else -> return@onKeyEvent false
            }
            if (event.type == KeyEventType.KeyDown) turn(by)
            true
        },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        val height = (LocalSheetHeight.current - AroundPage).coerceIn(LeastPageHeight, PageHeight)
        val moves = Jf.effects.moves
        Box(Modifier.fillMaxWidth().height(height).clipToBounds().turnsPages(rtl, turn)) {
            Switch(pages[shown], { from, to -> moves.section(PageTurns.side(pages, from, to)) }, Modifier.fillMaxSize()) { GuidePage(it, state) }
        }
        PageDots(shown, pages.size)
        Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val last = shown == pages.lastIndex
            if (!last) JfButton(stringResource(R.string.plugin_guide_skip), dismiss)
            Spacer(Modifier.weight(1f))
            if (shown > 0) JfButton(stringResource(R.string.action_back), { turn(-1) })
            JfButton(
                stringResource(if (last) R.string.action_done else R.string.welcome_continue),
                { if (last) dismiss() else turn(1) },
                Modifier.focusRequester(suggested),
                style = ButtonStyle.Accent,
            )
        }
    }
}

/** A swipe turns the pages, each way, as the buttons do. */
private fun Modifier.turnsPages(rtl: Boolean, turn: (Int) -> Unit): Modifier = pointerInput(rtl) {
    var way = 0f
    detectHorizontalDragGestures(
        onDragStart = { way = 0f },
        onDragEnd = { if (abs(way) > SWIPE.toPx()) turn(if ((way < 0f) != rtl) 1 else -1) },
    ) { _, by -> way += by }
}

/** How far a finger goes sideways to turn a page. */
private val SWIPE = 40.dp

/** A dot for each page, the one shown in the accent, which glides; TalkBack hears "Page 2 of 5" as it changes. */
@Composable
private fun PageDots(shown: Int, count: Int) {
    val colors = Jf.colors
    val mark = rememberMark()
    val words = stringResource(R.string.plugin_guide_page, shown + 1, count)
    Row(
        Modifier.padding(vertical = 10.dp).marks(mark, colors.accent).clearAndSetSemantics {
            contentDescription = words
            liveRegion = LiveRegionMode.Polite
        },
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        repeat(count) { i -> Box(Modifier.size(6.dp).then(if (i == shown) Modifier.marked(mark, i) else Modifier.background(colors.lineStrong, CircleShape))) }
    }
}

/** A page: its icon in a tinted circle, its title and its text, then the controls. */
@Composable
private fun GuidePage(page: Page, state: CoreState) {
    val colors = Jf.colors
    val (icon, title, text) = when (page) {
        Page.WhatPluginsAre -> Triple(R.drawable.ic_plugin, R.string.plugin_guide_what_title, R.string.plugin_guide_what)
        Page.AddASource -> Triple(R.drawable.ic_sources, R.string.sources_add, R.string.plugin_guide_add)
        Page.UnofficialPlugins -> Triple(R.drawable.ic_shield, R.string.community_plugins, R.string.plugin_guide_unofficial)
        Page.Manage -> Triple(R.drawable.ic_settings, R.string.plugin_guide_manage_title, R.string.plugin_guide_manage)
        Page.InstallFromFile -> Triple(R.drawable.ic_file, R.string.plugin_guide_install_title, R.string.plugin_guide_install)
    }
    // A page that goes on below fades out there.
    val scroll = rememberScrollState()
    Column(
        Modifier
            .fillMaxSize()
            .then(if (scroll.canScrollForward) Modifier.fadeOutAbove(0.dp, 28.dp) else Modifier)
            .verticalScroll(scroll)
            .padding(horizontal = 20.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(Modifier.size(56.dp).background(colors.accentSoft, CircleShape), contentAlignment = Alignment.Center) { JfIcon(icon, colors.accentText, size = 26.dp) }
        JfText(stringResource(title), style = JfType.section, textAlign = TextAlign.Center, modifier = Modifier.semantics { heading() })
        // A store build installs no files: its last page says only where all of this is.
        if (page != Page.InstallFromFile || state.sources.canInstallPlugins) PageText(stringResource(text))
        Spacer(Modifier.height(2.dp))
        when (page) {
            Page.WhatPluginsAre -> {
                PageLine(R.drawable.ic_sources, stringResource(R.string.plugin_guide_sources))
                PageLine(R.drawable.ic_sparkle, stringResource(R.string.plugin_guide_extensions))
                Spacer(Modifier.height(2.dp))
                PageText(stringResource(R.string.plugin_guide_reach))
            }
            Page.AddASource -> {
                val connect = rememberConnectSheet()
                PageCard {
                    state.sources.presets.forEachIndexed { i, preset ->
                        if (i > 0) Divider()
                        PresetRow(preset, state.sources.plugins) { connect.open(preset) }
                    }
                }
            }
            Page.UnofficialPlugins -> PageCard { SettingRow(stringResource(R.string.allow_community)) { AllowUnofficialSwitch(state) } }
            Page.Manage -> {
                PageCard {
                    PluginGuideModel.installed(state.sources).forEachIndexed { i, plugin ->
                        if (i > 0) Divider()
                        PluginHead(plugin, Modifier.padding(horizontal = 16.dp, vertical = 10.dp))
                    }
                }
                PageText(stringResource(R.string.plugin_guide_remove))
            }
            Page.InstallFromFile -> {
                if (state.sources.canInstallPlugins) JfButton(stringResource(R.string.action_install_plugin), rememberPluginInstaller(), icon = R.drawable.ic_add)
                PageText(stringResource(R.string.plugin_guide_where))
            }
        }
    }
}

@Composable
private fun PageText(text: String) {
    JfText(text, style = JfType.small, color = Jf.colors.ink70, textAlign = TextAlign.Center, modifier = Modifier.widthIn(max = 460.dp))
}

/** A line with an icon before it, its first words bold. */
@Composable
private fun PageLine(icon: Int, text: String) {
    val colors = Jf.colors
    Row(Modifier.widthIn(max = 460.dp).fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        JfIcon(icon, colors.accentText, size = 22.dp)
        BasicText(
            buildAnnotatedString {
                PluginGuideModel.parts(text).forEach { (words, bold) -> if (bold) withStyle(SpanStyle(fontWeight = FontWeight.SemiBold)) { append(words) } else append(words) }
            },
            Modifier.weight(1f),
            style = JfType.small.copy(color = colors.ink90, fontFamily = Jf.look.fontFamily()),
        )
    }
}

/** The controls of a page, in a card of their own on the sheet; nothing while there are none. */
@Composable
private fun PageCard(content: @Composable ColumnScope.() -> Unit) {
    val shape = rounded(Tokens.Radius.rXl.dp)
    Column(Modifier.widthIn(max = 560.dp).fillMaxWidth().clip(shape).background(Jf.colors.fill).border(1.dp, Jf.colors.lineSoft, shape), content = content)
}
