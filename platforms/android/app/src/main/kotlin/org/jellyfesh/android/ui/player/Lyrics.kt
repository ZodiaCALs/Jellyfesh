package org.jellyfesh.android.ui.player

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.EmptyState
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfMotion
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.fadeEdges
import org.jellyfesh.android.ui.theme.focusRing
import org.jellyfesh.android.ui.theme.fontFamily
import org.jellyfesh.android.ui.theme.rememberSoftFill
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.android.ui.theme.sungInk
import org.jellyfesh.android.ui.time.LocalPlaybackTime
import org.jellyfesh.android.ui.time.TimeDemandEffect
import org.jellyfesh.logic.core.LyricsAlign
import org.jellyfesh.logic.core.LyricsSize
import org.jellyfesh.logic.core.LyricsSnapshot
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.core.Timing
import org.jellyfesh.logic.lyrics.LyricLineKind
import org.jellyfesh.logic.lyrics.LyricPlace
import org.jellyfesh.logic.lyrics.LyricPlaces
import org.jellyfesh.logic.lyrics.LyricRow
import org.jellyfesh.logic.lyrics.LyricsFollow
import org.jellyfesh.logic.lyrics.LyricsLayout
import org.jellyfesh.logic.player.LyricLineRole
import org.jellyfesh.logic.player.NowPlayingMotion
import org.jellyfesh.logic.player.PlayerModel
import org.jellyfesh.logic.theme.Luminous
import org.jellyfesh.logic.time.LyricCursor
import org.jellyfesh.logic.time.TimeDemand
import org.jellyfesh.tokens.Tokens

/**
 * The lyrics of the track playing (docs/lyrics-model.md, "Display behaviour"; Luminous in
 * v0.0.6): bold lines up to 40 sp (lyrics.line, scaled for phones as its fluid range allows), the
 * current line in ink-90, lines still to come in lyrics.ink-inactive (ink-50) and sung ones in
 * ink-30, every line at the same size and crisp (no glow, no blur: ADR-0038), the karaoke sweep
 * filling words linearly as they are sung. The current line sits at 38 % of the view and moves
 * there in 380 ms (Fluid), each following line starting 40 ms after the one above so they settle
 * in a cascade; the lines fade towards the pane's top and bottom. The Lyrics size and alignment
 * settings apply live. Under reduced motion there is no sweep, no cascade and no scrolling
 * animation: the current line lights whole and the view jumps.
 *
 * A line keeps its layout while it is sung, as every line is drawn from one text ([LyricText]);
 * between two lines the one just sung stays the current one, and dims only in a long gap
 * ([LyricPlaces]).
 *
 * Scrolling by hand pauses the follow for 4 s. A tap anywhere on a timed line plays from it, and
 * brings the list back to it if the person had scrolled away.
 *
 * Time costs nothing between changes: the view registers the lyric timeline with the ticker, which
 * wakes at its next change, and every frame only while a word is being sung, the view is visible
 * and playback runs. Only the current line reads the position, in its draw phase.
 */
