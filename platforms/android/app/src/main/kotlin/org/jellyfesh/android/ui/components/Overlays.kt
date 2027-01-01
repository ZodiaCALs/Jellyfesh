package org.jellyfesh.android.ui.components

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalAccessibilityManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.motion.Opens
import org.jellyfesh.android.ui.motion.Sheet
import org.jellyfesh.android.ui.motion.SheetBack
import org.jellyfesh.android.ui.motion.rememberGlide
import org.jellyfesh.android.ui.motion.rememberSheetState
import org.jellyfesh.android.ui.theme.ButtonKind
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Ground
import org.jellyfesh.android.ui.theme.IconKind
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfTextField
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.LocalGround
import org.jellyfesh.android.ui.theme.jfShadow
import org.jellyfesh.android.ui.theme.panelSurface
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.android.ui.theme.roundedTop
import org.jellyfesh.logic.motion.Pace
import org.jellyfesh.logic.motion.Passage
import org.jellyfesh.logic.motion.Turn
import org.jellyfesh.tokens.Tokens

/** A bottom sheet's content; [dismiss] closes it. */
typealias SheetContent = @Composable ColumnScope.(dismiss: () -> Unit) -> Unit

/** One action of an action sheet (a row's "More" menu). */
data class SheetAction(val label: String, val icon: Int, val destructive: Boolean = false, val onClick: () -> Unit)

/** A dialog of its own: [close] is what a tap outside does, [finish] when it did what it was for. */
interface DialogControls {
    fun close()
    fun finish()
}

internal sealed interface DialogSpec {
    class Custom(val title: String, val onClose: () -> Unit, val content: @Composable ColumnScope.(DialogControls) -> Unit) : DialogSpec
    data class Confirm(val title: String, val message: String?, val confirm: String, val destructive: Boolean, val onConfirm: () -> Unit) : DialogSpec
    data class Prompt(val title: String, val label: String, val initial: String, val confirm: String, val onConfirm: (String) -> Unit) : DialogSpec
}

/**
 * A notice at the bottom: its [lines], the later ones quieter, and a button. One with [onClose] has a close button
 * too and goes by itself after a while. [spoken] is what TalkBack says, when it changes.
 */
internal class Notice(val lines: List<String>, val spoken: String, val action: String, val onAction: () -> Unit, val onClose: (() -> Unit)?)

/** A sheet: its [title], what it draws, what closing it tells its owner, and whether it [stays] under others. */
internal class SheetSpec(val title: String?, val content: SheetContent, val onClose: (() -> Unit)?, val stays: Boolean)

/**
 * Sheets, dialogs and short messages over the app, drawn in-app. Sheets (the song menu, More, the
 * quality menu) open on the Panel Material (solid Cloud, or Frosted where chosen, v0.0.10);
 * dialogs and messages on solid Cloud (dialog glass is 86 % opaque in Misty, so a live blur would
 * add a layer for nothing). While one is open the content behind is hidden from accessibility
 * services and Back closes it first.
 */
@Stable
class Overlays {
    internal var sheet by mutableStateOf<SheetSpec?>(null)

    /** The sheet that comes back when the one opened from it has closed. */
    private var under: SheetSpec? = null
    internal var dialog by mutableStateOf<DialogSpec?>(null)
    internal val messages = mutableStateListOf<String>()
    /** What stays at the bottom while something runs, or until it was read (a source's long list, ADR-0044 and ADR-0053). */
    internal var notice by mutableStateOf<Notice?>(null)
        private set

    val isOpen: Boolean get() = sheet != null || dialog != null

    /**
     * Shows a sheet in place of the one shown. [onClose] hears that it closed: by Back, a tap outside, or its
     * own Done. One that [stays] comes back when a sheet opened from it has closed (the plugin guide, after
     * the steps of a sign-in).
     */
    fun showSheet(title: String?, onClose: (() -> Unit)? = null, stays: Boolean = false, content: SheetContent) {
        val now = sheet
        if (now?.stays == true) under = now
        sheet = SheetSpec(title, content, onClose, stays)
    }

    fun dismissSheet() {
        val closed = sheet ?: return
        sheet = under
        under = null
        closed.onClose?.invoke()
    }

