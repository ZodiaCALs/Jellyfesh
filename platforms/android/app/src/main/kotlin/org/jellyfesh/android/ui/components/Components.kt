package org.jellyfesh.android.ui.components

import androidx.compose.foundation.Image
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.isSecondaryPressed
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.R
import org.jellyfesh.android.images.ArtKey
import org.jellyfesh.android.images.rememberArtwork
import org.jellyfesh.android.ui.LocalPointerCanHover
import org.jellyfesh.android.ui.LocalRowWidthDp
import org.jellyfesh.android.ui.LocalWindowWidthDp
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.motion.LocalFlights
import org.jellyfesh.android.ui.motion.Opens
import org.jellyfesh.android.ui.motion.Perch
import org.jellyfesh.android.ui.motion.Pops
import org.jellyfesh.android.ui.motion.perch
import org.jellyfesh.android.ui.motion.rememberGlide
import org.jellyfesh.android.ui.nav.LocalPageKey
import org.jellyfesh.android.ui.nav.returnFocus
import org.jellyfesh.android.ui.nav.returnFocusTitle
import org.jellyfesh.android.ui.theme.BackButton
import org.jellyfesh.android.ui.theme.ButtonKind
import org.jellyfesh.android.ui.theme.GlassGrade
import org.jellyfesh.android.ui.theme.GlassSurface
import org.jellyfesh.android.ui.theme.Ground
import org.jellyfesh.android.ui.theme.IconKind
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.LevelGlyph
import org.jellyfesh.android.ui.theme.LocalGround
import org.jellyfesh.android.ui.theme.LocalPlaybackRunning
import org.jellyfesh.android.ui.theme.TouchTarget
import org.jellyfesh.android.ui.theme.jfShadow
import org.jellyfesh.android.ui.theme.pressScale
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.android.ui.theme.spaced
import org.jellyfesh.logic.format.Labels
import org.jellyfesh.logic.format.TimeFormat
import org.jellyfesh.logic.library.CardControls
import org.jellyfesh.logic.library.SongRowLayout
import org.jellyfesh.logic.library.SongRows
import org.jellyfesh.logic.motion.Moves
import org.jellyfesh.logic.motion.Turn
import org.jellyfesh.logic.theme.Luminous
import org.jellyfesh.tokens.Tokens
import org.jellyfesh.android.ui.motion.Tick

/**
 * Artwork at [size]: the image once it has loaded off the main thread, else a placeholder tile
 * with the title's first letter on the accent's soft tint. Decorative: rows say what they are. [want] is for
 * one that is drawn larger than it is laid out: how many pixels wide.
 */
@Composable
fun ArtworkImage(key: ArtKey?, title: String, size: Dp, shape: Shape, modifier: Modifier = Modifier, want: Int? = null) {
    val px = want ?: with(LocalDensity.current) { size.roundToPx() }
    val image = rememberArtwork(LocalGraph.current.images, key, px)
    ArtworkTile(image, title, shape, modifier.size(size))
}

/** Artwork that fills the width it is given, square ([ArtworkImage] for a known width). */
@Composable
fun ArtworkFill(key: ArtKey?, title: String, shape: Shape, sizePx: Int, modifier: Modifier = Modifier) {
    val image = rememberArtwork(LocalGraph.current.images, key, sizePx)
    ArtworkTile(image, title, shape, modifier.fillMaxWidth().aspectRatio(1f))
}

@Composable
private fun ArtworkTile(image: androidx.compose.ui.graphics.ImageBitmap?, title: String, shape: Shape, modifier: Modifier) {
    val colors = Jf.colors
    Box(modifier.clip(shape).background(colors.accentSoft), contentAlignment = Alignment.Center) {
        if (image != null) {
            Image(image, contentDescription = null, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize())
        } else {
            JfText(Labels.initial(title), style = JfType.heading, color = colors.accentText, maxLines = 1)
        }
    }
}

/**
 * Right-click (a mouse's secondary button, a touchpad's two-finger click) runs [onClick]: the
 * element's menu, as in every app (docs/ui.md, "Rows and cards"). The press is consumed before the
 * element's own click sees it, so a right-click never also plays or opens.
 */
fun Modifier.onSecondaryClick(onClick: (() -> Unit)?): Modifier = if (onClick == null) this else pointerInput(onClick) {
    awaitPointerEventScope {
        while (true) {
            val event = awaitPointerEvent(PointerEventPass.Initial)
            if (event.type == PointerEventType.Press && event.buttons.isSecondaryPressed) {
                event.changes.forEach { it.consume() }
                onClick()
            }
        }
    }
}

