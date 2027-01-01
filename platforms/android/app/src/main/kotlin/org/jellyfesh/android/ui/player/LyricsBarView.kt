package org.jellyfesh.android.ui.player

import org.jellyfesh.android.ui.theme.sungInk
import org.jellyfesh.android.ui.theme.focusRing
import org.jellyfesh.android.ui.theme.lyricsFamily
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.theme.GlassGrade
import org.jellyfesh.android.ui.theme.GlassSurface
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.time.LocalPlaybackTime
import org.jellyfesh.android.ui.time.TimeDemandEffect
import org.jellyfesh.logic.core.AuxKind
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.core.Timing
import org.jellyfesh.logic.lyrics.LyricRow
import org.jellyfesh.logic.lyrics.LyricsBars
import org.jellyfesh.logic.lyrics.LyricsLayout
import org.jellyfesh.logic.lyrics.WordEffects
import org.jellyfesh.logic.lyrics.WordLight
import org.jellyfesh.logic.lyrics.WordMotion
import org.jellyfesh.logic.lyrics.WordsNow
import org.jellyfesh.logic.player.MiniPlayerPip
import org.jellyfesh.logic.player.PlayerModel
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.logic.time.TimeDemand
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.tokens.Tokens

/** An instrumental the lyrics mark. */
internal const val LYRIC_DOTS = "• • •"

/** The lyrics bar's height: one line, or two with the line's translation. */
fun lyricsBarHeight(withTranslation: Boolean): Dp = if (withTranslation) 58.dp else 42.dp

/**
 * One line that may be wider than its column (the bar's sung line; docs/ui.md, "The player bar",
 * v0.0.9): laid out at its own width ([lineWidth], once it is known), it shows its start (the right
 * end of a right-to-left line, [rtl]) and, when it is too long, fades out at the other edge instead
 * of ending with "…": over its last [fade], or its last 40 % in a narrow column, as Jellyfesh Web's
 * mask. Nothing of it draws outside the column, so it never reaches the controls or the times.
 *
 * The clip and the mask come before the layout: a modifier that did both would draw in the line's
 * own width instead of the column's.
 */
internal fun Modifier.fadeOverflow(lineWidth: () -> Int?, rtl: Boolean, fade: Dp = Tokens.Space.s7.dp): Modifier = this
    .drawWithContent {
        clipRect {
            if (size.width <= 0f || (lineWidth() ?: 0) <= size.width) {
                this@drawWithContent.drawContent()
                return@clipRect
            }
            val edge = (fade.toPx() / size.width).coerceIn(0f, MAX_FADE_FRACTION)
            val mask = if (rtl) {
                Brush.horizontalGradient(0f to Color.Transparent, edge to Color.Black, 1f to Color.Black)
            } else {
                Brush.horizontalGradient(0f to Color.Black, 1f - edge to Color.Black, 1f to Color.Transparent)
            }
            drawIntoCanvas { it.saveLayer(Rect(Offset.Zero, size), Paint()) }
            this@drawWithContent.drawContent()
            drawRect(mask, blendMode = BlendMode.DstIn)
            drawIntoCanvas { it.restore() }
        }
    }
    .layout { measurable, constraints ->
        val line = measurable.measure(constraints.copy(minWidth = 0, maxWidth = Constraints.Infinity))
        val width = if (constraints.hasBoundedWidth) line.width.coerceIn(constraints.minWidth, constraints.maxWidth) else maxOf(line.width, constraints.minWidth)
        layout(width, line.height) {
            // By the line's own direction: its start stays in view.
            line.place(if (rtl) width - line.width else 0, 0)
        }
    }

/** The most of a narrow column the fade takes. */
private const val MAX_FADE_FRACTION = 0.4f

/** Whether the lyrics bar shows a translation line under the current one. */
fun lyricsBarTranslates(state: CoreState): Boolean =
    state.settings.showTranslation && state.currentLyrics?.doc?.tracks?.any { it.kind == AuxKind.Translation } == true

/** What a one-line view shows now ([rememberShownLine]). */
private class ShownLine(
    /** The line; null for an instrumental's dots. */
    val row: LyricRow?,
    /** Whether the line has dimmed: a long pause follows it. */
    val dim: Boolean,
    /** How its words stand; read it while drawing. */
    val words: () -> WordsNow,
) {
    /** Right to left: the line's own direction, or the screen's for one without letters. */
    val rtl: Boolean
        @Composable get() = row != null &&
            (row.direction == TextDir.Rtl || LocalLayoutDirection.current == LayoutDirection.Rtl && row.direction == TextDir.Auto)
}