    /** An action sheet: a title, an optional subtitle and a list of actions. */
    fun showActions(title: String, subtitle: String?, actions: List<SheetAction>) {
        showSheet(title) { dismiss ->
            if (subtitle != null) {
                JfText(subtitle, style = JfType.small, color = Jf.colors.ink70, maxLines = 2, modifier = Modifier.padding(horizontal = 20.dp))
            }
            Column(Modifier.padding(top = 8.dp)) {
                actions.forEach { action ->
                    ActionRow(action.label, action.icon, action.destructive) {
                        dismiss()
                        action.onClick()
                    }
                }
            }
        }
    }

    fun confirm(title: String, message: String?, confirm: String, destructive: Boolean = false, onConfirm: () -> Unit) {
        dialog = DialogSpec.Confirm(title, message, confirm, destructive, onConfirm)
    }

    /**
     * A dialog with more than a sentence in it, under its [title]. [onClose] hears that it was closed, by a
     * button, Back or a tap outside; not that it finished ([DialogControls]).
     */
    fun showDialog(title: String, onClose: () -> Unit, content: @Composable ColumnScope.(DialogControls) -> Unit) {
        dialog = DialogSpec.Custom(title, onClose, content)
    }

    /** Back, a tap outside, or Cancel. */
    internal fun closeDialog() {
        val closed = dialog
        dialog = null
        (closed as? DialogSpec.Custom)?.onClose?.invoke()
    }

    fun prompt(title: String, label: String, initial: String, confirm: String, onConfirm: (String) -> Unit) {
        dialog = DialogSpec.Prompt(title, label, initial, confirm, onConfirm)
    }

    /**
     * A notice that stays, with the button [action], until [hideNotice]: "Loading Songs… 1,200 of 3,000" with
     * Cancel. One that [closes] can wait: it has a close button, and goes after ten seconds in which neither the pointer nor
     * the focus is on it. TalkBack says [spoken] when that changes.
     */
    fun showNotice(lines: List<String>, spoken: String, action: String, closes: Boolean = false, onAction: () -> Unit) {
        notice = Notice(lines, spoken, action, onAction, if (closes) ::hideNotice else null)
    }

    fun hideNotice() {
        notice = null
    }

    /** A short message at the bottom for a few seconds (announced politely to TalkBack). */
    fun toast(text: String) {
        if (messages.lastOrNull() != text) messages += text
        while (messages.size > 3) messages.removeAt(0)
    }
}

val LocalOverlays = staticCompositionLocalOf<Overlays> { error("Overlays are missing") }

/** The highest a sheet gets; a taller one scrolls. */
private val SheetHeight = 640.dp

/** How high a sheet can be in this window, for one that keeps its height from page to page. */
val LocalSheetHeight = compositionLocalOf { SheetHeight }

@Composable
fun OverlayHost(overlays: Overlays, bottomInset: androidx.compose.ui.unit.Dp) {
    // What opens over the app is the surface its buttons stand on.
    CompositionLocalProvider(LocalGround provides Ground.Card) { OpenOverlays(overlays, bottomInset) }
}

@Composable
private fun OpenOverlays(overlays: Overlays, bottomInset: androidx.compose.ui.unit.Dp) {
    Messages(overlays, bottomInset)
    Sheets(overlays)
    Dialogs(overlays)
}