/** A song row's heart (docs/ui.md, v0.0.10): whether the song is a favourite, and what toggles it. */
@Immutable
data class RowHeart(val on: Boolean, val toggle: () -> Unit)

/**
 * The names under a song row's title (v0.0.10): the artist and the album (null on the album's own
 * page), each with the page it opens where it has one ([toArtist], [toAlbum]), and a [note] after
 * them ("Also in …", why it cannot play here).
 */
@Immutable
data class RowNames(
    val artist: String?,
    val album: String?,
    val toArtist: (() -> Unit)? = null,
    val toAlbum: (() -> Unit)? = null,
    val note: String? = null,
)

/**
 * A track row (52 dp, Tokens.Player.rowHeight): artwork or a number, the title over a secondary
 * line, then the trailing columns. The row playing now is accent-soft with its title in accent
 * text, marked as selected, and (numbered rows) shows the level glyph, which moves only while
 * music plays (after Apple Music, v0.0.4). Rows and cards (v0.0.9): More shows on every row
 * (phones have no hover); a long press or a right-click opens the same menu ([onMenu]); a mouse
 * over the row or keyboard focus on it shows the play button over its artwork or number, as on
 * Jellyfesh Web (the row plays from there when chosen).
 *
 * Song rows (v0.0.10, [SongRows]): the [heart] on every song row, the playing row included; with
 * [names], the line under the title is "Artist · Album", or from 720 dp of row width the album
 * has a column of its own; the heart, the length and More keep fixed widths 4 dp apart so they
 * line up down the list. Phones leave out the length; there and on touch screens the names are
 * text (More holds Go to Album and Go to Artist), elsewhere links to their pages that take no
 * focus stop and are underlined under the pointer.
 */
