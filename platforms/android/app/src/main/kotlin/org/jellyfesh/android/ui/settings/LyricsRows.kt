package org.jellyfesh.android.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.jellyfesh.android.R
import org.jellyfesh.android.system.DeviceFonts
import org.jellyfesh.android.ui.components.ChoiceRow
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.SettingRow
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.sources.ColourSliders
import org.jellyfesh.android.ui.sources.FontList
import org.jellyfesh.android.ui.theme.ButtonKind
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfSlider
import org.jellyfesh.android.ui.theme.JfSwitch
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.ProBadge
import org.jellyfesh.android.ui.theme.SegmentedControl
import org.jellyfesh.android.ui.theme.TouchTarget
import org.jellyfesh.android.ui.theme.focusRing
import org.jellyfesh.android.ui.theme.lyricsFamily
import org.jellyfesh.android.ui.theme.pressScale
import org.jellyfesh.logic.core.LyricsAlign
import org.jellyfesh.logic.core.LyricsHighlight
import org.jellyfesh.logic.core.LyricsWeight
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.lyrics.LyricsLook
import org.jellyfesh.logic.settings.Fonts
import org.jellyfesh.logic.settings.ProModel
import org.jellyfesh.logic.settings.TrialModel
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.logic.theme.LookStyle
import org.jellyfesh.tokens.Tokens

// The lyrics' look (ADR-0059; docs/ui.md, "The lyrics' menu, and words one by one"), row by row: in Now Playing's menu,
// where every change is kept as it is made, and in Settings › Appearance › Lyrics, where they are looks to try (ADR-0046).

/** What is chosen from a list of its own, which the menu shows in its own place and Settings in a sheet. */
internal enum class LyricsList(val title: Int) { Font(R.string.lyrics_font), Weight(R.string.lyrics_weight), Colour(R.string.colour_custom) }

/**
 * The rows. [edit] changes the settings; [open] shows a list; [allows] is asked before a weight or a colour, which are Jellyfesh
 * Pro's. In the [menu] the rows say less, for the lyrics beside them show what each does.
 */
