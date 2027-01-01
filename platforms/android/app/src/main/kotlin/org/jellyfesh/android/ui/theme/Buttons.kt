package org.jellyfesh.android.ui.theme

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.JfIcon
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.motion.MarkState
import org.jellyfesh.android.ui.motion.MarkThumb
import org.jellyfesh.android.ui.motion.Morph
import org.jellyfesh.android.ui.motion.marked
import org.jellyfesh.android.ui.motion.rememberMark
import org.jellyfesh.android.ui.motion.spec
import org.jellyfesh.tokens.Tokens

// The buttons (docs/ui.md, "Buttons (v0.1.2)"; docs/android.md, "Buttons"): one shape and one size for
// each kind, all in this file. Words stand in a capsule, an icon alone in a circle, a few choices side by
// side on a capsule track with a capsule thumb. A view chooses a kind and never a number, and the place
// says what its buttons stand on ([LocalGround]). What a finger can hit is 48 dp also where the shape is
// smaller (PLT-09). Exactly one accent fill per view (COL-04).
//
// An icon draws in about three quarters of its 24-unit box, where the Mac's symbols fill their size: the
// boxes here are a third larger than the design's numbers, so that what is drawn is as large.

/** What a button stands on, which decides the surface it has of its own. */
enum class Ground {
    /** A page: Mist with its edge, as the page's cards. */
    Page,

    /** A card, a sheet, a dialog or a notice, which is the surface already: a quiet fill with a soft edge. */
    Card,

    /** Now Playing's stage, over the backdrop: Veil. */
    Stage,

    /** A bar or a row: nothing until the button is pointed at or pressed. */
    Bar,
}

/** What the buttons of this place stand on: cards, sheets and Now Playing's stage say so for what is in them. */
val LocalGround = staticCompositionLocalOf { Ground.Page }

/** The surface of a button on its [ground]; one that is [on] brings the accent's soft fill itself. */
@Composable
private fun Modifier.standsOn(ground: Ground, on: Boolean = false): Modifier {
    val colors = Jf.colors
    return when (ground) {
        Ground.Page -> jfShadow(1, CircleShape).glassTint(GlassGrade.Mist, CircleShape)
        Ground.Stage -> jfShadow(1, CircleShape).glassTint(GlassGrade.Veil, CircleShape)
        Ground.Card -> background(if (on) Color.Transparent else colors.ink06, CircleShape).border(1.dp, colors.lineSoft, CircleShape)
        Ground.Bar -> this
    }
}

/** What a pointer adds to a button's fill, and a little more under a finger, which covers most of it. */
@Composable
private fun pointed(pressed: Boolean, hovered: Boolean): Color = when {
    pressed -> Jf.colors.ink10
    hovered -> Jf.colors.ink06
    else -> Color.Transparent
}

/** What an icon button is: its circle, and the box of its icon. */
enum class IconKind(val circle: Dp, val icon: Dp) {
    /** Previous and next beside the phone's large play button. */
    Thumb(52.dp, 28.dp),

    /** The other buttons on Now Playing's stage, and next in the capsule. */
    Stage(44.dp, 24.dp),

    /** In the player bar and Now Playing's top bar, and on a cover. */
    Bar(40.dp, 22.dp),

    /** Beside a page's buttons with words, as high as they are: Refresh and More. */
    Page(36.dp, 20.dp),

    /** The heart of a row. */
    Heart(32.dp, 18.dp),

    /** In rows, on cards and in notices, and what closes something small. */
    Row(28.dp, 18.dp),
}

/**
 * The circle of an icon button in each state, inside its target ([modifier] says what it does). One that is [on] has
 * the accent's soft fill, or [face] where something else draws it.
 */