/**
 * The line of the one-line views (the lyrics bar, the picture-in-picture's, the Artwork layout's),
 * by the pane's rule (the core's, ADR-0051): the one being sung, filling word by word; between two
 * lines the one sung last, which dims in a long pause; an instrumental's dots; before the first
 * line, the one to come. Null without timed lyrics.
 *
 * Recomposes only when the line changes; the sweep is worked out while drawing, by the ported
 * [LyricsBars], so it runs every frame without asking the core.
 */
@Composable
private fun rememberShownLine(state: CoreState, translates: Boolean): ShownLine? {
    val lyrics = state.currentLyrics ?: return null
    val doc = lyrics.doc ?: return null
    val timeline = lyrics.timeline?.takeIf { !it.isEmpty && doc.timing != Timing.Unsynced } ?: return null
    val time = LocalPlaybackTime.current
    // A line without times for its words lights whole, as in Now Playing.
    val words = if (doc.timing == Timing.Word) WordEffects.of(state.settings, Jf.effects.movement) else WordEffects(WordLight.Line)
    val playing = PlayerModel.isPlaying(state.playback.status)
    TimeDemandEffect(TimeDemand.Lyrics(timeline, sweep = playing && words.light == WordLight.Fill, rises = words.rises))
    val rows = remember(doc, translates) { LyricsLayout.rows(doc, translates, false) }
    val arrays = timeline.arrays
    val line by remember(arrays, time) { derivedStateOf { LyricsBars.line(arrays, Math.floorDiv(time.positionUs, 1_000L)) } }
    val row = line.line?.takeIf { !line.dots }?.let(rows::getOrNull)
    val dim = line.dim
    return remember(arrays, row, dim, words, time) {
        val motion = row?.let { WordMotion(arrays, it.index, words) }
        ShownLine(row, dim) {
            if (row == null || dim) {
                WordsNow.None
            } else {
                WordsNow(LyricsLayout.barSweep(row, LyricsBars.bar(arrays, Math.floorDiv(time.positionUs, 1_000L)), words.light), motion, time.positionUs / 1_000f)
            }
        }
    }
}

/**
 * The lyrics bar above the mini-player (docs/ui.md, "Lyrics, word by word"; ADR-0022 §6): the
 * line being sung ([rememberShownLine]), filling word by word in the highlight colour, and its
 * translation when Show Translations is on. Choosing it opens Now Playing's lyrics. Tint only (no
 * live blur): the tab bar and the mini-player are the screen's two blur layers.
 */