@Composable
internal fun LyricsLookRows(state: CoreState, menu: Boolean, edit: (Settings.() -> Settings) -> Unit, open: (LyricsList) -> Unit, allows: () -> Boolean = { true }) {
    val settings = state.settings
    fun help(text: Int): Int? = text.takeIf { !menu }
    LyricsSizeRow(settings.lyricsScale) { edit { copy(lyricsScale = it) } }
    Divider()
    FontRow(settings) { open(LyricsList.Font) }
    Divider()
    ListRow(
        stringResource(R.string.lyrics_weight),
        stringResource(weightName(state.look.lyricsWeight)),
        pro = !ProModel.allows(state.pro),
    ) { if (allows()) open(LyricsList.Weight) }
    Divider()
    ColourRow(state, { colour -> if (allows()) edit { copy(lyricsColour = colour) } }) { if (allows()) open(LyricsList.Colour) }
    Divider()
    SettingRow(stringResource(R.string.word_by_word), description = stringResource(R.string.word_by_word_desc)) {
        JfSwitch(settings.wordByWord, { on -> edit { copy(wordByWord = on) } })
    }
    if (settings.wordByWord) {
        val inner = Modifier.padding(start = 16.dp)
        SettingRow(stringResource(R.string.word_rise), inner) { JfSwitch(settings.wordRise, { on -> edit { copy(wordRise = on) } }) }
        SettingRow(stringResource(R.string.word_grow), inner) { JfSwitch(settings.wordGrow, { on -> edit { copy(wordGrow = on) } }) }
        if (menu && LyricsLook.saysLinesOnly(settings, state.currentLyrics)) {
            JfText(stringResource(R.string.lyrics_lines_only), inner.padding(start = 16.dp, end = 16.dp, top = 8.dp), JfType.settingHelp, Jf.colors.ink70)
        }
        SettingRow(stringResource(R.string.word_estimate), inner, description = stringResource(R.string.word_estimate_desc)) {
            JfSwitch(settings.wordEstimate, { on -> edit { copy(wordEstimate = on) } })
        }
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
    SettingRow(stringResource(R.string.show_translation), description = help(R.string.show_translation_desc)?.let { stringResource(it) }) {
        JfSwitch(settings.showTranslation, { on -> edit { copy(showTranslation = on) } })
    }
    Divider()
    SettingRow(stringResource(R.string.show_romanization), description = help(R.string.show_romanization_desc)?.let { stringResource(it) }) {
        JfSwitch(settings.showRomanization, { on -> edit { copy(showRomanization = on) } })
    }
    Divider()
    SettingRow(stringResource(R.string.gradual_change), description = help(R.string.gradual_change_desc)?.let { stringResource(it) }) {
        JfSwitch(settings.lyricsGradual, { on -> edit { copy(lyricsGradual = on) } })
    }
}

/** What [list] has to choose from, for the menu or a sheet. A choice [closes] the list; a colour goes on as long as it is moved. */
@Composable
internal fun ColumnScope.LyricsListContent(list: LyricsList, state: CoreState, edit: (Settings.() -> Settings) -> Unit, closes: () -> Unit, fonts: Modifier = Modifier.heightIn(max = 420.dp)) {
    when (list) {
        LyricsList.Font -> FontList(fontPresets(), state.settings.lyricsFont.orEmpty(), fonts) { chosen ->
            edit { copy(lyricsFont = LyricsLook.font(chosen)) }
            closes()
        }
        LyricsList.Weight -> Column(Modifier.selectableGroup()) {
            LyricsWeight.entries.forEach { weight ->
                // Each in its own weight, as the lyrics would have it.
                ChoiceRow(
                    stringResource(weightName(weight)),
                    state.look.lyricsWeight == weight,
                    {
                        edit { copy(lyricsWeight = weight) }
                        closes()
                    },
                    fontFamily = Jf.look.lyricsFamily(),
                    fontWeight = FontWeight(LookStyle.weight(weight)),
                )
            }
        }
        LyricsList.Colour -> ColourSliders((state.look.lyricsHighlight as? LyricsHighlight.Custom)?.rgb ?: 0xFFFFFF, Modifier.padding(horizontal = 20.dp, vertical = 8.dp)) { rgb ->
            edit { copy(lyricsColour = LyricsHighlight.Custom(rgb)) }
        }
    }
}

/** Opens a list of the lyrics' look in a sheet, from Settings, where what is chosen is tried. */
@Composable
internal fun rememberLyricsLists(): (LyricsList) -> Unit {
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    return { list ->
        overlays.showSheet(context.getString(list.title)) { dismiss ->
            val graph = LocalGraph.current
            val state by graph.store.state.collectAsState()
            LyricsListContent(list, state, { change -> graph.send(TrialModel.tryLooks(state.settings, change)) }, dismiss)
        }
    }
}

/** Lyrics Size: the value beside the title, and the slider between a small and a large A. Every step is shown at once. */
@Composable
private fun LyricsSizeRow(scale: Float, onScale: (Float) -> Unit) {
    val colors = Jf.colors
    // The slider tries each size while it moves; the slice's echo does not move it meanwhile.
    var percent by remember { mutableStateOf(LyricsLook.percent(scale).toFloat()) }
    var dragging by remember { mutableStateOf(false) }
    LaunchedEffect(scale) { if (!dragging) percent = LyricsLook.percent(scale).toFloat() }
    val title = stringResource(R.string.lyrics_size)
    val value = stringResource(R.string.transparency_value, percent.toInt())
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            JfText(title, style = JfType.settingTitle, modifier = Modifier.weight(1f))
            JfText(value, style = JfType.time, color = colors.ink70)
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            LetterA(13f)
            JfSlider(
                value = percent,
                range = LyricsLook.SIZES.first.toFloat()..LyricsLook.SIZES.last.toFloat(),
                step = LyricsLook.SIZE_STEP.toFloat(),
                onChange = {
                    dragging = true
                    if (it != percent) onScale(LyricsLook.scale(it))
                    percent = it
                },
                onChangeFinished = { dragging = false },
                description = title,
                valueText = value,
                modifier = Modifier.weight(1f),
                resting = LyricsLook.NORMAL_SIZE.toFloat(),
            )
            LetterA(22f)
        }
    }
}

/** The small and the large A at the slider's ends. */
@Composable
private fun LetterA(size: Float) =
    JfText("A", Modifier.clearAndSetSemantics {}, JfType.settingTitle.copy(fontSize = size.sp, fontWeight = FontWeight.SemiBold), Jf.colors.ink50, maxLines = 1)

/** The fonts before the device's own: the app's, and the system's faces. */
@Composable
private fun fontPresets(): List<Pair<String, String>> = LyricsLook.Face.entries.map { face ->
    face.value to stringResource(
        when (face) {
            LyricsLook.Face.App -> R.string.lyrics_font_app
            LyricsLook.Face.System -> R.string.font_system
            LyricsLook.Face.Rounded -> R.string.font_rounded
            LyricsLook.Face.Serif -> R.string.font_serif
            LyricsLook.Face.Mono -> R.string.font_mono
        },
    )
}

/** The font in use, in itself. One the device has no more says so: the system's stands in for it. */
@Composable
private fun FontRow(settings: Settings, open: () -> Unit) {
    val presets = fontPresets()
    val value = settings.lyricsFont.orEmpty()
    val family = Fonts.isFamily(value, presets)
    LaunchedEffect(family) { if (family) DeviceFonts.load() }
    ListRow(stringResource(R.string.lyrics_font), Fonts.title(value, presets), face = Jf.look.lyricsFamily(), open = open)
    if (family && DeviceFonts.loaded && !DeviceFonts.installed(value)) {
        JfText(stringResource(R.string.font_missing, value), Modifier.padding(start = 16.dp, end = 16.dp, bottom = 12.dp), JfType.settingHelp, Jf.colors.ink70)
    }
}