@Composable
fun TrackRow(
    title: String,
    subtitle: String?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    art: ArtKey? = null,
    showArt: Boolean = true,
    number: Int? = null,
    durationMs: Long? = null,
    playing: Boolean = false,
    missing: Boolean = false,
    favorite: Boolean = false,
    /** A source's song whose file is on this device: the Downloaded mark (ADR-0025). */
    downloaded: Boolean = false,
    onMore: (() -> Unit)? = null,
    trailing: (@Composable RowScope.() -> Unit)? = null,
    /** False for a row that does nothing when chosen (a missing file, a song that cannot play here and has no link). */
    enabled: Boolean = !missing,
    /** Drawn in the faint ink: a missing file, or a source's song that cannot play here (its [subtitle] says why). */
    dimmed: Boolean = missing,
    /** Long press and right-click: the row's menu; More's, unless the row draws its own More in [trailing]. */
    onMenu: (() -> Unit)? = onMore,
    /** The song's heart (v0.0.10); without it a favourite shows the small filled mark. */
    heart: RowHeart? = null,
    /** The names under the title as columns and links (v0.0.10); without them [subtitle] reads as it is. */
    names: RowNames? = null,
    /** What Back focuses again after a page opened from this row (PRI-06; [ReturnFocus.song]). */
    returnKey: String? = null,
) {
    val colors = Jf.colors
    val moreLabel = stringResource(R.string.action_more)
    val menuLabel = stringResource(R.string.a11y_show_menu)
    val haptics = LocalHapticFeedback.current
    val interaction = remember { MutableInteractionSource() }
    val windowWidth = LocalWindowWidthDp.current
    val canHover = LocalPointerCanHover.current
    // Under a finger alone there is nothing to follow, and a row of a long list follows nothing for it.
    val pointed = (canHover || LocalInputModeManager.current.inputMode == InputMode.Keyboard) && pointedAt(interaction)
    val showPlay = enabled && !playing && pointed
    // What the window decides (the length, the links); the row's own width decides the album's column.
    val base = SongRows.layout(0f, windowWidth, canHover, hasAlbum = false)
    Row(
        modifier
            .returnFocus(returnKey)
            .fillMaxWidth()
            // 52 dp as on the Mac, at the look's density (never under the 48 dp touch target).
            .heightIn(min = maxOf(spaced(Tokens.Player.rowHeight.dp), 48.dp))
            .then(if (playing) Modifier.padding(horizontal = 6.dp).background(colors.accentSoft, rounded(Tokens.Radius.rMd.dp)) else Modifier)
            .then(if (canHover) Modifier.onSecondaryClick(onMenu) else Modifier)
            .combinedClickable(
                interaction,
                indication = LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onLongClickLabel = menuLabel.takeIf { onMenu != null },
                onLongClick = onMenu,
                onClick = onClick,
            )
            // A row that does nothing when chosen still opens its menu on a long press (TalkBack has More).
            .then(
                if (!enabled && onMenu != null) {
                    Modifier.pointerInput(onMenu) {
                        detectTapGestures(onLongPress = {
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            onMenu()
                        })
                    }
                } else {
                    Modifier
                },
            )
            .semantics { selected = playing }
            .padding(horizontal = if (playing) 10.dp else 16.dp, vertical = spaced(4.dp)),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        when {
            number != null -> Box(Modifier.width(28.dp), contentAlignment = Alignment.Center) {
                when {
                    playing -> LevelGlyph(LocalPlaybackRunning.current)
                    showPlay -> JfIcon(R.drawable.ic_play, colors.ink90, size = 16.dp)
                    else -> JfText(number.toString(), style = JfType.listTime, color = colors.ink50, maxLines = 1)
                }
            }
            showArt -> Box {
                val shape = rounded(Tokens.Artwork.radiusList.dp)
                ArtworkImage(art, title, RowArt, shape)
                if (showPlay) {
                    Box(Modifier.matchParentSize().background(colors.scrim, shape), contentAlignment = Alignment.Center) {
                        JfIcon(R.drawable.ic_play, colors.onAccent, size = 18.dp)
                    }
                }
            }
        }
        val titleColor = when {
            dimmed -> colors.ink30
            playing -> colors.accentText
            else -> colors.ink90
        }
        val rowWidth = LocalRowWidthDp.current
        if (names != null && names.album != null && base.length && rowWidth > 0f) {
            // The page knows how wide its rows are, so none of them is measured for it.
            Box(Modifier.weight(1f)) { SongLines(title, titleColor, names, SongRows.layout(rowWidth, windowWidth, canHover, hasAlbum = true), missing) }
        } else if (names != null && names.album != null && base.length) {
            // Wide enough for the album's own column? The row's width is the text's and the rest's.
            BoxWithConstraints(Modifier.weight(1f)) {
                val rest = TrackRowRest + (if (number != null) 28.dp + 12.dp else if (showArt) RowArt + 12.dp else 0.dp)
                val layout = SongRows.layout((maxWidth + rest).value, windowWidth, canHover, hasAlbum = true)
                SongLines(title, titleColor, names, layout, missing)
            }
        } else if (names != null) {
            Box(Modifier.weight(1f)) { SongLines(title, titleColor, names, base, missing) }
        } else {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                JfText(title, style = JfType.listTitle, color = titleColor, maxLines = 1)
                val second = if (missing) stringResource(R.string.track_missing) else subtitle
                if (second != null) JfText(second, style = JfType.listSecondary, color = colors.ink70, maxLines = 1)
            }
        }
        if (heart == null && favorite) JfIcon(R.drawable.ic_heart_filled, colors.accentText, size = 16.dp, description = stringResource(R.string.a11y_favourite))
        Tick(downloaded) { JfIcon(R.drawable.ic_downloaded, colors.ink50, size = 16.dp, description = stringResource(R.string.a11y_downloaded)) }
        // The heart, the length and More: fixed widths 4 dp apart, lined up down the list.
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(SongRows.TRAILING_GAP_DP.dp)) {
            if (heart != null) HeartButton(heart, title)
            if (heart != null && base.length) {
                Box(Modifier.width(SongRows.LENGTH_DP.dp), contentAlignment = Alignment.CenterEnd) {
                    if (durationMs != null && durationMs > 0) JfText(TimeFormat.clock(durationMs), style = JfType.listTime, color = colors.ink50, maxLines = 1)
                }
            } else if (heart == null && durationMs != null && durationMs > 0) {
                JfText(TimeFormat.clock(durationMs), style = JfType.listTime, color = colors.ink50, maxLines = 1)
            }
            if (onMore != null) JfIconButton(R.drawable.ic_more, moreLabel, onMore)
        }
        trailing?.invoke(this)
    }
}

/** Whether a pointer is over what [interaction] is of, or the focus on it. */
@Composable
private fun pointedAt(interaction: MutableInteractionSource): Boolean {
    val hovered by interaction.collectIsHoveredAsState()
    val focused by interaction.collectIsFocusedAsState()
    return hovered || focused
}

/** A track row's artwork: 40 dp, as on the Mac. */
private val RowArt = 40.dp

