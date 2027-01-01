package org.jellyfesh.android.ui.player

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.MutatePriority
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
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
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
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
import androidx.compose.ui.layout.layout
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
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.EmptyState
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.motion.Glide
import org.jellyfesh.android.ui.motion.LEAD_MS
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfColors
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.fadeEdges
import org.jellyfesh.android.ui.theme.focusRing
import org.jellyfesh.android.ui.theme.lyricsFamily
import org.jellyfesh.android.ui.theme.rememberSoftFill
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.android.ui.theme.sungInk
import org.jellyfesh.android.ui.time.LocalPlaybackTime
import org.jellyfesh.android.ui.time.TimeDemandEffect
import org.jellyfesh.logic.core.LyricsAlign
import org.jellyfesh.logic.core.LyricsSnapshot
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.core.Timing
import org.jellyfesh.logic.lyrics.LineGlide
import org.jellyfesh.logic.lyrics.LyricRow
import org.jellyfesh.logic.lyrics.LyricStand
import org.jellyfesh.logic.lyrics.LyricsFollow
import org.jellyfesh.logic.lyrics.LyricsLayout
import org.jellyfesh.logic.lyrics.WordEffects
import org.jellyfesh.logic.lyrics.WordLight
import org.jellyfesh.logic.lyrics.WordMotion
import org.jellyfesh.logic.lyrics.WordsNow
import org.jellyfesh.logic.motion.Moves
import org.jellyfesh.logic.motion.Pace
import org.jellyfesh.logic.player.LyricLineRole
import org.jellyfesh.logic.player.PlayerModel
import org.jellyfesh.logic.theme.Luminous
import org.jellyfesh.logic.time.LyricCursor
import org.jellyfesh.logic.time.LyricLineKind
import org.jellyfesh.logic.time.LyricTimelineLookup
import org.jellyfesh.logic.time.TimeDemand
import org.jellyfesh.tokens.Tokens