/** The short messages and the notice at the bottom: each drops in from its edge and goes the same way (docs/ui.md, "Movement"). */
@Composable
private fun Messages(overlays: Overlays, bottomInset: androidx.compose.ui.unit.Dp) {
    val colors = Jf.colors
    val turn = Jf.effects.moves.notice
    val message = overlays.messages.firstOrNull()
    LaunchedEffect(message) {
        if (message != null) {
            delay(4_000)
            overlays.messages.remove(message)
        }
    }
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
        // 12 dp above what stands there and 16 from the window's sides, where its shadow has room in the layer that fades it.
        val place = Modifier.windowInsetsPadding(WindowInsets.navigationBars).padding(start = 4.dp, end = 4.dp)
        val shadow = Modifier.padding(12.dp)
        val notice = overlays.notice
        // Above the messages.
        Opens(notice != null, turn, place.padding(bottom = bottomInset + if (message != null) 56.dp else 0.dp)) { kept(notice)?.let { NoticeCard(it, shadow) } }
        Opens(message != null, turn, place.padding(bottom = bottomInset)) {
            val said = kept(message) ?: return@Opens
            Box(
                shadow
                    .widthIn(max = 520.dp)
                    // A capsule, as the Mac's notices: Cloud (the Veil grade's solid fill) with the
                    // glass edge and shadow-2, 13 sp medium ink-90 text.
                    .jfShadow(2, CircleShape)
                    .background(colors.cloud, CircleShape)
                    .border(1.dp, colors.glassEdge, CircleShape)
                    .clip(CircleShape)
                    .clickable { overlays.messages.remove(said) }
                    .semantics { liveRegion = LiveRegionMode.Polite }
                    .padding(horizontal = 16.dp, vertical = 10.dp),
            ) {
                JfText(said, style = JfType.style(13f, 1.4f, 500), maxLines = 3)
            }
        }
    }
}

/** What was there last, for what is still on its way out after it has gone. */
@Composable
private fun <T : Any> kept(now: T?): T? {
    val last = remember { arrayOfNulls<Any>(1) }
    if (now != null) last[0] = now
    @Suppress("UNCHECKED_CAST")
    return last[0] as T?
}

/** The dark behind what opened. */
@Composable
private fun Scrim(open: Boolean, onTap: () -> Unit) {
    val moves = Jf.effects.moves
    Opens(open, Turn(Passage(Pace.Now, moves.dim), Passage(Pace.Now, moves.undim))) {
        Box(Modifier.fillMaxSize().background(Jf.colors.scrim).takesTaps(onTap))
    }
}

/** A sheet comes up from the lower edge and goes down again, and a finger on it takes it along ([Sheet]). */
@Composable
private fun Sheets(overlays: Overlays) {
    val colors = Jf.colors
    val open = overlays.sheet
    Scrim(open != null) { overlays.dismissSheet() }
    val down = rememberSheetState(open != null)
    SheetBack(open != null && overlays.dialog == null, down) { overlays.dismissSheet() }
    BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
        val most = minOf(SheetHeight, maxHeight)
        Sheet(open != null, down, onDown = { overlays.dismissSheet() }) {
            val shown = kept(open) ?: return@Sheet
            Column(
                Modifier
                    .widthIn(max = 640.dp)
                    .fillMaxWidth()
                    // Menus and sheets open on the Panel Material: solid Cloud, or Frosted (v0.0.10).
                    .panelSurface(roundedTop(24.dp))
                    .takesTaps {}
                    .semantics { if (shown.title != null) paneTitle = shown.title }
                    .windowInsetsPadding(WindowInsets.navigationBars)
                    .imePadding()
                    .heightIn(max = SheetHeight),
            ) {
                // One sheet after another is another sheet, scrolled to its top: what is in it fades in where the last was.
                key(shown) {
                    val first = remember { down.fresh() }
                    val here = rememberGlide(1f, Jf.effects.moves.loaded, from = if (first) 1f else 0f)
                    Column(Modifier.graphicsLayer { alpha = here.value }.verticalScroll(rememberScrollState()).padding(top = 12.dp, bottom = 12.dp)) {
                        // The grabber.
                        Box(Modifier.align(Alignment.CenterHorizontally).padding(bottom = 8.dp).background(colors.lineStrong, RoundedCornerShape(2.dp)).padding(horizontal = 18.dp, vertical = 2.dp))
                        if (shown.title != null) {
                            JfText(shown.title, style = JfType.heading, maxLines = 2, modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp))
                        }
                        // A dialog opened from it lies over it.
                        Coverable(overlays.dialog != null) {
                            CompositionLocalProvider(LocalSheetHeight provides most) { shown.content(this) { overlays.dismissSheet() } }
                        }
                    }
                }
            }
        }
    }
}