/** A row of a long list while its page is read: its place, as high as the row will be, with a quiet tile and two lines. */
@Composable
fun TrackRowWaiting(modifier: Modifier = Modifier) {
    val fill = Jf.colors.ink06
    val tile = rounded(Tokens.Artwork.radiusList.dp)
    Row(
        modifier.fillMaxWidth().heightIn(min = maxOf(spaced(Tokens.Player.rowHeight.dp), 48.dp)).padding(horizontal = 16.dp, vertical = spaced(4.dp)),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(RowArt).background(fill, tile))
        // As high as the row's two lines, whatever the size of the text, and as its buttons.
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WaitingLine(JfType.listTitle, 0.5f, fill)
            WaitingLine(JfType.listSecondary, 0.3f, fill)
        }
        Spacer(Modifier.height(TouchTarget))
    }
}

/** A cover of a long list while its page is read ([TrackRowWaiting]). */
@Composable
fun AlbumCardWaiting(modifier: Modifier = Modifier) {
    val fill = Jf.colors.ink06
    Column(modifier.padding(4.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(Modifier.fillMaxWidth().aspectRatio(1f).background(fill, rounded(Tokens.Artwork.radiusGrid.dp)))
        Column(Modifier.padding(horizontal = 2.dp)) {
            WaitingLine(JfType.listTitle, 0.7f, fill)
            WaitingLine(JfType.listSecondary, 0.5f, fill)
        }
    }
}

/** A line of text that is not there yet: as high as one of [style], and [share] of the width. */
@Composable
private fun WaitingLine(style: TextStyle, share: Float, fill: Color) {
    val height = with(LocalDensity.current) { style.lineHeight.toDp() }
    Box(Modifier.fillMaxWidth().height(height), contentAlignment = Alignment.CenterStart) {
        Box(Modifier.fillMaxWidth(share).height(height / 2).background(fill, CircleShape))
    }
}

/** What a song row's text shares its width with, besides the artwork: the sides, the gaps and the trailing columns. */
private val TrackRowRest = 16.dp + 16.dp + 12.dp + SongRows.HEART_DP.dp + SongRows.LENGTH_DP.dp + TouchTarget + (2 * SongRows.TRAILING_GAP_DP).dp

/** The title over the names, and the album's own column when [layout] gives it one. */
@Composable
private fun SongLines(title: String, titleColor: Color, names: RowNames, layout: SongRowLayout, missing: Boolean) {
    val colors = Jf.colors
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.weight(if (layout.albumColumn) SongRows.TITLE_WEIGHT else 1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            JfText(title, style = JfType.listTitle, color = titleColor, maxLines = 1)
            if (missing) {
                JfText(stringResource(R.string.track_missing), style = JfType.listSecondary, color = colors.ink70, maxLines = 1)
            } else {
                NamesLine(names, layout)
            }
        }
        if (layout.albumColumn && names.album != null) {
            Box(Modifier.weight(SongRows.ALBUM_WEIGHT)) {
                RowName(names.album, names.toAlbum.takeIf { layout.links })
            }
        }
    }
}

/** "Artist · Album" (the artist alone while the album has its own column), then the note. */
@Composable
private fun NamesLine(names: RowNames, layout: SongRowLayout) =
    SongNamesLine(names, links = layout.links, albumInline = !layout.albumColumn)

/**
 * A song's names on one line: "Artist · Album" ([albumInline]; else the artist alone), then the
 * note. With [links], each name with a page is a link to it ([RowName]); the line between them
 * stays text, so a click there goes to what lies under it (a row plays, the player bar opens Now
 * Playing).
 */
@Composable
fun SongNamesLine(names: RowNames, links: Boolean, albumInline: Boolean = true, style: TextStyle = JfType.listSecondary, modifier: Modifier = Modifier) {
    val colors = Jf.colors
    val inlineAlbum = names.album.takeIf { albumInline }
    if (!links || (names.toArtist == null && (inlineAlbum == null || names.toAlbum == null))) {
        val text = listOfNotNull(SongRows.secondLine(names.artist, names.album, albumColumn = !albumInline), names.note).joinToString(" · ")
        if (text.isNotEmpty()) JfText(text, modifier, style = style, color = colors.ink70, maxLines = 1)
        return
    }
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        val parts = listOfNotNull(
            names.artist?.takeIf { it.isNotBlank() }?.let { it to names.toArtist },
            inlineAlbum?.takeIf { it.isNotBlank() }?.let { it to names.toAlbum },
        )
        parts.forEachIndexed { i, (text, go) ->
            if (i > 0) JfText(" · ", style = style, color = colors.ink70, maxLines = 1)
            RowName(text, go, Modifier.weight(1f, fill = false), style)
        }
        names.note?.let { JfText(" · $it", style = style, color = colors.ink70, maxLines = 1, modifier = Modifier.weight(1f, fill = false)) }
    }
}