/**
 * The lyrics of the track playing (docs/lyrics-model.md, "Display behaviour"; Luminous in
 * v0.0.6): bold lines up to 40 sp (lyrics.line, scaled for phones as its fluid range allows), the
 * current line in ink-90, lines still to come in lyrics.ink-inactive (ink-50) and sung ones in
 * ink-30, every line at the same size and crisp (no glow, no blur: ADR-0038). The current line sits
 * at 38 % of the view, a tall one clear of its fading top ([LyricsLayout.lineTopPx]); the lines fade
 * towards the pane's top and bottom. Lyrics Size, the alignment and everything else of the lyrics'
 * menu apply live.
 *
 * Word by Word (ADR-0059, [WordEffects]): the words light as they are sung, rise as they begin, and
 * a long note swells letter by letter. Lines without times for their words light whole.
 *
 * The lines glide to the next one ([LineGlide]): the list is at its new place at once, and each line
 * is drawn where it was and follows, one after another, so no line is laid out for it. For that the
 * list reaches past the pane above and below, where nothing of it shows: a line on its way out of
 * sight is still there to be drawn.
 *
 * With Gradual Change (ADR-0051) a line's colours change slowly as it becomes the current one and as
 * it stops ([InkTurn]), a word fills with a soft edge, and the lines fade over more of the pane;
 * without it all three are quick and sharp.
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
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun LyricsView(
    lyrics: LyricsSnapshot?,
    settings: Settings,
    playing: Boolean,
    modifier: Modifier = Modifier,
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
    val moves = Jf.effects.moves
    val rows = remember(doc, settings.showTranslation, settings.showRomanization) { LyricsLayout.rows(doc, settings.showTranslation, settings.showRomanization) }
    val timeline = lyrics.timeline?.takeIf { !it.isEmpty && doc.timing != Timing.Unsynced }
    val shown = remember(rows, timeline) { LyricsLayout.shown(rows, timeline) }
    val words = WordEffects.of(settings, Jf.effects.movement)
    val sweeping = playing && doc.timing == Timing.Word && words.light == WordLight.Fill
    TimeDemandEffect(timeline?.let { TimeDemand.Lyrics(it, sweeping, words.rises) })

    val cursor: State<LyricCursor> = remember(timeline, time) {
        derivedStateOf { timeline?.cursor(Math.floorDiv(time.positionUs, 1_000L)) ?: LyricCursor.None }
    }
    val stand by remember(timeline, time) {
        derivedStateOf { timeline?.let { LyricsLayout.stand(it, Math.floorDiv(time.positionUs, 1_000L)) } ?: LyricStand.None }
    }
    // Before the first line the lyrics are at their start.
    fun place(line: Int?): Int = line?.let { shown.indexOfFirst { row -> row.index == it } }?.coerceAtLeast(0) ?: 0
    // Another song's lyrics start where that song is.
    val listState = remember(lyrics.uid) { LazyListState(Snapshot.withoutReadObservation { place(stand.place.line) }) }
    val scope = rememberCoroutineScope()
    val lines = remember(lyrics.uid) { LinesOnTheWay(scope) }
    val follow = remember(lyrics.uid) { FollowState() }
    // A line that was just chosen is where the song is about to be.
    val target = follow.chosen ?: stand.place.line
    LaunchedEffect(follow, follow.returns) {
        val line = follow.chosen ?: return@LaunchedEffect
        withTimeoutOrNull(LyricsFollow.PAUSE_MS) { snapshotFlow { stand.place.line }.first { it == line } }
        follow.chosen = null
    }
    val held by listState.interactionSource.collectIsDraggedAsState()
    val gradual = settings.lyricsGradual

    BoxWithConstraints(modifier.fillMaxSize()) {
        val viewport = constraints.maxHeight.toFloat()
        val anchor = viewport * Tokens.Lyrics.anchorPosition
        val fontSize = lyricSize(maxWidth.value) * settings.lyricsScale
        val fade = if (gradual) Tokens.Lyrics.fadeGradual else Tokens.Lyrics.fade
        // Past the pane as far as a line can come from, or go to: from the lower edge to the anchor, and from the upper one.
        val reach = Reach(above = (viewport - anchor).toInt(), below = anchor.toInt())
        // What the lines are set with: another one moves them all, and the current one goes back at once.
        val setting = remember(shown, maxWidth, maxHeight, fontSize, settings.lyricsAlign, fade, LocalDensity.current, Jf.look) { Any() }
        val wanted = { height: Int -> LyricsLayout.lineTopPx(viewport, height.toFloat(), Tokens.Lyrics.anchorPosition, fade) + reach.above }
        LaunchedEffect(target, setting, follow, follow.scrolls, follow.returns, held) {
            if (timeline == null || held) return@LaunchedEffect
            follow.awaitFollowing()
            val settled = follow.placedIn === setting
            // The lines' new heights are there after this frame's layout.
            if (!settled) withFrameNanos { }
            follow.placedIn = setting
            val at = place(target)
            val row = shown.getOrNull(at) ?: return@LaunchedEffect
            // To a line just chosen it goes whatever else moves the list, but for the person's own hand.
            val priority = if (follow.goes) MutatePriority.UserInput else MutatePriority.Default
            try {
                val way = scrollToLine(listState, row.index, at, wanted, priority)
                if (way != null && settled) lines.go(way, at, moves)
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
        // Set anew, the current line is in its place in the same frame, before the list itself has gone there.
        val line = shown.getOrNull(place(target))?.index.takeIf { timeline != null && follow.isFollowing() }
        val settling = { if (line == null || follow.placedIn === setting) 0f else wayTo(listState, line, wanted) ?: 0f }
        Box(Modifier.fillMaxSize().fadeEdges(fade)) {
            CompositionLocalProvider(LocalBringIntoViewSpec provides reach) {
                LazyColumn(
                    state = listState,
                    modifier = Modifier
                        .reaches(reach, settling)
                        .nestedScroll(follow.byHand)
                        .semantics { contentDescription = listLabel },
                    contentPadding = with(LocalDensity.current) {
                        PaddingValues(
                            start = 24.dp - LineRoom.across,
                            end = 24.dp - LineRoom.across,
                            top = (anchor + reach.above).toDp() - 24.dp - LineRoom.above,
                            bottom = (viewport - anchor + reach.below).toDp(),
                        )
                    },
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
                    itemsIndexed(shown, key = { _, row -> row.index }, contentType = { _, _ -> "line" }) { at, row ->
                        val role = if (timeline == null) LyricLineRole.Active else stand.role(row.index)
                        LyricLine(
                            row = row,
                            timeline = timeline,
                            role = role,
                            cursor = cursor.takeIf { role == LyricLineRole.Active && timeline != null && words.light != WordLight.Line },
                            words = words,
                            fontSize = fontSize,
                            scale = settings.lyricsScale,
                            centred = settings.lyricsAlign == LyricsAlign.Center,
                            gradual = gradual,
                            lower = { lines.offset(at) },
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
            }
        }
        // Over synced lyrics: the job making new ones, at the foot of the pane.
        if (making != null && timeline != null) {
            Box(Modifier.align(Alignment.BottomCenter).padding(bottom = 8.dp)) { making() }
        }
    }
}

/**
 * How far the list reaches past the pane, in px, which is all of it that is seen. A line the keyboard comes to is brought
 * into the pane, not only into the list.
 */
