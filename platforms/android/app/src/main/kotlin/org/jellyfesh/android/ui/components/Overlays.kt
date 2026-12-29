package org.jellyfesh.android.ui.components

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.theme.ButtonKind
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Ground
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfMotion
import org.jellyfesh.android.ui.theme.JfTextField
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.LocalGround
import org.jellyfesh.logic.nav.SwitchMotion
import org.jellyfesh.tokens.Tokens
import org.jellyfesh.android.ui.theme.roundedTop
import org.jellyfesh.android.ui.theme.panelSurface
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.android.ui.theme.jfShadow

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
    /** A message that stays while something runs, with Cancel (a Shuffle gathering a list, ADR-0044). */
    internal var progress by mutableStateOf<Pair<String, () -> Unit>?>(null)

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

    /** A message that stays, with Cancel, until [hideProgress]: "Loading Songs… 1,200 of 3,000". */
    fun showProgress(text: String, onCancel: () -> Unit) {
        progress = text to onCancel
    }

    fun hideProgress() {
        progress = null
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
    val colors = Jf.colors
    val reduce = Jf.effects.reduceMotion
    // Messages.
    val message = overlays.messages.firstOrNull()
    LaunchedEffect(message) {
        if (message != null) {
            delay(4_000)
            overlays.messages.remove(message)
        }
    }
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
        val progress = overlays.progress
        if (progress != null) {
            // Above the messages: it stays until what it is about ends, with Cancel.
            androidx.compose.foundation.layout.Row(
                Modifier
                    .windowInsetsPadding(WindowInsets.navigationBars)
                    .padding(bottom = bottomInset + if (message != null) 68.dp else 12.dp, start = 16.dp, end = 16.dp)
                    .widthIn(max = 560.dp)
                    .shadow(8.dp, CircleShape)
                    .background(colors.cloud, CircleShape)
                    .border(1.dp, colors.line, CircleShape)
                    .semantics { liveRegion = LiveRegionMode.Polite }
                    .padding(start = 18.dp, end = 6.dp, top = 4.dp, bottom = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                JfText(progress.first, style = JfType.small, maxLines = 2, modifier = Modifier.weight(1f, fill = false))
                JfButton(stringResource(R.string.action_cancel), progress.second, kind = ButtonKind.Small)
            }
        }
        if (message != null) {
            Box(
                Modifier
                    .windowInsetsPadding(WindowInsets.navigationBars)
                    .padding(bottom = bottomInset + 12.dp, start = 16.dp, end = 16.dp)
                    .widthIn(max = 520.dp)
                    // A capsule, as the Mac's notices: Cloud (the Veil grade's solid fill) with the
                    // glass edge and shadow-2, 13 sp medium ink-90 text.
                    .jfShadow(2, CircleShape)
                    .background(colors.cloud, CircleShape)
                    .border(1.dp, colors.glassEdge, CircleShape)
                    .clip(CircleShape)
                    .clickable { overlays.messages.remove(message) }
                    .semantics { liveRegion = LiveRegionMode.Polite }
                    .padding(horizontal = 16.dp, vertical = 10.dp),
            ) {
                JfText(message, style = JfType.style(13f, 1.4f, 500), maxLines = 3)
            }
        }
    }
    // Sheet.
    val sheet = overlays.sheet
    BackHandler(enabled = sheet != null && overlays.dialog == null) { overlays.dismissSheet() }
    AnimatedVisibility(sheet != null, enter = fadeIn(JfMotion.fade(Tokens.Motion.dur1Ms, reduce)), exit = fadeOut(JfMotion.fadeOut(Tokens.Motion.dur1Ms, reduce))) {
        Box(
            Modifier
                .fillMaxSize()
                .background(colors.scrim)
                .takesTaps { overlays.dismissSheet() },
        )
    }
    var lastSheet by remember { mutableStateOf<SheetSpec?>(null) }
    if (sheet != null) lastSheet = sheet
    BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
        val most = minOf(SheetHeight, maxHeight)
        AnimatedVisibility(
            sheet != null,
            // It slides up; under reduced motion it fades in where it rests.
            enter = slideInVertically(JfMotion.fluid(SwitchMotion.POPUP_MS, reduce)) { it } +
                fadeIn(JfMotion.fade(Tokens.Motion.dur1Ms, reduce)),
            exit = slideOutVertically(JfMotion.exit(Tokens.Motion.dur1Ms, reduce)) { it } +
                fadeOut(JfMotion.fadeOut(Tokens.Motion.dur1Ms, reduce)),
        ) {
            val shown = lastSheet ?: return@AnimatedVisibility
            // One sheet after another is another sheet, scrolled to its top.
            key(shown) {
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
                        .heightIn(max = SheetHeight)
                        .verticalScroll(rememberScrollState())
                        .padding(top = 12.dp, bottom = 12.dp),
                ) {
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
    // Dialog: scales from 96 % and fades in (switching.popup, ADR-0045); under reduced motion it only fades.
    val current = overlays.dialog
    BackHandler(enabled = current != null) { overlays.closeDialog() }
    var lastDialog by remember { mutableStateOf<DialogSpec?>(null) }
    if (current != null) lastDialog = current
    AnimatedVisibility(
        current != null,
        enter = fadeIn(JfMotion.fade(SwitchMotion.POPUP_MS, reduce)) + scaleIn(JfMotion.fluid(SwitchMotion.POPUP_MS, reduce), initialScale = 0.96f),
        exit = fadeOut(JfMotion.fadeOut(Tokens.Motion.dur1Ms, reduce)),
    ) {
        val dialog = lastDialog ?: return@AnimatedVisibility
        Box(
            Modifier
                .fillMaxSize()
                .background(colors.scrim)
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

/** A tap on the dark behind a sheet or a dialog, or on nothing in it. Keys have Back, and no stop there that nothing shows. */
private fun Modifier.takesTaps(onTap: () -> Unit): Modifier =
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