/**
 * An artist or album name: with [go], a link to its page. It takes no focus stop and adds no
 * accessibility action (the song menu has Go to Album and Go to Artist); a click on it opens the
 * page instead of playing the row; it is underlined while the pointer is over it.
 */
@Composable
private fun RowName(text: String, go: (() -> Unit)?, modifier: Modifier = Modifier, style: TextStyle = JfType.listSecondary) {
    val colors = Jf.colors
    if (go == null) {
        JfText(text, modifier, style = style, color = colors.ink70, maxLines = 1)
        return
    }
    val interaction = remember { MutableInteractionSource() }
    val hovered by interaction.collectIsHoveredAsState()
    JfText(
        text,
        modifier
            .hoverable(interaction)
            .pointerHoverIcon(PointerIcon.Hand)
            .pointerInput(go) { detectTapGestures(onTap = { go() }) },
        style = style.copy(textDecoration = if (hovered) TextDecoration.Underline else null),
        color = if (hovered) colors.ink90 else colors.ink70,
        maxLines = 1,
    )
}

/**
 * A song's heart (v0.0.10): an outline until the song is a favourite, then filled in accent text.
 * It does what Add to Favourites and Remove from Favourites do, and its label names the song.
 */
@Composable
fun HeartButton(heart: RowHeart, title: String, modifier: Modifier = Modifier, kind: IconKind = IconKind.Heart, ink: Color = Jf.colors.ink50) {
    val accent = Jf.colors.accentText
    // It pops where it was pressed; one the library says later is simply there.
    var pressed by remember { mutableStateOf(false) }
    JfIconButton(
        R.drawable.ic_heart,
        stringResource(if (heart.on) R.string.heart_remove else R.string.heart_add, title),
        {
            pressed = true
            heart.toggle()
        },
        modifier,
        kind,
    ) { size ->
        Pops(heart.on, pressed) { on -> JfIcon(if (on) R.drawable.ic_heart_filled else R.drawable.ic_heart, if (on) accent else ink, size = size) }
    }
}

/**
 * A row with a leading glyph tile, a title, a secondary line and a chevron (artists, playlists).
 * With [onMore], a long press or a right-click opens the same menu (docs/ui.md, "Rows and cards").
 */
@Composable
fun NavRow(
    title: String,
    subtitle: String?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    leading: @Composable () -> Unit = {},
    onMore: (() -> Unit)? = null,
    /** The glyph at the end: the chevron of a row that opens a page, or another (Open in {Service}). */
    trailingIcon: Int = R.drawable.ic_chevron_right,
    /** A short badge before the chevron ("Pro" on what Jellyfesh Pro opens while it is inactive). */
    badge: String? = null,
    /** The key of the page it opens: Back focuses it again (PRI-06, [ReturnFocus.keyOf]). */
    returnKey: String? = null,
) {
    val colors = Jf.colors
    val menuLabel = stringResource(R.string.a11y_show_menu)
    Row(
        modifier
            .returnFocus(returnKey)
            .fillMaxWidth()
            .heightIn(min = maxOf(spaced(60.dp), 48.dp))
            .onSecondaryClick(onMore)
            .combinedClickable(role = Role.Button, onLongClickLabel = menuLabel.takeIf { onMore != null }, onLongClick = onMore, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = spaced(6.dp)),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        leading()
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            JfText(title, style = JfType.listTitle, maxLines = 1)
            if (subtitle != null) JfText(subtitle, style = JfType.listSecondary, color = colors.ink70, maxLines = 1)
        }
        // The Pro badge, as the Mac's (the only badge these rows carry).
        if (badge != null) org.jellyfesh.android.ui.theme.ProBadge()
        if (onMore != null) JfIconButton(R.drawable.ic_more, stringResource(R.string.action_more), onMore)
        JfIcon(trailingIcon, colors.ink30, size = 18.dp)
    }
}

/** A round tile with a letter (artists) or a glyph. */
@Composable
fun InitialTile(text: String, size: Dp = 44.dp, icon: Int? = null) {
    val colors = Jf.colors
    Box(Modifier.size(size).clip(CircleShape).background(colors.accentSoft), contentAlignment = Alignment.Center) {
        if (icon != null) JfIcon(icon, colors.accentText, size = size * 0.5f) else JfText(Labels.initial(text), style = JfType.label, color = colors.accentText)
    }
}