/** A row whose value is picked from a list: its name, and the capsule with the chosen one's words. */
@Composable
private fun ListRow(title: String, chosen: String, pro: Boolean = false, face: FontFamily? = null, open: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        // Neither takes more than half of it: a font may have a long name.
        Row(Modifier.weight(1f, fill = false).padding(end = 12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            JfText(title, style = JfType.settingTitle)
            if (pro) ProBadge()
        }
        JfButton(chosen, open, Modifier.weight(1f, fill = false), kind = ButtonKind.Small, menu = true, description = "$title, $chosen", face = face)
    }
}

/** Colour: the swatches, the one drawn now ringed, also where the person has chosen none; the last opens the sliders for any colour. */
@Composable
private fun ColourRow(state: CoreState, choose: (LyricsHighlight) -> Unit, custom: () -> Unit) {
    val colors = Jf.colors
    val drawn = state.look.lyricsHighlight
    val title = stringResource(R.string.lyrics_colour)
    Column(Modifier.fillMaxWidth().padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            JfText(title, style = JfType.settingTitle)
            if (!ProModel.allows(state.pro)) ProBadge()
        }
        FlowRow(Modifier.padding(horizontal = 8.dp).selectableGroup().semantics { contentDescription = title }) {
            val cover = Brush.linearGradient(listOf(colors[Tokens.Field.aurora1], colors[Tokens.Field.aurora2]))
            Swatch(cover, stringResource(R.string.style_artwork), drawn == LyricsHighlight.Artwork) { choose(LyricsHighlight.Artwork) }
            Swatch(SolidColor(colors.accent), stringResource(R.string.accent_title), drawn == LyricsHighlight.Accent) { choose(LyricsHighlight.Accent) }
            LyricsLook.Swatch.entries.forEach { swatch ->
                Swatch(SolidColor(Color(0xFF000000.toInt() or swatch.rgb)), stringResource(swatchName(swatch)), drawn == swatch.highlight) { choose(swatch.highlight) }
            }
            val own = (drawn as? LyricsHighlight.Custom)?.takeIf { LyricsLook.isCustom(it) }
            val any = Brush.sweepGradient(HUES.map { Color(0xFF000000.toInt() or it) })
            Swatch(own?.let { SolidColor(Color(0xFF000000.toInt() or it.rgb)) } ?: any, stringResource(R.string.colour_custom), own != null, custom)
        }
    }
}

/** Round the circle that stands for any colour. */
private val HUES = listOf(0xFF5A5F, 0xFFD60A, 0x30D158, 0x64D2FF, 0xBF5AF2, 0xFF5A5F)

/**
 * A colour to choose, as the Mac draws it: a 26 dp dot in a 48 dp target, the chosen one ringed in
 * ink-90 (2 dp, 1 dp outside the dot); a press sinks it. A hairline keeps one as light as what is around it in sight.
 */
@Composable
internal fun Swatch(fill: Brush, label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = Jf.colors
    val interaction = remember { MutableInteractionSource() }
    Box(
        Modifier
            .size(TouchTarget)
            .selectable(selected, interaction, indication = null, role = Role.RadioButton, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.size(32.dp).pressScale(interaction).focusRing(interaction).then(if (selected) Modifier.border(2.dp, colors.ink90, CircleShape) else Modifier), contentAlignment = Alignment.Center) {
            Box(Modifier.size(26.dp).clip(CircleShape).background(fill)) { Box(Modifier.fillMaxSize().border(1.dp, colors.line, CircleShape)) }
        }
    }
}

private fun swatchName(swatch: LyricsLook.Swatch): Int = when (swatch) {
    LyricsLook.Swatch.White -> R.string.colour_white
    LyricsLook.Swatch.Red -> R.string.accent_red
    LyricsLook.Swatch.Orange -> R.string.accent_orange
    LyricsLook.Swatch.Yellow -> R.string.colour_yellow
    LyricsLook.Swatch.Green -> R.string.accent_green
    LyricsLook.Swatch.Cyan -> R.string.accent_cyan
    LyricsLook.Swatch.Blue -> R.string.accent_blue
    LyricsLook.Swatch.Violet -> R.string.accent_violet
}

private fun weightName(weight: LyricsWeight): Int = when (weight) {
    LyricsWeight.Regular -> R.string.weight_regular
    LyricsWeight.Medium -> R.string.weight_medium
    LyricsWeight.Semibold -> R.string.weight_semibold
    LyricsWeight.Bold -> R.string.weight_bold
    LyricsWeight.Heavy -> R.string.weight_heavy
}
