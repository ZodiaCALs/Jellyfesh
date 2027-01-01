package org.jellyfesh.android.ui.home

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.R
import org.jellyfesh.android.images.ArtKey
import org.jellyfesh.android.ui.LocalPointerCanHover
import org.jellyfesh.android.ui.components.ArtworkImage
import org.jellyfesh.android.ui.components.JfIcon
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.Panel
import org.jellyfesh.android.ui.components.onSecondaryClick
import org.jellyfesh.android.ui.nav.returnFocus
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.LevelGlyph
import org.jellyfesh.android.ui.theme.LocalPlaybackRunning
import org.jellyfesh.android.ui.theme.TouchTarget
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.android.ui.theme.spaced
import org.jellyfesh.logic.format.TimeFormat
import org.jellyfesh.logic.library.CardControls
import org.jellyfesh.logic.library.CompactGrid
import org.jellyfesh.tokens.Tokens

/**
 * A section of Home in the Compact layout (ADR-0050; Settings › Appearance › Layout › Home): its [count]
 * entries in as many columns of small rows as fit ([CompactGrid]), on one grouped surface.
 */
@Composable
internal fun CompactSection(count: Int, modifier: Modifier = Modifier, row: @Composable (Int) -> Unit) {
    Panel(modifier) {
        BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = Tokens.Space.s2.dp, vertical = Tokens.Space.s1.dp)) {
            val grid = CompactGrid.of(maxWidth.value, count)
            Row(horizontalArrangement = Arrangement.spacedBy(CompactGrid.GAP_DP.dp)) {
                for (column in 0 until grid.columns) {
                    Column(Modifier.weight(1f)) { for (i in grid.entries(column)) key(i) { row(i) } }
                }
            }
        }
    }
}

/**
 * A card drawn small: the cover, the title over the artist, and a song's length at the end. Choosing it
 * does what the card does (an album opens, a song plays from there), and its menu is the card's: a long
 * press, a right-click, or More, which shows at all times where nothing can hover and else takes the
 * length's place while the row is pointed at or has the focus ([CardControls]). Play shows over the cover
 * then: [onPlay] where the row itself opens a page. The song playing now is marked as in the lists.
 */
@Composable
internal fun CompactRow(
    title: String,
    subtitle: String?,
    art: ArtKey?,
    onClick: () -> Unit,
    onMenu: () -> Unit,
    onPlay: (() -> Unit)? = null,
    durationMs: Long? = null,
    playing: Boolean = false,
    missing: Boolean = false,
    returnKey: String? = null,
) {
    val colors = Jf.colors
    val interaction = remember { MutableInteractionSource() }
    val hovered by interaction.collectIsHoveredAsState()
    // Focus on the row or on a button in it: they stay while keys move between them.
    var focusWithin by remember { mutableStateOf(false) }
    val raised = hovered || focusWithin
    val keyboard = LocalInputModeManager.current.inputMode == InputMode.Keyboard
    val showsMore = CardControls.showsMore(raised, LocalPointerCanHover.current, keyboard)
    val shape = rounded(Tokens.Radius.rMd.dp)
    val coverShape = rounded(Tokens.Artwork.radiusList.dp)
    Row(
        Modifier
            .returnFocus(returnKey)
            .fillMaxWidth()
            .heightIn(min = maxOf(spaced(CompactGrid.ROW_DP.dp), 52.dp))
            .clip(shape)
            .background(if (playing) colors.accentSoft else if (hovered) colors.fill else Color.Transparent)
            .hoverable(interaction)
            .onFocusChanged { focusWithin = it.hasFocus }
            .onSecondaryClick(onMenu)
            .combinedClickable(
                interaction,
                indication = LocalIndication.current,
                enabled = !missing,
                role = Role.Button,
                onLongClickLabel = stringResource(R.string.a11y_show_menu),
                onLongClick = onMenu,
                onClick = onClick,
            )
            .semantics { selected = playing }
            // The cover is as far from the row's start as from its top.
            .padding(start = 6.dp, end = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Tokens.Space.s3.dp),
    ) {
        Box {
            ArtworkImage(art, title, CompactGrid.COVER_DP.dp, coverShape)
            if (playing || (raised && !missing)) {
                val play = if (playing || onPlay == null) Modifier else Modifier.clickable(onClickLabel = stringResource(R.string.card_play, title), role = Role.Button, onClick = onPlay)
                Box(Modifier.matchParentSize().clip(coverShape).background(colors.scrim).then(play), contentAlignment = Alignment.Center) {
                    if (playing) LevelGlyph(LocalPlaybackRunning.current, tint = Color.White) else JfIcon(R.drawable.ic_play, Color.White, size = 20.dp)
                }
            }
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
            JfText(title, style = JfType.listTitle, color = if (missing) colors.ink30 else if (playing) colors.accentText else colors.ink90, maxLines = 1)
            val second = if (missing) stringResource(R.string.track_missing) else subtitle
            if (second != null) JfText(second, style = JfType.listSecondary, color = colors.ink70, maxLines = 1)
        }
        val length: @Composable (Modifier) -> Unit = { room ->
            if (durationMs != null && durationMs > 0) JfText(TimeFormat.clock(durationMs), room, JfType.listTime, colors.ink50, maxLines = 1)
        }
        val more: @Composable () -> Unit = { if (showsMore) JfIconButton(R.drawable.ic_more, stringResource(R.string.card_more, title), onMenu) }
        if (LocalPointerCanHover.current) {
            // More comes in the length's place, which a row without a length keeps too: nothing moves. The
            // length ends where More's circle does.
            Box(Modifier.width(TouchTarget + 10.dp), contentAlignment = Alignment.CenterEnd) { if (showsMore) more() else length(Modifier.padding(end = 10.dp)) }
        } else {
            Row(verticalAlignment = Alignment.CenterVertically) {
                length(if (showsMore) Modifier else Modifier.padding(end = 10.dp))
                more()
            }
        }
    }
}