@Composable
private fun IconFace(
    icon: Int,
    kind: IconKind,
    ground: Ground,
    on: Boolean,
    tint: Color,
    enabled: Boolean,
    interaction: MutableInteractionSource,
    modifier: Modifier,
    face: Modifier? = null,
    glyph: @Composable (icon: Int, tint: Color) -> Unit = { shown, ink -> JfIcon(shown, ink, size = kind.icon) },
) {
    val colors = Jf.colors
    val pressed by interaction.collectIsPressedAsState()
    val hovered by interaction.collectIsHoveredAsState()
    val ink = when {
        on -> colors.accentText
        tint != Color.Unspecified -> tint
        ground != Ground.Bar || pressed || hovered -> colors.ink90
        else -> colors.ink70
    }
    // A circle with a surface of its own takes the room of the circle, so it stands as far from its
    // neighbours as they do from each other; the target around it is Compose's (48 dp at least).
    Box(modifier.size(if (ground == Ground.Bar) maxOf(kind.circle, TouchTarget) else kind.circle), contentAlignment = Alignment.Center) {
        Box(
            // Always the whole circle, also where a bar is too narrow for all of its targets.
            Modifier
                .requiredSize(kind.circle)
                .then(if (on && face != null) face else Modifier)
                .pressScale(interaction, if (enabled) 1f else DISABLED_ALPHA)
                .focusRing(interaction)
                .standsOn(ground, on)
                .background(if (on && face == null) colors.accentSoft else Color.Transparent, CircleShape)
                .background(pointed(pressed, hovered), CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            glyph(icon, ink)
        }
    }
}

/** A button with only an icon: a circle, clear in a bar and in a row until it is pointed at. */
@Composable
fun JfIconButton(
    icon: Int,
    description: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: IconKind = IconKind.Row,
    ground: Ground = if (kind == IconKind.Page) LocalGround.current else Ground.Bar,
    tint: Color = Color.Unspecified,
    enabled: Boolean = true,
    /** What is drawn in place of [icon] alone, for one that changes (a heart). */
    glyph: (@Composable (size: Dp) -> Unit)? = null,
) {
    val interaction = remember { MutableInteractionSource() }
    IconFace(
        icon,
        kind,
        ground,
        on = false,
        tint,
        enabled,
        interaction,
        modifier
            .clickable(interaction, indication = null, enabled = enabled, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = description },
        glyph = { shown, ink -> if (glyph != null) glyph(kind.icon) else JfIcon(shown, ink, size = kind.icon) },
    )
}

/** A button that switches something (Shuffle, Repeat): an accent icon on an accent-soft circle while on; its icons change into each other. */
@Composable
fun JfToggleIconButton(
    icon: Int,
    description: String,
    stateText: String,
    checked: Boolean,
    onToggle: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    kind: IconKind = IconKind.Stage,
    ground: Ground = Ground.Bar,
    /** What is drawn in place of [icon], for one that does more than change into the next (a heart). */
    glyph: (@Composable (tint: Color, size: Dp) -> Unit)? = null,
) {
    val interaction = remember { MutableInteractionSource() }
    IconFace(
        icon,
        kind,
        ground,
        on = checked,
        Color.Unspecified,
        enabled = true,
        interaction,
        modifier
            .toggleable(checked, interaction, indication = null, role = Role.Switch, onValueChange = onToggle)
            .semantics {
                contentDescription = description
                stateDescription = stateText
            },
        glyph = { shown, ink -> if (glyph != null) glyph(ink, kind.icon) else Morph(shown) { JfIcon(it, ink, size = kind.icon) } },
    )
}

/**
 * A place of a bar or a rail that shows icons alone (ADR-0050): the one shown now on the accent's soft
 * circle, as the sidebar's rows have it, which the bar draws ([mark]).
 */
@Composable
internal fun PlaceIconButton(icon: Int, name: String, chosen: Boolean, onChoose: () -> Unit, mark: MarkState, modifier: Modifier = Modifier, kind: IconKind = IconKind.Stage) {
    val interaction = remember { MutableInteractionSource() }
    IconFace(
        icon,
        kind,
        Ground.Bar,
        on = chosen,
        Color.Unspecified,
        enabled = true,
        interaction,
        modifier
            .selectable(chosen, interaction, indication = null, role = Role.Tab, onClick = onChoose)
            .semantics { contentDescription = name },
        face = Modifier.marked(mark, name),
    )
}

/** What a [NamedPlaceButton] adds to its name's width: the room at its sides, its icon, and what is between them. */
val NamedPlaceExtra = 10.dp + 18.dp + 5.dp + 10.dp

/** A place with its name in a bar: a capsule as high as a page's buttons, with a surface only while pointed at or shown ([mark], which the bar draws). */
@Composable
internal fun NamedPlaceButton(icon: Int, name: String, chosen: Boolean, onChoose: () -> Unit, mark: MarkState, modifier: Modifier = Modifier) {
    val colors = Jf.colors
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val hovered by interaction.collectIsHoveredAsState()
    val ink = if (chosen) colors.accentText else if (hovered || pressed) colors.ink90 else colors.ink70
    Box(
        modifier
            .heightIn(min = TouchTarget)
            .selectable(chosen, interaction, indication = null, role = Role.Tab, onClick = onChoose)
            .padding(vertical = (TouchTarget - Capsule.Page.height) / 2),
        propagateMinConstraints = true,
    ) {
        Row(
            (if (chosen) Modifier.marked(mark, name) else Modifier)
                .pressScale(interaction)
                .focusRing(interaction)
                .background(if (chosen) Color.Transparent else pointed(pressed, hovered), CircleShape)
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            JfIcon(icon, ink, size = Capsule.Page.icon)
            JfText(name, style = Capsule.Page.words, color = ink, maxLines = 1)
        }
    }
}

/** Where a play button is: its circle, the box of its glyph, and whether it is the view's accent fill. */
enum class PlayKind(val circle: Dp, val icon: Dp, val accent: Boolean = true) {
    /** On Now Playing's stage. */
    Stage(64.dp, 28.dp),

    /** In the wide window's dock. */
    Dock(54.dp, 24.dp),

    /** In the player bar. */
    Bar(40.dp, 18.dp),

    /** In the capsule over the tabs: a quiet circle, the page under it has the accent (COL-04). */
    Capsule(44.dp, 22.dp, accent = false),
}

/** Play and pause. */
@Composable
fun PlayPauseButton(playing: Boolean, description: String, onClick: () -> Unit, kind: PlayKind, modifier: Modifier = Modifier) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val hovered by interaction.collectIsHoveredAsState()
    val colors = Jf.colors
    val fill = when {
        !kind.accent -> colors[if (pressed) Tokens.Line.fillPress else Tokens.Line.fillHover]
        pressed -> colors.accentPress
        hovered -> colors[Tokens.Accent.accentHover]
        else -> colors.accent
    }
    Box(
        modifier
            .clickable(interaction, indication = null, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = description }
            .requiredSize(kind.circle)
            .pressScale(interaction)
            .background(fill, CircleShape)
            .focusRing(interaction),
        contentAlignment = Alignment.Center,
    ) {
        PlayPauseGlyph(playing, if (kind.accent) colors.onAccent else colors.ink90, kind.icon)
    }
}