/**
 * An album card for grids and shelves (Luminous): square artwork with artwork.radius-grid (16)
 * and shadow-2, title and artist. Hovering with a mouse (desktop mode) or keyboard focus on the
 * card or a button in it lifts the cover and shows a play button in its bottom start corner
 * ([onPlay]) and More in its top end corner; a press makes it a little smaller (after Apple
 * Music). Where nothing can hover (no mouse, touchpad or trackball), More shows at all times
 * ([CardControls]). A tap opens it; More, a long press or a right-click opens its menu ([onMenu]:
 * Play, Shuffle, Play Next, Play Last, Add to Playlist…, Go to Artist, Download and Open in
 * {Service}, as the item allows; docs/ui.md, "Rows and cards").
 */
@Composable
fun AlbumCard(
    title: String,
    subtitle: String?,
    art: ArtKey?,
    sizePx: Int,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    onMenu: (() -> Unit)? = null,
    onPlay: (() -> Unit)? = null,
    /** The key of the page it opens: Back focuses it again (PRI-06, [ReturnFocus.keyOf]). */
    returnKey: String? = null,
    /** Whose it is, for the page it opens to say until it has read it. */
    artist: String? = null,
) {
    val colors = Jf.colors
    val menuLabel = stringResource(R.string.a11y_show_menu)
    val moves = Jf.effects.moves
    val interaction = remember { MutableInteractionSource() }
    val hovered by interaction.collectIsHoveredAsState()
    // Focus on the card or on its play button or More: the buttons stay while keys move between them.
    var focusWithin by remember { mutableStateOf(false) }
    val raised = hovered || focusWithin
    val keyboard = LocalInputModeManager.current.inputMode == InputMode.Keyboard
    val canHover = LocalPointerCanHover.current
    val showsMore = onMenu != null && CardControls.showsMore(raised, canHover, keyboard)
    val coverShape = rounded(Tokens.Artwork.radiusGrid.dp)
    // The cover grows out of its card into the page it opens (docs/ui.md, "Movement").
    val flights = LocalFlights.current
    val page = LocalPageKey.current
    val perch = remember(page, returnKey) { if (page != null && returnKey != null) Perch(page, returnKey) else null }
    Column(
        modifier
            .returnFocus(returnKey)
            .clip(rounded(Tokens.Radius.rLg.dp))
            .hoverable(interaction)
            .onFocusChanged { focusWithin = it.hasFocus }
            .onSecondaryClick(onMenu)
            .combinedClickable(
                interaction,
                indication = LocalIndication.current,
                role = Role.Button,
                onLongClickLabel = menuLabel.takeIf { onMenu != null },
                onLongClick = onMenu,
                onClick = {
                    if (perch != null) flights?.press(perch, artist)
                    onClick()
                },
            )
            .semantics(mergeDescendants = true) {}
            .padding(4.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(Modifier.pressScale(interaction).raises(raised, moves).jfShadow(if (raised) 3 else 2, coverShape)) {
            ArtworkFill(art, title, coverShape, sizePx, Modifier.perch(perch, art, title, Tokens.Artwork.radiusGrid.dp * Jf.look.cornerScale))
            // On a cover they have a surface of their own: the tint alone, for a third live layer would
            // break the glass budget, and it reads on any cover.
            if (onPlay != null) {
                Opens(CardControls.showsPlay(raised), moves.hoverButton, Modifier.align(Alignment.BottomStart).padding(8.dp)) {
                    JfIconButton(R.drawable.ic_play, stringResource(R.string.card_play, title), onPlay, kind = IconKind.Bar, ground = Ground.Page)
                }
            }
            if (onMenu != null) {
                val more = @Composable { JfIconButton(R.drawable.ic_more, stringResource(R.string.card_more, title), onMenu, kind = IconKind.Row, ground = Ground.Page) }
                val corner = Modifier.align(Alignment.TopEnd).padding(8.dp)
                // On touch screens it is always there to tap.
                if (canHover) Opens(showsMore, Turn(moves.fade, moves.fade), corner, content = more) else if (showsMore) Box(corner) { more() }
            }
        }
        Column(Modifier.padding(horizontal = 2.dp)) {
            JfText(title, style = JfType.listTitle, maxLines = 1)
            if (subtitle != null) JfText(subtitle, style = JfType.listSecondary, color = colors.ink70, maxLines = 1)
        }
    }
}

/** A cover pointed at comes up a little and grows; only while it is, so a long list has no layer for it. */
@Composable
private fun Modifier.raises(raised: Boolean, moves: Moves): Modifier {
    var ever by remember { mutableStateOf(false) }
    if (raised) ever = true
    if (!ever) return this
    val up = rememberGlide(if (raised) 1f else 0f, moves.hover, from = 0f)
    return graphicsLayer {
        translationY = -moves.hoverLift.dp.toPx() * up.value
        scaleX = 1f + (moves.hoverScale - 1f) * up.value
        scaleY = scaleX
    }
}

/**
 * A section heading (Misty Heading, 20/700, or [style] for a subsection), marked as a heading for
 * TalkBack.
 */
@Composable
fun SectionHeader(text: String, modifier: Modifier = Modifier, style: TextStyle = JfType.section, action: (@Composable () -> Unit)? = null) {
    Row(
        modifier.fillMaxWidth().padding(horizontal = 16.dp).padding(top = spaced(20.dp), bottom = spaced(8.dp)),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        JfText(text, style = style, maxLines = 2, modifier = Modifier.weight(1f).semantics { heading() })
        if (action != null) HeadingAction { action() }
    }
}

/**
 * What stands at a heading's end: a button is higher than the line and reaches past it, so a heading
 * stands as far under what is above it with a button as without.
 */
@Composable
fun HeadingAction(action: @Composable RowScope.() -> Unit) {
    Row(
        Modifier.height(28.dp).wrapContentHeight(unbounded = true),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        content = action,
    )
}

/**
 * A page's title block, as Jellyfesh Web's: a large title (type.text-h2, 30.4, under 900 dp;
 * type.text-h1, 48, from 900 dp), a line under it and actions on the right (a sort menu).
 */
@Composable
fun ScreenTitle(title: String, modifier: Modifier = Modifier, subtitle: String? = null, actions: @Composable RowScope.() -> Unit = {}) {
    val colors = Jf.colors
    val width = LocalWindowWidthDp.current
    val size = Luminous.pageTitleSp(width, Tokens.TypeScale.textH2, Tokens.TypeScale.textH1)
    Row(
        modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Column(Modifier.weight(1f)) {
            JfText(title, style = JfType.pageTitle(size), maxLines = 2, modifier = Modifier.returnFocusTitle().semantics { heading() })
            if (subtitle != null) JfText(subtitle, style = JfType.small, color = colors.ink70, maxLines = 2)
        }
        HeadingAction(actions)
    }
}

/**
 * A detail page's top bar: Jellyfesh Web's Back (the chevron and "Back" in accent text), then the
 * title once the header has scrolled away, and the page's actions.
 */
@Composable
fun BackBar(onBack: () -> Unit, modifier: Modifier = Modifier, title: String? = null, actions: @Composable RowScope.() -> Unit = {}) {
    Row(
        modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = 4.dp, end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        BackButton(onBack)
        if (title != null) {
            JfText(title, style = JfType.label.copy(fontSize = JfType.body.fontSize), maxLines = 1, modifier = Modifier.weight(1f))
        } else {
            Spacer(Modifier.weight(1f))
        }
        actions()
    }
}

/** An empty list: a glyph, a title, a sentence and an optional action. */
@Composable
fun EmptyState(icon: Int, title: String, body: String?, modifier: Modifier = Modifier, action: (@Composable () -> Unit)? = null) {
    val colors = Jf.colors
    Column(
        modifier.fillMaxWidth().padding(horizontal = 32.dp, vertical = 40.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(Modifier.size(64.dp).clip(CircleShape).background(colors.accentSoft), contentAlignment = Alignment.Center) {
            JfIcon(icon, colors.accentText, size = 28.dp)
        }
        JfText(title, style = JfType.heading, textAlign = TextAlign.Center)
        if (body != null) JfText(body, style = JfType.small, color = colors.ink70, textAlign = TextAlign.Center, modifier = Modifier.widthIn(max = 420.dp))
        if (action != null) Box(Modifier.padding(top = 6.dp)) { action() }
    }
}

/** A notice in a list: a feature not in this build yet, or a failure ([title] above the text, when it has one). */
@Composable
fun Notice(text: String, modifier: Modifier = Modifier, warning: Boolean = false, action: Pair<String, () -> Unit>? = null, title: String? = null) {
    val colors = Jf.colors
    Row(
        modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 8.dp)
            .clip(rounded(Tokens.Radius.rLg.dp))
            .background(colors.fill)
            .border(1.dp, colors.lineSoft, rounded(Tokens.Radius.rLg.dp))
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        JfIcon(if (warning) R.drawable.ic_warning else R.drawable.ic_info, if (warning) colors.warning else colors.accentText, size = 20.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            if (title != null) JfText(title, style = JfType.label, color = colors.ink90)
            JfText(text, style = JfType.small, color = colors.ink70)
        }
        if (action != null) JfButton(action.first, action.second, kind = ButtonKind.Small)
    }
}

/** A quiet "Loading…" row while the first page of a list loads. */
@Composable
fun LoadingRow(modifier: Modifier = Modifier) {
    val text = stringResource(R.string.state_loading)
    Box(
        modifier.fillMaxWidth().height(72.dp).clearAndSetSemantics { contentDescription = text },
        contentAlignment = Alignment.Center,
    ) {
        JfText(text, style = JfType.small, color = Jf.colors.ink50)
    }
}

/**
 * A grouped surface (Luminous): settings groups and short lists take the Mist glass tint without
 * live blur, Misty's edge and shadow-1, radius 24 (r-2xl); solid Cloud where glass falls back.
 */
@Composable
fun Panel(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val shape = rounded(Tokens.Radius.r2xl.dp)
    GlassSurface(
        modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = spaced(6.dp)),
        grade = GlassGrade.Mist,
        shape = shape,
        blur = false,
        raised = true,
    ) {
        // Narrower than the page: its rows measure themselves.
        CompositionLocalProvider(LocalGround provides Ground.Card, LocalRowWidthDp provides 0f) {
            Column(Modifier.fillMaxWidth().clip(shape).padding(vertical = 4.dp), content = content)
        }
    }
}

