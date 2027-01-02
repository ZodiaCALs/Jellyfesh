package org.jellyfesh.android.ui.theme

import androidx.compose.foundation.interaction.FocusInteraction
import androidx.compose.foundation.interaction.HoverInteraction
import androidx.compose.foundation.interaction.Interaction
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.launch

/**
 * What a finger, a pointer and the keys do to a control: whether it is [held], pointed at ([hovered]) or has the focus
 * ([focused]). The control's own modifier says it here directly. Compose's `collectIsPressedAsState` and the others like it
 * listen in a coroutine each instead, and a list with two buttons in each row would start all of them for every row
 * that comes in.
 */
@Stable
internal class Touches : MutableInteractionSource {
    private var presses = 0
    private var hovers = 0
    private var focuses = 0
    private var now by mutableIntStateOf(0)
    private var listeners: ArrayList<(Interaction) -> Unit>? = null

    /** Only for who listens as Compose does. */
    private var flow: MutableSharedFlow<Interaction>? = null
    override val interactions: Flow<Interaction>
        get() = flow ?: MutableSharedFlow<Interaction>(extraBufferCapacity = 16, onBufferOverflow = BufferOverflow.DROP_OLDEST).also { flow = it }

    val held: Boolean get() = now and HELD != 0
    val hovered: Boolean get() = now and HOVERED != 0
    val focused: Boolean get() = now and FOCUSED != 0

    override suspend fun emit(interaction: Interaction) {
        hear(interaction)
        flow?.emit(interaction)
    }

    override fun tryEmit(interaction: Interaction): Boolean {
        hear(interaction)
        return flow?.tryEmit(interaction) ?: true
    }

    /** Tells [listener] each thing as it happens. */
    fun tell(listener: (Interaction) -> Unit) {
        (listeners ?: ArrayList<(Interaction) -> Unit>(2).also { listeners = it }) += listener
    }

    fun forget(listener: (Interaction) -> Unit) {
        listeners?.remove(listener)
    }

    private fun hear(interaction: Interaction) {
        when (interaction) {
            is PressInteraction.Press -> presses++
            is PressInteraction.Release, is PressInteraction.Cancel -> presses = (presses - 1).coerceAtLeast(0)
            is HoverInteraction.Enter -> hovers++
            is HoverInteraction.Exit -> hovers = (hovers - 1).coerceAtLeast(0)
            is FocusInteraction.Focus -> focuses++
            is FocusInteraction.Unfocus -> focuses = (focuses - 1).coerceAtLeast(0)
        }
        now = (if (presses > 0) HELD else 0) or (if (hovers > 0) HOVERED else 0) or (if (focuses > 0) FOCUSED else 0)
        listeners?.let { all -> for (i in all.indices.reversed()) all.getOrNull(i)?.invoke(interaction) }
    }

    private companion object {
        const val HELD = 1
        const val HOVERED = 2
        const val FOCUSED = 4
    }
}

@Composable
internal fun rememberTouches(): Touches = remember { Touches() }

/**
 * What a control's modifier hears of its source while it is attached ([start], [stop]): a [Touches] tells it directly, and
 * what a clickable made for itself is listened to in a coroutine.
 */
internal class Listens(private val hear: (Interaction) -> Unit) {
    private var touches: Touches? = null
    private var job: Job? = null

    fun start(node: Modifier.Node, source: InteractionSource) {
        stop()
        if (source is Touches) {
            touches = source
            source.tell(hear)
        } else {
            job = node.coroutineScope.launch { source.interactions.collect { hear(it) } }
        }
    }

    fun stop() {
        touches?.forget(hear)
        touches = null
        job?.cancel()
        job = null
    }
}