/** A dialog in the middle of the window, over everything else. */
@Composable
private fun Dialogs(overlays: Overlays) {
    val colors = Jf.colors
    val current = overlays.dialog
    BackHandler(enabled = current != null) { overlays.closeDialog() }
    Scrim(current != null) { overlays.closeDialog() }
    Opens(current != null, Jf.effects.moves.dialog) {
        val dialog = kept(current) ?: return@Opens
        Box(
            Modifier
                .fillMaxSize()
                .takesTaps { overlays.closeDialog() }
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .imePadding()
                .padding(24.dp),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                Modifier
                    .widthIn(max = 420.dp)
                    .fillMaxWidth()
                    .shadow(16.dp, rounded(Tokens.Radius.r2xl.dp))
                    .background(colors.cloud, rounded(Tokens.Radius.r2xl.dp))
                    .border(1.dp, colors.glassEdge, rounded(Tokens.Radius.r2xl.dp))
                    .takesTaps {}
                    .padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                when (dialog) {
                    is DialogSpec.Custom -> {
                        JfText(dialog.title, style = JfType.heading, modifier = Modifier.semantics { paneTitle = dialog.title })
                        val controls = remember(dialog) {
                            object : DialogControls {
                                override fun close() = overlays.closeDialog()

                                override fun finish() {
                                    if (overlays.dialog == dialog) overlays.dialog = null
                                }
                            }
                        }
                        dialog.content(this, controls)
                    }
                    is DialogSpec.Confirm -> {
                        JfText(dialog.title, style = JfType.heading, modifier = Modifier.semantics { paneTitle = dialog.title })
                        if (dialog.message != null) JfText(dialog.message, style = JfType.small, color = colors.ink70)
                        DialogButtons(
                            confirm = dialog.confirm,
                            destructive = dialog.destructive,
                            onCancel = { overlays.dialog = null },
                            onConfirm = {
                                overlays.dialog = null
                                dialog.onConfirm()
                            },
                        )
                    }
                    is DialogSpec.Prompt -> {
                        var text by remember(dialog) { mutableStateOf(dialog.initial) }
                        JfText(dialog.title, style = JfType.heading, modifier = Modifier.semantics { paneTitle = dialog.title })
                        JfTextField(text, { text = it }, label = dialog.label)
                        DialogButtons(
                            confirm = dialog.confirm,
                            destructive = false,
                            confirmEnabled = text.isNotBlank(),
                            onCancel = { overlays.dialog = null },
                            onConfirm = {
                                overlays.dialog = null
                                dialog.onConfirm(text.trim())
                            },
                        )
                    }
                }
            }
        }
    }
}

/** How long a notice that closes by itself stays; longer where the person set more time for reading and choosing. */
private const val NOTICE_MS = 10_000L