/**
 * A row inside a [Panel]: a title, an optional description and a control at the end, as the Mac's
 * settings rows: at least 60 dp high, the title 15 sp semibold over the description 13 sp in ink-70.
 */
@Composable
fun SettingRow(
    title: String,
    modifier: Modifier = Modifier,
    description: String? = null,
    onClick: (() -> Unit)? = null,
    control: (@Composable () -> Unit)? = null,
) {
    val colors = Jf.colors
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = maxOf(spaced(60.dp), 48.dp))
            .then(if (onClick != null) Modifier.clickable(role = Role.Button, onClick = onClick) else Modifier)
            .padding(horizontal = 16.dp, vertical = spaced(12.dp)),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            JfText(title, style = JfType.settingTitle)
            if (description != null) JfText(description, style = JfType.settingHelp, color = colors.ink70)
        }
        control?.invoke()
    }
}

/**
 * One choice of a list that picks one (a sort menu, the equalizer's presets, the output device):
 * its label, and a check mark when chosen. TalkBack reads it as a radio button. [inset] is 20 dp
 * in sheets and 16 dp in a [Panel]; [fontFamily], [fontWeight] and [locales] are for a name that is in its own.
 */
@Composable
fun ChoiceRow(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    inset: Dp = 20.dp,
    fontFamily: androidx.compose.ui.text.font.FontFamily? = null,
    locales: androidx.compose.ui.text.intl.LocaleList? = null,
    fontWeight: androidx.compose.ui.text.font.FontWeight? = null,
) {
    val colors = Jf.colors
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .selectable(selected, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = inset),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        JfText(
            label,
            style = JfType.listTitle.copy(fontSize = JfType.body.fontSize, fontFamily = fontFamily, localeList = locales, fontWeight = fontWeight ?: JfType.listTitle.fontWeight),
            color = if (selected) colors.accentText else colors.ink90,
            maxLines = 1,
            modifier = Modifier.weight(1f),
        )
        Tick(selected) { JfIcon(R.drawable.ic_check, colors.accentText, size = 20.dp) }
    }
}

/** A hairline between rows of a panel. */
@Composable
fun Divider(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().padding(start = 16.dp).height(1.dp).background(Jf.colors.lineSoft))
}

/** Lets a full-width header inside padded content reach the edges again ([horizontal] each side). */
fun Modifier.bleed(horizontal: Dp): Modifier = layout { measurable, constraints ->
    val extra = (horizontal * 2).roundToPx()
    val placeable = measurable.measure(
        constraints.copy(
            minWidth = (constraints.minWidth + extra).coerceAtLeast(0),
            maxWidth = if (constraints.hasBoundedWidth) constraints.maxWidth + extra else constraints.maxWidth,
        ),
    )
    val width = (placeable.width - extra).coerceAtLeast(0)
    layout(width, placeable.height) { placeable.place(-horizontal.roundToPx(), 0) }
}