@Composable
fun LyricsBarStrip(state: CoreState, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val translates = lyricsBarTranslates(state)
    val shown = rememberShownLine(state, translates) ?: return
    val colors = Jf.colors
    val row = shown.row
    val lyricsLabel = stringResource(R.string.np_lyrics)
    val shape = rounded(lyricsBarHeight(translates) / 2)
    val interaction = remember { MutableInteractionSource() }
    GlassSurface(
        modifier
            .fillMaxWidth()
            .height(lyricsBarHeight(translates))
            .clickable(interaction, indication = null, role = Role.Button, onClick = onOpen)
            .focusRing(interaction, shape)
            .semantics { contentDescription = listOfNotNull(lyricsLabel, row?.text).joinToString(", ") },
        grade = GlassGrade.Veil,
        shape = shape,
        blur = false,
        floating = true,
    ) {
        Column(
            Modifier.fillMaxWidth().padding(horizontal = 20.dp).align(Alignment.Center),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(1.dp, Alignment.CenterVertically),
        ) {
            if (row == null) {
                BasicText(LYRIC_DOTS, style = JfType.listTitle.copy(color = colors.ink50))
            } else {
                // The look's weight and face; its highlight colours the sung words (the accent in Luminous).
                val look = Jf.look
                val style = JfType.listTitle.copy(
                    fontSize = 16.sp,
                    fontWeight = androidx.compose.ui.text.font.FontWeight(look.lyricsWeight),
                    fontFamily = look.lyricsFamily(),
                    textAlign = TextAlign.Center,
                )
                val lit = if (look.sungInk == org.jellyfesh.logic.theme.SungInk.Token) colors.accentText else sungInk()
                LyricText(
                    row,
                    style,
                    ink = { if (shown.dim) colors.ink50 else colors.ink70 },
                    lit = { lit },
                    words = shown.words,
                    softEdge = state.settings.lyricsGradual,
                    fadesOut = true,
                    rtl = shown.rtl,
                )
                row.translation?.let {
                    val ink = if (shown.dim) colors.ink50 else colors.ink70
                    BasicText(it, style = JfType.caption.copy(color = ink, textAlign = TextAlign.Center), maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

/**
 * The lyrics bar's line inside the full player bar (docs/ui.md, "The player bar and the mini
 * player"): under the song's title instead of its artist, as on Jellyfesh Web, the line filling
 * word by word in the highlight colour with its translation when Show Translations is on. Phones
 * show the strip above the capsule instead ([LyricsBarStrip]).
 */
@Composable
fun BarLyricsLine(state: CoreState, modifier: Modifier = Modifier) {
    val shown = rememberShownLine(state, lyricsBarTranslates(state)) ?: return
    Column(modifier, verticalArrangement = Arrangement.spacedBy(1.dp)) {
        SmallLyricsLine(state, shown, JfType.listSecondary.copy(fontSize = 13.sp))
        shown.row?.translation?.let {
            val ink = if (shown.dim) Jf.colors.ink50 else Jf.colors.ink70
            BasicText(it, style = JfType.caption.copy(fontSize = 11.sp, color = ink), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** The line being sung in the mini player, [size] sp, without a translation: the window has room for one line (ADR-0049). */
@Composable
internal fun MiniLyricsLine(state: CoreState, size: Float) {
    val shown = rememberShownLine(state, translates = false) ?: return
    SmallLyricsLine(state, shown, JfType.listSecondary.copy(fontSize = size.sp, lineHeight = MiniPlayerPip.SUNG_LINE_HEIGHT.em))
}

/** One line of the song being sung in [style], or an instrumental's dots. */
@Composable
private fun SmallLyricsLine(state: CoreState, shown: ShownLine, style: TextStyle) {
    val colors = Jf.colors
    val row = shown.row
    if (row == null) {
        BasicText(LYRIC_DOTS, style = style.copy(color = colors.ink50), maxLines = 1)
        return
    }
    val look = Jf.look
    val lit = if (look.sungInk == org.jellyfesh.logic.theme.SungInk.Token) colors.accentText else sungInk()
    LyricText(
        row,
        style.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold, fontFamily = look.lyricsFamily()),
        ink = { if (shown.dim) colors.ink50 else colors.ink70 },
        lit = { lit },
        words = shown.words,
        softEdge = state.settings.lyricsGradual,
        fadesOut = true,
        rtl = shown.rtl,
    )
}

/**
 * The look's Artwork layout (ADR-0020): the line being sung under the cover, large, filling word
 * by word in the highlight colour, with its translation when Show Translations is on; nothing
 * without timed lyrics.
 */
@Composable
fun SungLine(state: CoreState, modifier: Modifier = Modifier) {
    val shown = rememberShownLine(state, state.settings.showTranslation) ?: return
    val colors = Jf.colors
    val row = shown.row
    val look = Jf.look
    val style = JfType.lyricLine(26.sp, row?.cjk == true).copy(
        fontWeight = androidx.compose.ui.text.font.FontWeight(look.lyricsWeight),
        fontFamily = look.lyricsFamily(),
        textAlign = TextAlign.Center,
    )
    Column(modifier.fillMaxWidth().padding(horizontal = 24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        if (row == null) {
            BasicText(LYRIC_DOTS, style = style.copy(color = colors.ink50))
        } else {
            val lit = sungInk()
            LyricText(
                row,
                style,
                ink = { if (shown.dim) colors.ink50 else colors.ink70 },
                lit = { lit },
                words = shown.words,
                softEdge = state.settings.lyricsGradual,
                maxLines = 2,
            )
            row.translation?.let {
                val ink = if (shown.dim) colors.ink50 else colors.ink70
                BasicText(it, style = JfType.small.copy(color = ink, textAlign = TextAlign.Center), maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}
