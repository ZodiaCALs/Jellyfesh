package org.jellyfesh.android.ui.components

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.signals.describeFailure
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.logic.core.RefreshPage
import org.jellyfesh.logic.library.Pull
import org.jellyfesh.logic.library.Refresh
import org.jellyfesh.logic.library.RefreshState

/** How far a list is pulled past its top before letting go refreshes it. */
private val PULL_THRESHOLD = 72.dp

/**
 * Pull to refresh (ADR-0044): a page's list pulled down past its top shows a ring that fills as it
 * is pulled; let go past the threshold and [onRefresh] runs, the ring turning while [refreshing].
 * Foundation only (the app has no Material); the pull's arithmetic is the logic module's [Pull].
 */
@Composable
fun PullToRefresh(
    refreshing: Boolean,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable () -> Unit,
) {
    val threshold = with(LocalDensity.current) { PULL_THRESHOLD.toPx() }
    var pull by remember { mutableStateOf(Pull()) }
    val refresh by rememberUpdatedState(onRefresh)
    val busy by rememberUpdatedState(refreshing)
    val on by rememberUpdatedState(enabled)
    val connection = remember(threshold) {
        object : NestedScrollConnection {
            // Scrolling back up while pulled shrinks the pull before the list scrolls.
            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (source != NestedScrollSource.UserInput || available.y >= 0f || pull.distance == 0f) return Offset.Zero
                val (after, used) = pull.pushedBack(available.y)
                pull = after
                return Offset(0f, used)
            }

            // What the list could not scroll at its top pulls.
            override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
                if (!on || source != NestedScrollSource.UserInput || available.y <= 0f) return Offset.Zero
                pull = pull.dragged(available.y, threshold)
                return Offset(0f, available.y)
            }

            override suspend fun onPreFling(available: Velocity): Velocity {
                val pulled = pull.distance > 0f
                if (pull.releases(threshold) && !busy) refresh()
                pull = Pull()
                return if (pulled) available else Velocity.Zero
            }
        }
    }
    Box(modifier.nestedScroll(connection)) {
        content()
        if (refreshing || pull.distance > 0f) {
            val shownAt = if (refreshing) threshold * 0.75f else pull.distance
            RefreshRing(
                progress = if (refreshing) null else pull.progress(threshold),
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .windowInsetsPadding(WindowInsets.statusBars)
                    .padding(top = 8.dp)
                    .offset { IntOffset(0, shownAt.roundToInt()) },
            )
        }
    }
}

/** The pull's ring: an arc that grows to [progress], or turns while the page refreshes (null). */
@Composable
private fun RefreshRing(progress: Float?, modifier: Modifier = Modifier) {
    val colors = Jf.colors
    val label = stringResource(if (progress == null) R.string.state_loading else R.string.action_refresh)
    val turning = rememberInfiniteTransition(label = "refresh")
    val angle by turning.animateFloat(0f, 360f, infiniteRepeatable(tween(900, easing = LinearEasing), RepeatMode.Restart), label = "turn")
    Box(
        modifier
            .size(36.dp)
            .shadow(4.dp, CircleShape)
            .background(colors.cloud, CircleShape)
            .border(1.dp, colors.line, CircleShape)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.size(20.dp)) {
            val stroke = Stroke(width = 2.5.dp.toPx(), cap = StrokeCap.Round)
            if (progress == null) {
                rotate(angle) { drawArc(colors.accentText, 0f, 270f, false, style = stroke) }
            } else {
                drawArc(colors.accentText, -90f, 300f * progress, false, style = stroke)
            }
        }
    }
}

/** A page's Refresh: the command in flight ([RefreshState]) and what starts it. */
@Stable
class PageRefresh internal constructor() {
    internal var state by mutableStateOf(RefreshState())
    internal var start: () -> Unit = {}

    val refreshing: Boolean get() = state.refreshing

    /** Pull to refresh, or the Refresh menu item: sends the page's Refresh unless one runs. */
    fun refresh() = start()
}

/**
 * A page's Refresh (ADR-0044): [page] is what the core reloads (null asks nothing), [onSent] gets
 * the command's id (the Discover page, search sections and browse pages answer with it) and
 * [reload] reads the page's library lists again. It runs until the core says it ended; a part that
 * failed says why in a message, while the page keeps what it showed.
 */
@Composable
fun rememberPageRefresh(page: () -> RefreshPage?, onSent: (Long) -> Unit = {}, reload: () -> Unit = {}): PageRefresh {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val currentPage by rememberUpdatedState(page)
    val sent by rememberUpdatedState(onSent)
    val read by rememberUpdatedState(reload)
    val handle = remember { PageRefresh() }
    handle.start = {
        val before = handle.state
        handle.state = Refresh.start(before, currentPage()) { graph.send(it) }
        handle.state.request?.takeIf { handle.state != before }?.let(sent)
        read()
    }
    LaunchedEffect(handle) {
        graph.store.signals.collect { event ->
            val (after, error) = Refresh.onEvent(handle.state, event)
            if (after != handle.state) {
                handle.state = after
                if (error != null) overlays.toast(describeFailure(context, error))
            }
        }
    }
    return handle
}
