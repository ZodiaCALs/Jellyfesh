package org.jellyfesh.android.ui.player

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.tween
import androidx.compose.foundation.MutatePriority
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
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
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.node.Ref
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
import org.jellyfesh.android.ui.theme.JfColors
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
import org.jellyfesh.logic.lyrics.LyricRow
import org.jellyfesh.logic.lyrics.LyricStand
import org.jellyfesh.logic.lyrics.LyricsFollow
import org.jellyfesh.logic.lyrics.LyricsLayout
import org.jellyfesh.logic.lyrics.Sweep
import org.jellyfesh.logic.player.LyricLineRole
import org.jellyfesh.logic.player.NowPlayingMotion
import org.jellyfesh.logic.player.PlayerModel
import org.jellyfesh.logic.theme.Luminous
import org.jellyfesh.logic.time.LyricCursor
import org.jellyfesh.logic.time.LyricLineKind
import org.jellyfesh.logic.time.TimeDemand
import org.jellyfesh.tokens.Tokens

/**
 * The lyrics of the track playing (docs/lyrics-model.md, "Display behaviour"; Luminous in
 * v0.0.6): bold lines up to 40 sp (lyrics.line, scaled for phones as its fluid range allows), the
 * current line in ink-90, lines still to come in lyrics.ink-inactive (ink-50) and sung ones in
 * ink-30, every line at the same size and crisp (no glow, no blur: ADR-0038), the karaoke sweep
 * filling words linearly as they are sung. The current line sits at 38 % of the view, a tall one
 * clear of its fading top ([LyricsLayout.lineTopPx]), and moves there in 380 ms (Fluid), each
 * following line starting 40 ms after the one above so they settle in a cascade; the lines fade
 * towards the pane's top and bottom. The Lyrics size and alignment
 * settings apply live. Under reduced motion there is no sweep, no cascade and no scrolling
 * animation: the current line lights whole and the view jumps.
 *
 * With [gradual] (Settings › Appearance › Lyrics › Gradual Change, ADR-0051) a line's colours
 * change slowly as it becomes the current one and as it stops ([InkTurn]), a word fills with a
 * soft edge, and the lines fade over more of the pane; without it all three are quick and sharp.
 *
 * A line keeps its layout while it is sung, as every line is drawn from one text ([LyricText]);
 * between two lines the one just sung stays the current one, and dims only in a long pause, by the
 * core's rule ([org.jellyfesh.logic.time.LyricTimelineLookup.place], ADR-0051).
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
    modifier: Modifier = Modifier,
    size: LyricsSize = LyricsSize.Medium,
    align: LyricsAlign = LyricsAlign.Start,
    gradual: Boolean = true,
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
    val shown = remember(rows, timeline) { LyricsLayout.shown(rows, timeline) }
    val reduce = effects.systemReducesMotion
    val sweeping = timeline != null && playing && !reduce && doc.timing == Timing.Word
    TimeDemandEffect(timeline?.let { TimeDemand.Lyrics(it, sweeping) })

    val cursor: State<LyricCursor> = remember(timeline, time) {
        derivedStateOf { timeline?.cursor(Math.floorDiv(time.positionUs, 1_000L)) ?: LyricCursor.None }
    }
    val stand by remember(timeline, time) {
        derivedStateOf { timeline?.let { LyricsLayout.stand(it, Math.floorDiv(time.positionUs, 1_000L)) } ?: LyricStand.None }
    }
    // Another song's lyrics start at their own start.
    val listState = key(lyrics.uid) { rememberLazyListState() }
    var cascade by remember { mutableStateOf<Cascade?>(null) }
    val follow = remember(lyrics.uid) { FollowState() }
    // A line that was just chosen is where the song is about to be.
    val target = follow.chosen ?: stand.place.line
    LaunchedEffect(follow, follow.returns) {
        val line = follow.chosen ?: return@LaunchedEffect
        withTimeoutOrNull(LyricsFollow.PAUSE_MS) { snapshotFlow { stand.place.line }.first { it == line } }
        follow.chosen = null
    }
    val held by listState.interactionSource.collectIsDraggedAsState()

    BoxWithConstraints(modifier.fillMaxSize()) {
        val viewport = with(LocalDensity.current) { maxHeight.toPx() }
        val anchor = viewport * Tokens.Lyrics.anchorPosition
        val scale = NowPlayingMotion.lyricsScale(size)
        val fontSize = lyricSize(maxWidth.value) * scale
        val fade = if (gradual) Tokens.Lyrics.fadeGradual else Tokens.Lyrics.fade
        // What the lines are set with: another one moves them all, and the current one goes back at once.
        val setting = remember(shown, maxWidth, maxHeight, fontSize, align, fade, LocalDensity.current, Jf.look) { Any() }
        LaunchedEffect(target, setting, follow, follow.scrolls, follow.returns, held) {
            if (timeline == null || held) return@LaunchedEffect
            follow.awaitFollowing()
            val settled = follow.placedIn === setting
            // The lines' new heights are there after this frame's layout.
            if (!settled) withFrameNanos { }
            follow.placedIn = setting
            // Before the first line the lyrics are at their start.
            val at = target?.let { line -> shown.indexOfFirst { it.index == line } }?.coerceAtLeast(0) ?: 0
            val row = shown.getOrNull(at) ?: return@LaunchedEffect
            val top = { height: Int -> LyricsLayout.lineTopPx(viewport, height.toFloat(), Tokens.Lyrics.anchorPosition, fade) }
            // To a line just chosen it goes whatever else moves the list, but for the person's own hand.
            val priority = if (follow.goes) MutatePriority.UserInput else MutatePriority.Default
            try {
                scrollToLine(listState, row.index, at, top, animate = settled && !effects.reduceMotion, priority) { distance ->
                    if (distance > 0f) cascade = Cascade((cascade?.serial ?: 0) + 1, distance, at)
                }
            } finally {
                follow.goes = false
            }
        }
        val haptics = LocalHapticFeedback.current
        val play = { row: LyricRow, startMs: Long ->
            haptics.performHapticFeedback(HapticFeedbackType.ContextClick)
            follow.choose(timeline?.place(startMs)?.line ?: row.index)
            PlayerModel.playFrom(startMs, playing).forEach(graph::send)
        }
        val listLabel = stringResource(R.string.np_lyrics)
        LazyColumn(
            state = listState,
            modifier = Modifier
                .fillMaxSize()
                .fadeEdges(fade)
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
                val role = if (timeline == null) LyricLineRole.Active else stand.role(row.index)
                LyricLine(
                    row = row,
                    dots = timeline != null && timeline.arrays.kind(row.index) == LyricLineKind.Dots,
                    role = role,
                    synced = timeline != null,
                    cursor = cursor.takeIf { role == LyricLineRole.Active && timeline != null && !reduce },
                    fontSize = fontSize,
                    scale = scale,
                    centred = align == LyricsAlign.Center,
                    gradual = gradual,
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

    /**
     * The list is on its way to the line just chosen. A click gives that line the keyboard's focus, which
     * brings all of it into view: no scroll by hand, though it is heard as one.
     */
    var goes = false

    /** The setting the lines were last put in place with. */
    var placedIn: Any? = null

    /** Hears every scroll by hand (a finger, a wheel, a fling, the keyboard's focus), and none of the list's own. */
    val byHand = object : NestedScrollConnection {
        override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
            if (consumed.y != 0f && !goes) {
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
        goes = true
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
 * Puts line [line], the list's item [at], with its top where [top] says for its height, in 380 ms
 * (Fluid) or at once; [onAnimate] hears the distance of an animated scroll just before it starts.
 */
private suspend fun scrollToLine(state: LazyListState, line: Int, at: Int, top: (Int) -> Float, animate: Boolean, priority: MutatePriority, onAnimate: (Float) -> Unit) {
    // Item offsets count from the end of the top content padding; viewportStartOffset is minus
    // that padding, so this is the item's top in the view's own coordinates.
    fun delta(): Float? {
        val info = state.layoutInfo
        return info.visibleItemsInfo.firstOrNull { it.key == line }?.let { it.offset - info.viewportStartOffset - top(it.size) }
    }
    var d = delta()
    if (d == null) {
        state.scrollToItem(at)
        d = delta() ?: return
        state.scrollBy(d)
        return
    }
    // A chosen line holds the list there too, against a scroll that has begun.
    if (kotlin.math.abs(d) < 1f && priority == MutatePriority.Default) return
    if (animate) {
        onAnimate(d)
        state.scroll(priority) {
            var gone = 0f
            animate(0f, d, animationSpec = tween(Tokens.Motion.dur3Ms, easing = JfMotion.Fluid)) { value, _ -> gone += scrollBy(value - gone) }
        }
    } else {
        state.scrollBy(d)
    }
}

/** What decides a line's colours: its part in the song, whether its words fill one by one, and whether the pointer is on it. */
private data class LineState(val synced: Boolean, val role: LyricLineRole, val fills: Boolean, val pointed: Boolean)

/** What a lyric line is drawn in: its words still to come, those sung, and the lines under it. */
private data class LineInk(val rest: Color, val lit: Color, val under: Color) {
    constructor(all: Color) : this(all, all, all)
}

/** The colours of a line in [state]: pointed at, a line that is not the current one brightens a step. */
private fun lineInk(state: LineState, colors: JfColors, sung: Color): LineInk = when {
    !state.synced -> LineInk(colors.ink90, colors.ink90, colors.ink70)
    state.role == LyricLineRole.Active -> LineInk(if (state.fills) colors.ink70 else sung, sung, colors.ink70)
    state.role == LyricLineRole.Sung -> LineInk(if (state.pointed) colors.ink50 else colors.ink30)
    else -> LineInk(if (state.pointed) colors.ink70 else colors.ink50)
}

/**
 * A line's colours on their way: from those it showed when its [state] became another to its own ([to],
 * which the theme may still change). They are read while drawing, so a change draws the line again and
 * composes nothing.
 */
@Stable
private class InkTurn(val state: LineState, private val from: LineInk?, to: LineInk) {
    var to by mutableStateOf(to)
    private val share = Animatable(if (from == null) 1f else 0f)

    val rest: Color get() = now { it.rest }
    val lit: Color get() = now { it.lit }
    val under: Color get() = now { it.under }

    private inline fun now(ink: (LineInk) -> Color): Color = if (from == null) ink(to) else lerp(ink(from), ink(to), share.value)

    fun now(): LineInk = LineInk(rest, lit, under)

    suspend fun run(ms: Int) {
        if (from != null) share.animateTo(1f, tween(ms, easing = JfMotion.Fluid))
    }
}

/**
 * The colours of a line that is in [state], where [to] are the ones of that state. Another state starts from
 * the colours that show, in the same frame, and takes [changeMs]; the pointer alone changes them as fast
 * as the fill it brings.
 */
@Composable
private fun rememberInkTurn(state: LineState, to: LineInk, changeMs: Int): InkTurn {
    val last = remember { Ref<InkTurn>() }
    val before = last.value
    val turn = remember(state) { InkTurn(state, before?.let { Snapshot.withoutReadObservation { it.now() } }, to) }
    turn.to = to
    last.value = turn
    LaunchedEffect(turn) { turn.run(if (before?.state == state.copy(pointed = !state.pointed)) Tokens.Motion.dur1Ms else changeMs) }
    return turn
}

/** How much of a line was sung when it was drawn last: it keeps that while its colours leave it. */
private class LastSweep {
    var at = Sweep.NoneSung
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
    gradual: Boolean,
    lag: Pair<Cascade, Int>?,
    onPlay: (() -> Unit)?,
) {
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
    val interaction = remember { MutableInteractionSource() }
    val pointed by interaction.collectIsHoveredAsState()
    val state = LineState(synced, role, fills = cursor != null && row.wordRanges.isNotEmpty(), pointed)
    val ink = rememberInkTurn(
        state,
        lineInk(state, Jf.colors, sung),
        changeMs = when {
            Jf.effects.reduceMotion -> Tokens.Motion.dur1Ms
            gradual -> Tokens.Lyrics.changeGradualMs
            else -> Tokens.Motion.dur2Ms
        },
    )
    val left = remember { LastSweep() }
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
            .then(if (onPlay != null) Modifier.playsFromHere(interaction, onPlay) else Modifier)
            .semantics { if (synced) selected = active }
            .padding(horizontal = LineRoom.across, vertical = LineRoom.above),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        when {
            dots -> {
                val instrumental = stringResource(R.string.group_instrumental)
                BasicText(LYRIC_DOTS, whole.clearAndSetSemantics { contentDescription = instrumental }, style = style, color = { ink.under })
            }
            // A line of background vocals alone has no words of its own.
            row.text.isEmpty() && row.background != null -> Unit
            else -> LyricText(
                row,
                style,
                ink = { ink.rest },
                lit = { ink.lit },
                sweep = {
                    if (cursor != null) left.at = LyricsLayout.sweep(row, cursor.value, reduceMotion = false)
                    left.at
                },
                modifier = whole,
                softEdge = gradual,
            )
        }
        val translation = JfType.lyricTranslation.let { it.copy(fontSize = it.fontSize * scale, textDirection = TextDirection.Content, textAlign = textAlign) }
        val romanization = JfType.lyricRomanization.let { it.copy(fontSize = it.fontSize * scale, textAlign = textAlign) }
        row.background?.let { BasicText(it, whole, style = romanization.copy(textDirection = dir), color = { ink.under }) }
        row.translation?.let { BasicText(it, whole, style = translation, color = { ink.under }) }
        row.romanization?.let { BasicText(it, whole, style = romanization, color = { ink.under }) }
    }
}

/**
 * Makes a lyric line play from its start: TalkBack names the action, a soft fill rounds the line
 * while a finger is down, a lighter one and a hand under a mouse, a ring around it for the
 * keyboard.
 */
@Composable
private fun Modifier.playsFromHere(interaction: MutableInteractionSource, onPlay: () -> Unit): Modifier {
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