/** Play and pause, which change into each other (docs/design-controls.md, "Now Playing"). */
@Composable
fun PlayPauseGlyph(playing: Boolean, tint: Color, size: Dp) {
    Morph(playing) { isPlaying -> JfIcon(if (isPlaying) R.drawable.ic_pause else R.drawable.ic_play, tint, size = size) }
}

/** What a button with words is. */
enum class ButtonKind {
    /** An action of a page, a sheet, an empty page or a settings card, or of Now Playing's stage. */
    Page,

    /** An action in a row, a notice or a heading, which is the surface already. */
    Small,
}

/** A capsule with words: its height, its least width, the room at its sides, its icon's box and its words. */
private enum class Capsule(val height: Dp, val least: Dp, val sides: Dp, val icon: Dp, val words: TextStyle) {
    Page(36.dp, 96.dp, 18.dp, 18.dp, JfType.label),
    Small(28.dp, 48.dp, 12.dp, 16.dp, JfType.caption),

    /** On Now Playing's stage: as high as the round buttons of its top bar. */
    Stage(40.dp, 96.dp, 18.dp, 18.dp, JfType.label),
}

/** What a button says about itself: nothing, that it is the view's one main action, or that it deletes. */
enum class ButtonStyle { Plain, Accent, Danger }

/** The widest a choice's words may be: a longer name (a font's, a device's) ends in an ellipsis. */
private val WIDEST_CHOICE = 200.dp

/**
 * A button with words: a capsule. With [menu] it opens a list and has a chevron after its words, which
 * are the chosen one's where it is a choice ([description] then names what is chosen). With [on] it
 * switches something, and has the accent's words and soft fill while on. [face] is a font's own, for its
 * name.
 */