@OptIn(ExperimentalFoundationApi::class)
private data class Reach(val above: Int, val below: Int) : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float {
        val top = offset - above
        val bottom = offset + size - (containerSize - below)
        return when {
            top >= 0 && bottom <= 0 || top < 0 && bottom > 0 -> 0f
            abs(top) < abs(bottom) -> top
            else -> bottom
        }
    }
}

/** As high as the pane and [reach], with the pane's part of it in the pane, and [higher] up. */
private fun Modifier.reaches(reach: Reach, higher: () -> Float): Modifier = layout { list, constraints ->
    val height = constraints.maxHeight
    val placeable = list.measure(constraints.copy(minHeight = height + reach.above + reach.below, maxHeight = height + reach.above + reach.below))
    layout(placeable.width, height) { placeable.place(0, -reach.above - higher().roundToInt()) }
}

/** The lines on their way to their places ([LineGlide]), in step with the frames. */
@Stable
private class LinesOnTheWay(private val scope: CoroutineScope) {
    private val glide = LineGlide()
    private var nowNs by mutableLongStateOf(0L)
    private var steps by mutableIntStateOf(0)
    private var job: Job? = null

    /** The list went [way] px further down, to its line [line]. */
    fun go(way: Float, line: Int, moves: Moves) {
        glide.go(way, line, moves, nowNs)
        steps++
        if (job?.isActive == true) return
        job = scope.launch {
            var last = 0L
            while (glide.goesOn(nowNs)) {
                withFrameNanos { frame ->
                    nowNs += if (last == 0L) LEAD_MS * 1_000_000L else frame - last
                    last = frame
                }
            }
        }
    }