/** A notice on Cloud, a capsule while it has one line: what it says, its button, and the close button of one that can wait. */
@Composable
private fun NoticeCard(notice: Notice, modifier: Modifier) {
    val colors = Jf.colors
    val shape = RoundedCornerShape(22.dp)
    val close = notice.onClose
    val interaction = remember { MutableInteractionSource() }
    val pointed by interaction.collectIsHoveredAsState()
    var focused by remember { mutableStateOf(false) }
    if (close != null) {
        val ms = LocalAccessibilityManager.current?.calculateRecommendedTimeoutMillis(NOTICE_MS, containsText = true, containsControls = true) ?: NOTICE_MS
        LaunchedEffect(notice, pointed, focused) {
            if (pointed || focused) return@LaunchedEffect
            delay(ms)
            close()
        }
    }
    var chosen by remember(notice) { mutableStateOf(false) }
    BesideOrUnder(
        modifier
            .widthIn(max = 560.dp)
            .hoverable(interaction)
            .onFocusChanged { focused = it.hasFocus }
            .shadow(8.dp, shape)
            .background(colors.cloud, shape)
            .border(1.dp, colors.line, shape)
            .padding(start = 18.dp, end = 6.dp, top = 4.dp, bottom = 4.dp),
        // One small button stays beside its words, however many rows they take.
        under = close != null,
    ) {
        Column(
            Modifier.padding(top = 4.dp, bottom = 4.dp, end = 6.dp).clearAndSetSemantics {
                liveRegion = LiveRegionMode.Polite
                contentDescription = notice.spoken
            },
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            notice.lines.forEachIndexed { i, line ->
                JfText(line, style = if (i == 0) JfType.small else JfType.settingHelp, color = if (i == 0) colors.ink90 else colors.ink70, maxLines = 3)
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            JfButton(
                notice.action,
                {
                    chosen = true
                    notice.onAction()
                },
                kind = ButtonKind.Small,
                enabled = !chosen,
            )
            if (close != null) JfIconButton(R.drawable.ic_close, stringResource(R.string.action_close), close, kind = IconKind.Row)
        }
    }
}

/** Words with their buttons beside them; [under] them at the end where the words would have to wrap for that. */
@Composable
internal fun BesideOrUnder(modifier: Modifier, under: Boolean, content: @Composable () -> Unit) {
    Layout(content, modifier) { (words, buttons), constraints ->
        val own = buttons.measure(constraints.copy(minWidth = 0, minHeight = 0))
        val beside = !under || words.maxIntrinsicWidth(Constraints.Infinity) + own.width <= constraints.maxWidth
        val said = words.measure(constraints.copy(minWidth = 0, minHeight = 0, maxWidth = if (beside) (constraints.maxWidth - own.width).coerceAtLeast(0) else constraints.maxWidth))
        val width = if (beside) said.width + own.width else maxOf(said.width, own.width)
        val height = if (beside) maxOf(said.height, own.height) else said.height + own.height
        layout(width, height) {
            said.placeRelative(0, if (beside) (height - said.height) / 2 else 0)
            own.placeRelative(width - own.width, if (beside) (height - own.height) / 2 else said.height)
        }
    }
}

/** A tap on the dark behind a sheet or a dialog, or on nothing in it. Keys have Back, and no stop there that nothing shows. */
internal fun Modifier.takesTaps(onTap: () -> Unit): Modifier =
    focusProperties { canFocus = false }.clickable(interactionSource = null, indication = null, onClick = onTap)

@Composable
private fun DialogButtons(confirm: String, destructive: Boolean, onCancel: () -> Unit, onConfirm: () -> Unit, confirmEnabled: Boolean = true) {
    DialogActions {
        JfButton(stringResource(R.string.action_cancel), onCancel)
        JfButton(confirm, onConfirm, style = if (destructive) ButtonStyle.Danger else ButtonStyle.Accent, enabled = confirmEnabled)
    }
}

/**
 * A dialog's buttons, the suggested one last: side by side at its end, or one under another across it,
 * the suggested one first, where they do not fit (a longer language, larger text).
 */
@Composable
fun DialogActions(content: @Composable () -> Unit) {
    Layout(content, Modifier.fillMaxWidth().padding(top = 8.dp)) { measurables, constraints ->
        val gap = 8.dp.roundToPx()
        val wide = constraints.maxWidth
        val natural = measurables.map { it.maxIntrinsicWidth(constraints.maxHeight) }
        val besides = natural.sum() + gap * (measurables.size - 1).coerceAtLeast(0) <= wide
        val placeables = measurables.mapIndexed { i, m -> m.measure(if (besides) Constraints.fixedWidth(natural[i]) else Constraints.fixedWidth(wide)) }
        if (besides) {
            val height = placeables.maxOfOrNull { it.height } ?: 0
            layout(wide, height) {
                var x = wide - placeables.sumOf { it.width } - gap * (placeables.size - 1).coerceAtLeast(0)
                placeables.forEach {
                    it.placeRelative(x, (height - it.height) / 2)
                    x += it.width + gap
                }
            }
        } else {
            // A button's target is higher than its capsule, so there is room between them already.
            layout(wide, placeables.sumOf { it.height }) {
                var y = 0
                placeables.asReversed().forEach {
                    it.placeRelative(0, y)
                    y += it.height
                }
            }
        }
    }
}

/** A row of an action sheet. */
@Composable
fun ActionRow(label: String, icon: Int, destructive: Boolean = false, onClick: () -> Unit) {
    val colors = Jf.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clickable(onClick = onClick)
            .padding(horizontal = 20.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        JfIcon(icon, if (destructive) colors.danger else colors.ink70, size = 22.dp)
        JfText(label, style = JfType.listTitle.copy(fontSize = JfType.body.fontSize), color = if (destructive) colors.danger else colors.ink90, maxLines = 1)
    }
}