@Composable
fun JfButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    style: ButtonStyle = ButtonStyle.Plain,
    kind: ButtonKind = ButtonKind.Page,
    icon: Int? = null,
    menu: Boolean = false,
    on: Boolean? = null,
    enabled: Boolean = true,
    description: String? = null,
    face: FontFamily? = null,
) {
    val colors = Jf.colors
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val hovered by interaction.collectIsHoveredAsState()
    val accent = style == ButtonStyle.Accent
    val ink = when {
        accent -> colors.onAccent
        on == true -> colors.accentText
        style == ButtonStyle.Danger -> colors.danger
        else -> colors.ink90
    }
    val ground = if (kind == ButtonKind.Small) Ground.Card else LocalGround.current
    val size = when {
        kind == ButtonKind.Small -> Capsule.Small
        ground == Ground.Stage -> Capsule.Stage
        else -> Capsule.Page
    }
    val act = if (on == null) {
        Modifier.clickable(interaction, indication = null, enabled = enabled, role = Role.Button, onClick = onClick)
    } else {
        Modifier.toggleable(on, interaction, indication = null, enabled = enabled, role = Role.Switch) { onClick() }
    }
    val surface = if (accent) {
        Modifier.background(if (pressed) colors.accentPress else if (hovered) colors[Tokens.Accent.accentHover] else colors.accent, CircleShape)
    } else {
        Modifier
            .standsOn(ground, on == true)
            .background(if (on == true) colors.accentSoft else Color.Transparent, CircleShape)
            .background(pointed(pressed, hovered), CircleShape)
    }
    // The target is 48 dp high; the capsule stands in its middle and is as wide.
    Box(
        modifier
            .sizeIn(minWidth = size.least, minHeight = TouchTarget)
            .then(act)
            .then(if (description != null) Modifier.semantics { contentDescription = description } else Modifier)
            .padding(vertical = (TouchTarget - size.height) / 2),
        propagateMinConstraints = true,
    ) {
        Row(
            Modifier
                .then(if (menu) Modifier.widthIn(max = WIDEST_CHOICE) else Modifier)
                .pressScale(interaction, if (enabled) 1f else DISABLED_ALPHA)
                .focusRing(interaction)
                .then(surface)
                .padding(horizontal = size.sides, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
        ) {
            if (icon != null) JfIcon(icon, ink, size = size.icon)
            JfText(text, Modifier.weight(1f, fill = false), if (face != null) size.words.copy(fontFamily = face) else size.words, ink, maxLines = 1)
            if (menu) JfIcon(R.drawable.ic_chevron_down, ink, size = 14.dp)
        }
    }
}

/**
 * The way back to the page before: a chevron and the word in accent text, as on Jellyfesh Web, on a
 * capsule that shows while it is pointed at or pressed.
 */
@Composable
fun BackButton(onBack: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Jf.colors
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val hovered by interaction.collectIsHoveredAsState()
    Box(
        modifier
            .heightIn(min = TouchTarget)
            .clickable(interaction, indication = null, role = Role.Button, onClick = onBack)
            .padding(vertical = (TouchTarget - Capsule.Stage.height) / 2),
        propagateMinConstraints = true,
    ) {
        Row(
            Modifier
                .pressScale(interaction)
                .background(pointed(pressed, hovered), CircleShape)
                .focusRing(interaction)
                .padding(start = 8.dp, end = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            JfIcon(R.drawable.ic_back, colors.accentText, size = Capsule.Stage.icon)
            JfText(stringResource(R.string.action_back), style = JfType.label.copy(fontSize = JfType.body.fontSize), color = colors.accentText, maxLines = 1)
        }
    }
}

/** A row of choices: its track's height, how far inside it the thumb is, and a choice's sides and words. */
private enum class TrackKind(val height: Dp, val inset: Dp, val sides: Dp, val words: TextStyle) {
    Page(36.dp, 3.dp, 16.dp, JfType.label),
    Stage(40.dp, 3.dp, 16.dp, JfType.label),

    /** A page's parts: 14 sp semibold, as the Mac's pill tabs. */
    Tabs(44.dp, 4.dp, 14.dp, JfType.style(14f, 1.3f, 600)),
}

/**
 * What a row of choices keeps from one choice to the next: how far it is scrolled, and where its raised thumb is on its
 * way. A panel whose tabs are drawn with each of its sections ([org.jellyfesh.android.ui.motion.Switch]) hands the same
 * to each of them, so that one row goes on.
 */
@Stable
class TrackState internal constructor(internal val scroll: ScrollState, internal val mark: MarkState) {
    /** The middle of the chosen one, from the side the row starts at, and whether the row has been there once. */
    internal var middle by mutableStateOf<Int?>(null)
    internal var shown = false
}

@Composable
fun rememberTrackState(): TrackState {
    val scroll = rememberScrollState()
    val mark = rememberMark()
    return remember(scroll, mark) { TrackState(scroll, mark) }
}

/**
 * The capsule the choices of [kind] stand on, in a target of 48 dp. Choices that do not fit scroll
 * sideways, cut at the capsule's round ends; that only shapes what is drawn, so the target keeps its
 * whole height. The chosen one takes [content]'s modifier: the row scrolls to it, so a page opened at
 * its last part shows which it is.
 */
@Composable
private fun ChoiceTrack(
    kind: TrackKind,
    description: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    state: TrackState = rememberTrackState(),
    content: @Composable (Modifier) -> Unit,
) {
    val colors = Jf.colors
    val margin = (TouchTarget - kind.height) / 2
    val scroll = state.scroll
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val chosen = remember(rtl) {
        Modifier.onPlaced { place ->
            val x = place.positionInParent().x.roundToInt() + place.size.width / 2
            state.middle = if (rtl) (place.parentLayoutCoordinates?.size?.width ?: 0) - x else x
        }
    }
    val pace = Jf.effects.moves.mark
    LaunchedEffect(state.middle, scroll.viewportSize) {
        val at = state.middle ?: return@LaunchedEffect
        val target = (at - scroll.viewportSize / 2).coerceIn(0, scroll.maxValue)
        if (state.shown) scroll.animateScrollTo(target, pace.spec()) else scroll.scrollTo(target)
        state.shown = true
    }
    Box(modifier.alpha(if (enabled) 1f else DISABLED_ALPHA).semantics { contentDescription = description }) {
        val track = when (kind) {
            TrackKind.Page -> Modifier.background(colors.ink06, CircleShape).border(1.dp, colors.lineSoft, CircleShape)
            // The track's quiet fill over Veil: the thumb's Cloud would not show on Veil alone.
            TrackKind.Stage -> Modifier.standsOn(Ground.Stage).background(colors.ink06, CircleShape)
            TrackKind.Tabs -> Modifier.background(colors.fill, CircleShape)
        }
        Box(Modifier.matchParentSize().padding(vertical = margin).then(track))
        Box(
            Modifier
                .drawWithContent {
                    val edge = margin.toPx()
                    val radius = CornerRadius((size.height - 2 * edge) / 2f)
                    val capsule = Path().apply { addRoundRect(RoundRect(0f, edge, size.width, size.height - edge, radius)) }
                    clipPath(capsule) { this@drawWithContent.drawContent() }
                }
                .horizontalScroll(scroll)
                .padding(horizontal = kind.inset)
                .selectableGroup(),
        ) {
            MarkThumb(state.mark, colors.cloud, colors.glassEdgeSoft, Modifier.matchParentSize())
            content(chosen)
        }
    }
}

/** One of a track's choices: its words, or its [icon] alone, on the raised thumb while it is chosen ([mark] draws it). */
@Composable
private fun Choice(
    kind: TrackKind,
    text: String,
    chosen: Boolean,
    mark: MarkState,
    modifier: Modifier = Modifier,
    icon: Int? = null,
    enabled: Boolean = true,
    onChoose: () -> Unit,
) {
    val colors = Jf.colors
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val hovered by interaction.collectIsHoveredAsState()
    val margin = (TouchTarget - kind.height) / 2
    Box(
        modifier
            .heightIn(min = TouchTarget)
            .selectable(chosen, interaction, indication = null, enabled = enabled, role = Role.Tab, onClick = onChoose)
            .then(if (icon != null) Modifier.semantics { contentDescription = text } else Modifier)
            .padding(vertical = margin + kind.inset),
        propagateMinConstraints = true,
    ) {
        Box(
            Modifier
                .focusRing(interaction)
                .then(if (chosen) Modifier.marked(mark, text) else Modifier.background(pointed(pressed, hovered), CircleShape))
                .padding(horizontal = if (icon != null) 12.dp else kind.sides),
            contentAlignment = Alignment.Center,
        ) {
            val ink = if (chosen || hovered) colors.ink90 else colors.ink70
            if (icon != null) JfIcon(icon, ink, size = 20.dp) else JfText(text, style = kind.words, color = ink, maxLines = 1)
        }
    }
}

/**
 * Misty's segmented control: a few choices side by side on a quiet capsule track, the chosen one raised
 * on Cloud (never the accent, PRI-05), a capsule 3 dp inside it all round (SHP-01, SHP-03). It is as high
 * as the buttons beside it: 36 dp, and 40 on Now Playing's stage, where it stands on Veil. It scrolls
 * where it does not fit. With [icon] its choices are icons, named by their words. Without [enabled] it
 * shows its choice, faded.
 */
@Composable
fun <T> SegmentedControl(
    options: List<T>,
    selected: T?,
    label: @Composable (T) -> String,
    onSelect: (T) -> Unit,
    description: String,
    modifier: Modifier = Modifier,
    icon: ((T) -> Int)? = null,
    enabled: Boolean = true,
) {
    val kind = if (LocalGround.current == Ground.Stage) TrackKind.Stage else TrackKind.Page
    val state = rememberTrackState()
    if (selected !in options) SideEffect { state.mark.clear() }
    ChoiceTrack(kind, description, modifier, enabled, state) { chosen ->
        Row {
            options.forEach { option ->
                Choice(kind, label(option), option == selected, state.mark, if (option == selected) chosen else Modifier, icon?.invoke(option), enabled) { onSelect(option) }
            }
        }
    }
}

/**
 * A page's parts as tabs (the library's on phones, Settings' sections, Search's), as Jellyfesh Web's
 * pill switcher: a capsule of the quiet fill, 44 dp high, with one pill per choice 4 dp inside it, the
 * chosen one raised on Cloud. When the choices fit they share the width; when they do not, each keeps
 * its own width and the row scrolls sideways. A panel whose sections each draw these tabs gives them one [state].
 */
@Composable
fun <T> PillTabs(
    options: List<T>,
    selected: T?,
    label: @Composable (T) -> String,
    onSelect: (T) -> Unit,
    description: String,
    modifier: Modifier = Modifier,
    state: TrackState = rememberTrackState(),
) {
    val kind = TrackKind.Tabs
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val inner = (constraints.maxWidth - with(LocalDensity.current) { (kind.inset * 2).roundToPx() }).coerceAtLeast(0)
        ChoiceTrack(kind, description, state = state) { chosen ->
            Layout(
                content = {
                    options.forEach { option ->
                        Choice(kind, label(option), option == selected, state.mark, if (option == selected) chosen else Modifier) { onSelect(option) }
                    }
                },
            ) { measurables, constraints ->
                val gap = kind.inset.roundToPx()
                val naturals = measurables.map { it.maxIntrinsicWidth(constraints.maxHeight) }
                val used = naturals.sum() + gap * (measurables.size - 1).coerceAtLeast(0)
                // Fitting: each grows by an equal share of what is left (the web's flex 1 1 auto).
                val extra = if (measurables.isEmpty() || used >= inner) 0 else (inner - used) / measurables.size
                val placeables = measurables.mapIndexed { i, m ->
                    m.measure(Constraints(minWidth = naturals[i] + extra, maxWidth = naturals[i] + extra, maxHeight = constraints.maxHeight))
                }
                val height = placeables.maxOfOrNull { it.height } ?: 0
                val width = placeables.sumOf { it.width } + gap * (placeables.size - 1).coerceAtLeast(0)
                layout(width, height) {
                    var x = 0
                    placeables.forEach {
                        it.placeRelative(x, (height - it.height) / 2)
                        x += it.width + gap
                    }
                }
            }
        }
    }
}