    /** How much further down than its place line [line] of the list is drawn. */
    fun offset(line: Int): Float {
        // Another step is another place, also where the time is the same.
        steps
        return glide.offset(line, nowNs)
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
    var placedIn by mutableStateOf<Any?>(null)

    /** The list goes with the song now. */
    fun isFollowing(): Boolean = follow.isFollowing(System.currentTimeMillis())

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

/** How far [state] has to go for line [line] to be [wanted] px down, which hangs on its height; null where it has no such line now. */
private fun wayTo(state: LazyListState, line: Int, wanted: (Int) -> Float): Float? {
    // Item offsets count from the end of the top content padding; viewportStartOffset is minus
    // that padding, so this is the item's top in the list's own coordinates.
    val info = state.layoutInfo
    return info.visibleItemsInfo.firstOrNull { it.key == line }?.let { it.offset - info.viewportStartOffset - wanted(it.size) }
}

/**
 * Puts line [line], the list's item [at], with its top where [wanted] says for its height, at once. What
 * comes back is how far the list went, or null where it came from out of sight and no line has a way to go.
 */
private suspend fun scrollToLine(state: LazyListState, line: Int, at: Int, wanted: (Int) -> Float, priority: MutatePriority): Float? {
    val way = wayTo(state, line, wanted)
    if (way == null) {
        state.scrollToItem(at)
        state.scrollBy(wayTo(state, line, wanted) ?: return null)
        return null
    }
    // A chosen line holds the list there too, against a scroll that has begun.
    if (abs(way) < 1f && priority == MutatePriority.Default) return null
    var gone = 0f
    state.scroll(priority) { gone = scrollBy(way) }
    return gone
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
 * which the theme may still change), and with them how much of their height its words have
 * ([height]): they come down as the line stops being the current one. Both are read while drawing, so
 * a change draws the line again and composes nothing.
 */
@Stable
private class InkTurn(val state: LineState, private val from: LineInk?, to: LineInk, private val fromHeight: Float) {
    var to by mutableStateOf(to)
    private val share = Glide(if (from == null) 1f else 0f)
    private val toHeight = if (state.role == LyricLineRole.Active) 1f else 0f

    val rest: Color get() = now { it.rest }
    val lit: Color get() = now { it.lit }
    val under: Color get() = now { it.under }
    val height: Float get() = if (from == null) toHeight else fromHeight + (toHeight - fromHeight) * share.value

    private inline fun now(ink: (LineInk) -> Color): Color = if (from == null) ink(to) else lerp(ink(from), ink(to), share.value)

    fun now(): LineInk = LineInk(rest, lit, under)

    fun run(scope: CoroutineScope, pace: Pace) {
        if (from != null) share.go(scope, 1f, pace)
    }
}

/**
 * The colours of a line that is in [state], where [to] are the ones of that state. Another state starts from
 * the colours that show, in the same frame, and takes [pace]; the pointer alone changes them as fast
 * as the fill it brings. [begun] says whether the line was going on before it was the current one: what
 * of it is up then comes up with the colours.
 */
@Composable
private fun rememberInkTurn(state: LineState, to: LineInk, pace: Pace, begun: () -> Boolean): InkTurn {
    val last = remember { Ref<InkTurn>() }
    val before = last.value
    val tint = Jf.effects.moves.tint
    val turn = remember(state) {
        Snapshot.withoutReadObservation {
            val height = if (before == null || state.role == LyricLineRole.Active && before.state.role != LyricLineRole.Active && !begun()) 1f else before.height
            InkTurn(state, before?.now().takeIf { pace != Pace.Now }, to, height)
        }
    }
    turn.to = to
    last.value = turn
    LaunchedEffect(turn) { turn.run(this, if (before?.state == state.copy(pointed = !state.pointed)) tint else pace) }
    return turn
}

/** How the words of a line stood when it was the current one last: they keep that while its colours leave it. */
private class StoodWords {
    var at = WordsNow.None
}

/**
 * One lyric line of [timeline], with its background vocals, translation and romanization under it, on the side
 * the line starts from: its ink from its [role], drawn so much [lower] than its place while the lines
 * glide. With a [cursor] it is the one being sung, and its words do what [words] says. [onPlay] plays
 * from it: the whole line is what a tap takes, shown by a soft rounded fill; a line without a time
 * does nothing.
 */
@Composable
private fun LyricLine(
    row: LyricRow,
    timeline: LyricTimelineLookup?,
    role: LyricLineRole,
    cursor: State<LyricCursor>?,
    words: WordEffects,
    fontSize: androidx.compose.ui.unit.TextUnit,
    scale: Float,
    centred: Boolean,
    gradual: Boolean,
    lower: () -> Float,
    onPlay: (() -> Unit)?,
) {
    val synced = timeline != null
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
    // The lyrics' own weight, face and highlight (ADR-0059), or the look's. Lines
    // stay crisp (ADR-0038): no glow, no blur, every line at the same size.
    val look = Jf.look
    val sung = sungInk()
    val style = JfType.lyricLine(fontSize, row.cjk).copy(
        textDirection = dir,
        textAlign = textAlign,
        fontWeight = FontWeight(look.lyricsWeight),
        fontFamily = look.lyricsFamily(),
    )
    val interaction = remember { MutableInteractionSource() }
    val pointed by interaction.collectIsHoveredAsState()
    val time = LocalPlaybackTime.current
    val motion = remember(timeline, row.index, words) { timeline?.let { WordMotion(it.arrays, row.index, words) } }
    val state = LineState(synced, role, fills = cursor != null && row.wordRanges.isNotEmpty(), pointed)
    val ink = rememberInkTurn(state, lineInk(state, Jf.colors, sung), Jf.effects.moves.line(gradual)) { motion?.begun(time.positionUs / 1_000f) == true }
    val stood = remember { StoodWords() }
    val whole = Modifier.fillMaxWidth()
    Column(
        whole
            .graphicsLayer { translationY = lower() }
            .then(if (onPlay != null) Modifier.playsFromHere(interaction, onPlay) else Modifier)
            .semantics { if (synced) selected = active }
            .padding(horizontal = LineRoom.across, vertical = LineRoom.above),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        when {
            timeline != null && timeline.arrays.kind(row.index) == LyricLineKind.Dots -> {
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
                words = {
                    if (cursor != null) stood.at = WordsNow(LyricsLayout.sweep(row, cursor.value, words.light), motion, time.positionUs / 1_000f)
                    stood.at.run { WordsNow(sweep, this.motion, tMs, ink.height) }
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