@Composable
fun LyricsView(
    lyrics: LyricsSnapshot?,
    showTranslation: Boolean,
    showRomanization: Boolean,
    playing: Boolean,
    /** How long the song is, which closes the gap after its last line; null when not known. */
    durationMs: Long?,
    modifier: Modifier = Modifier,
    size: LyricsSize = LyricsSize.Medium,
    align: LyricsAlign = LyricsAlign.Start,
    making: (@Composable () -> Unit)? = null,
    madeBy: String? = null,
) {
    val doc = lyrics?.doc
    if (doc == null || doc.lines.isEmpty()) {
        EmptyState(R.drawable.ic_lyrics, stringResource(R.string.lyrics_none_title), stringResource(R.string.lyrics_none_body), modifier, action = making)
        return
    }
    val graph = LocalGraph.current
    val time = LocalPlaybackTime.current
    val effects = Jf.effects
    val rows = remember(doc, showTranslation, showRomanization) { LyricsLayout.rows(doc, showTranslation, showRomanization) }
    val timeline = lyrics.timeline?.takeIf { !it.isEmpty && doc.timing != Timing.Unsynced }
    val places = remember(rows, timeline, durationMs) { timeline?.let { LyricPlaces.of(rows, it.arrays, durationMs) } }
    // A line that only says when the one before it ends is not shown.
    val shown = remember(rows, places) { if (places == null) rows else rows.filter { places.kinds[it.index] != LyricLineKind.End } }
    val reduce = effects.systemReducesMotion
    val sweeping = timeline != null && playing && !reduce && doc.timing == Timing.Word
    TimeDemandEffect(timeline?.let { TimeDemand.Lyrics(it, sweeping) })

    val cursor: State<LyricCursor> = remember(timeline, time) {
        derivedStateOf { timeline?.cursor(Math.floorDiv(time.positionUs, 1_000L)) ?: LyricCursor.None }
    }
    val place by remember(places, time) {
        derivedStateOf { places?.at(Math.floorDiv(time.positionUs, 1_000L)) ?: LyricPlace.Nowhere }
    }
    // Another song's lyrics start at their own start.
    val listState = key(lyrics.uid) { rememberLazyListState() }
    var cascade by remember { mutableStateOf<Cascade?>(null) }
    val follow = remember(lyrics.uid) { FollowState() }
    // A line that was just chosen is where the song is about to be.
    val target = follow.chosen ?: place.line
    LaunchedEffect(follow, follow.returns) {
        val line = follow.chosen ?: return@LaunchedEffect
        withTimeoutOrNull(LyricsFollow.PAUSE_MS) { snapshotFlow { place.line }.first { it == line } }
        follow.chosen = null
    }
    val held by listState.interactionSource.collectIsDraggedAsState()

    BoxWithConstraints(modifier.fillMaxSize()) {
        val viewport = with(LocalDensity.current) { maxHeight.toPx() }
        val anchor = viewport * Tokens.Lyrics.anchorPosition
        val scale = NowPlayingMotion.lyricsScale(size)
        val fontSize = lyricSize(maxWidth.value) * scale
        // What the lines are set with: another one moves them all, and the current one goes back at once.
        val setting = remember(shown, maxWidth, maxHeight, fontSize, align, LocalDensity.current, Jf.look) { Any() }
        LaunchedEffect(target, setting, follow, follow.scrolls, follow.returns, held) {
            if (places == null || held) return@LaunchedEffect
            follow.awaitFollowing()
            val settled = follow.placedIn === setting
            // The lines' new heights are there after this frame's layout.
            if (!settled) withFrameNanos { }
            follow.placedIn = setting
            // Before the first line the lyrics are at their start.
            val at = target?.let { line -> shown.indexOfFirst { it.index == line } }?.coerceAtLeast(0) ?: 0
            val row = shown.getOrNull(at) ?: return@LaunchedEffect
            scrollToAnchor(listState, row.index, at, anchor, animate = settled && !effects.reduceMotion) { distance ->
                if (distance > 0f) cascade = Cascade((cascade?.serial ?: 0) + 1, distance, at)
            }
        }
        val haptics = LocalHapticFeedback.current
        val play = { row: LyricRow, startMs: Long ->
            haptics.performHapticFeedback(HapticFeedbackType.ContextClick)
            follow.choose(places?.at(startMs)?.line ?: row.index)
            PlayerModel.playFrom(startMs, playing).forEach(graph::send)
        }
        val listLabel = stringResource(R.string.np_lyrics)
        LazyColumn(
            state = listState,
            modifier = Modifier
                .fillMaxSize()
                .fadeEdges(EDGE_FADE)
                .nestedScroll(follow.byHand)
                .semantics { contentDescription = listLabel },
            contentPadding = PaddingValues(
                start = 24.dp - LineRoom.across,
                end = 24.dp - LineRoom.across,
                top = with(LocalDensity.current) { anchor.toDp() } - 24.dp - LineRoom.above,
                bottom = with(LocalDensity.current) { (viewport - anchor).toDp() },
            ),
            verticalArrangement = Arrangement.spacedBy(Tokens.Lyrics.lineGap.dp - LineRoom.above * 2),
        ) {
            if (timeline == null) {
                item(key = "unsynced") {
                    JfText(
                        stringResource(R.string.lyrics_unsynced),
                        style = JfType.caption,
                        color = Jf.colors.ink50,
                        modifier = Modifier.padding(horizontal = LineRoom.across, vertical = LineRoom.above),
                    )
                }
            }
            itemsIndexed(shown, key = { _, row -> row.index }) { at, row ->
                val role = if (timeline == null) LyricLineRole.Active else place.role(row.index)
                LyricLine(
                    row = row,
                    dots = places != null && places.kinds[row.index] == LyricLineKind.Dots,
                    role = role,
                    synced = timeline != null,
                    cursor = cursor.takeIf { role == LyricLineRole.Active && timeline != null && !reduce },
                    fontSize = fontSize,
                    scale = scale,
                    centred = align == LyricsAlign.Center,
                    lag = cascade?.takeIf { at > it.active && !effects.reduceMotion }?.let { it to at },
                    onPlay = row.startMs?.takeIf { timeline != null }?.let { start -> { play(row, start) } },
                )
            }
            // "Made by AI Lyrics · {engine}" under the last line.
            if (madeBy != null) {
                item(key = "made-by") {
                    JfText(
                        stringResource(R.string.lyrics_made_by, madeBy),
                        style = JfType.caption,
                        color = Jf.colors.ink50,
                        modifier = Modifier.padding(horizontal = LineRoom.across, vertical = LineRoom.above),
                    )
                }
            }
            // Below plain lyrics: Time These Lyrics, or the job making them.
            if (making != null && timeline == null) item(key = "making") { Box(Modifier.padding(horizontal = LineRoom.across)) { making() } }
        }
        // Over synced lyrics: the job making new ones, at the foot of the pane.
        if (making != null && timeline != null) {
            Box(Modifier.align(Alignment.BottomCenter).padding(bottom = 8.dp)) { making() }
        }
    }
}

/** The lines fade out over this much of the pane at its top and its bottom, as on the Mac. */
private const val EDGE_FADE = 0.12f

/** The room of a line's press state around its text. It is always there, so touching a line moves nothing. */
private object LineRoom {
    val across = 12.dp
    val above = 4.dp
}

/**
 * Whether the list follows the song ([LyricsFollow]), as state the pane's scrolling hangs on: a
 * scroll by hand pauses it, a chosen line ends the pause.
 */
@Stable
private class FollowState {
    private val follow = LyricsFollow()

    /** Counts the pauses and the choices, which both ask for the current line back in its place. */
    var scrolls by mutableIntStateOf(0)
        private set
    var returns by mutableIntStateOf(0)
        private set

    /** The line just chosen, until the song is there. */
    var chosen by mutableStateOf<Int?>(null)

    /** The setting the lines were last put in place with. */
    var placedIn: Any? = null

    /** Hears every scroll by hand (a finger, a wheel, a fling, the keyboard's focus), and none of the list's own. */
    val byHand = object : NestedScrollConnection {
        override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
            if (consumed.y != 0f) {
                val now = System.currentTimeMillis()
                if (follow.isFollowing(now)) scrolls++
                follow.userScrolled(now)
            }
            return Offset.Zero
        }
    }

    /** The person chose [line]: the list goes there at once. */
    fun choose(line: Int) {
        follow.reset()
        chosen = line
        returns++
    }

    /** Waits until the pause after a scroll by hand is over. */
    suspend fun awaitFollowing() {
        while (true) {
            val wait = follow.resumesInMs(System.currentTimeMillis())
            if (wait <= 0) return
            delay(wait)
        }
    }
}

/** Lyric size: fluid from 28 to 40 sp with the view's width (Tokens.Lyrics.lineFluid, Luminous). */
private fun lyricSize(widthDp: Float): androidx.compose.ui.unit.TextUnit {
    val fluid = Tokens.Lyrics.lineFluid
    return Luminous.lyricLineSp(widthDp, fluid.min, fluid.max).sp
}

/** A line change's scroll: lines below the list's item [active] follow [distance] (px) one after another (the cascade). */
private data class Cascade(val serial: Int, val distance: Float, val active: Int)

/**
 * Puts line [line], the list's item [at], with its centre at [anchorPx] of the view, in 380 ms
 * (Fluid) or at once; [onAnimate] hears the distance of an animated scroll just before it starts.
 */
private suspend fun scrollToAnchor(state: LazyListState, line: Int, at: Int, anchorPx: Float, animate: Boolean, onAnimate: (Float) -> Unit) {
    // Item offsets count from the end of the top content padding; viewportStartOffset is minus
    // that padding, so this is the item's centre in the view's own coordinates.
    fun delta(): Float? {
        val info = state.layoutInfo
        return info.visibleItemsInfo.firstOrNull { it.key == line }?.let { it.offset - info.viewportStartOffset + it.size / 2f - anchorPx }
    }
    var d = delta()
    if (d == null) {
        state.scrollToItem(at)
        d = delta() ?: return
        state.scrollBy(d)
        return
    }
    if (kotlin.math.abs(d) < 1f) return
    if (animate) {
        onAnimate(d)
        state.animateScrollBy(d, tween(Tokens.Motion.dur3Ms, easing = JfMotion.Fluid))
    } else {
        state.scrollBy(d)
    }
}

/**
 * One lyric line, with its background vocals, translation and romanization under it, on the side
 * the line starts from: its ink from its [role], drawn lower by the cascade's lag while the list
 * scrolls ([lag]: the change and this line's place in the list). [dots] is an instrumental. [onPlay] plays
 * from it: the whole line is what a tap takes, shown by a soft rounded fill; a line without a time
 * does nothing.
 */
@Composable
private fun LyricLine(
    row: LyricRow,
    dots: Boolean,
    role: LyricLineRole,
    synced: Boolean,
    cursor: State<LyricCursor>?,
    fontSize: androidx.compose.ui.unit.TextUnit,
    scale: Float,
    centred: Boolean,
    lag: Pair<Cascade, Int>?,
    onPlay: (() -> Unit)?,
) {
    val colors = Jf.colors
    val active = role == LyricLineRole.Active
    val dir = when (row.direction) {
        TextDir.Ltr -> TextDirection.Ltr
        TextDir.Rtl -> TextDirection.Rtl
        TextDir.Auto -> TextDirection.Content
    }
    val rtl = row.direction == TextDir.Rtl || row.direction == TextDir.Auto && LocalLayoutDirection.current == LayoutDirection.Rtl
    val textAlign = when {
        centred -> TextAlign.Center
        rtl -> TextAlign.Right
        else -> TextAlign.Left
    }
    // The look's weight, face and highlight (ADR-0020); Luminous's while not customized. Lines
    // stay crisp (ADR-0038): no glow, no blur, every line at the same size.
    val look = Jf.look
    val sung = sungInk()
    val style = JfType.lyricLine(fontSize, row.cjk).copy(
        textDirection = dir,
        textAlign = textAlign,
        fontWeight = FontWeight(look.lyricsWeight(Tokens.Lyrics.line.weight)),
        fontFamily = look.fontFamily(),
    )
    val inactive = if (role == LyricLineRole.Sung) colors.ink30 else colors.ink50
    val offset = remember { Animatable(0f) }
    LaunchedEffect(lag?.first?.serial) {
        val (change, index) = lag ?: return@LaunchedEffect
        val delayMs = NowPlayingMotion.cascadeDelayMs(index, change.active)
        val total = Tokens.Motion.dur3Ms + delayMs
        val frames = NowPlayingMotion.cascadeLag(change.distance, delayMs, Tokens.Motion.dur3Ms, JfMotion.Fluid::transform)
        offset.snapTo(0f)
        offset.animateTo(
            0f,
            keyframes {
                durationMillis = total
                frames.forEach { f -> f.offset at (f.progress * total).toInt() }
            },
        )
    }
    val whole = Modifier.fillMaxWidth()
    Column(
        whole
            .graphicsLayer { translationY = offset.value }
            .then(if (onPlay != null) Modifier.playsFromHere(onPlay) else Modifier)
            .semantics { if (synced) selected = active }
            .padding(horizontal = LineRoom.across, vertical = LineRoom.above),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        when {
            dots -> {
                val instrumental = stringResource(R.string.group_instrumental)
                BasicText(
                    LYRIC_DOTS,
                    whole.clearAndSetSemantics { contentDescription = instrumental },
                    style = style.copy(color = if (active) colors.ink70 else inactive),
                )
            }
            // A line of background vocals alone has no words of its own.
            row.text.isEmpty() && row.background != null -> Unit
            else -> LyricText(
                row,
                style,
                ink = when {
                    !synced -> colors.ink90
                    !active -> inactive
                    cursor != null && row.wordRanges.isNotEmpty() -> colors.ink70
                    else -> sung
                },
                lit = sung,
                sweep = cursor?.let { { LyricsLayout.sweep(row, it.value, reduceMotion = false) } },
                modifier = whole,
            )
        }
        val aux = if (active) colors.ink70 else inactive
        val translation = JfType.lyricTranslation.let { it.copy(fontSize = it.fontSize * scale, color = aux, textDirection = TextDirection.Content, textAlign = textAlign) }
        val romanization = JfType.lyricRomanization.let { it.copy(fontSize = it.fontSize * scale, color = aux, textAlign = textAlign) }
        row.background?.let { BasicText(it, whole, style = romanization.copy(textDirection = dir)) }
        row.translation?.let { BasicText(it, whole, style = translation) }
        row.romanization?.let { BasicText(it, whole, style = romanization) }
    }
}

/**
 * Makes a lyric line play from its start: TalkBack names the action, a soft fill rounds the line
 * while a finger is down, a lighter one and a hand under a mouse, a ring around it for the
 * keyboard.
 */
@Composable
private fun Modifier.playsFromHere(onPlay: () -> Unit): Modifier {
    val interaction = remember { MutableInteractionSource() }
    val shape = rounded(Tokens.Radius.rMd.dp)
    return pointerHoverIcon(PointerIcon.Hand)
        .focusRing(interaction, shape)
        .clickable(
            interaction,
            indication = rememberSoftFill(shape),
            onClickLabel = stringResource(R.string.a11y_play_from_line),
            role = Role.Button,
            onClick = onPlay,
        )
}
