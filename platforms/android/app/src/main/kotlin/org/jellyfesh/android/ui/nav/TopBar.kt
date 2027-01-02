package org.jellyfesh.android.ui.nav

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.Tip
import org.jellyfesh.android.ui.components.TipSide
import org.jellyfesh.android.ui.search.LocalSearchQuery
import org.jellyfesh.android.ui.search.SearchField
import org.jellyfesh.android.ui.theme.GlassGrade
import org.jellyfesh.android.ui.theme.GlassSurface
import org.jellyfesh.android.ui.theme.IconKind
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.NamedPlaceButton
import org.jellyfesh.android.ui.theme.NamedPlaceExtra
import org.jellyfesh.android.ui.theme.PlaceIconButton
import org.jellyfesh.android.ui.theme.fontFamily
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.logic.nav.SidebarPlace
import org.jellyfesh.logic.nav.TopBar
import org.jellyfesh.tokens.Tokens
import org.jellyfesh.android.ui.motion.MarkState
import org.jellyfesh.android.ui.motion.marks
import org.jellyfesh.android.ui.motion.rememberMark

/** The bar's height, and the margin above it. */
val TopBarHeight = 56.dp
val TopBarRoom = TopBarHeight + PanelMargin

/** Between two of the bar's buttons, and from one icon to the next: closer than 48 dp, or the narrowest window had no room for them. */
private val BarGap = 2.dp
private val BarIcon = 40.dp

/**
 * The top bar (ADR-0050; Settings › Appearance › Layout › Navigation), in windows 761 dp and wider: the
 * sidebar's glass and corners, 56 dp high and 12 dp from the window's edges. From its start: the app's
 * mark, the places as capsules with icon and name, the search field, and at its end Open Files… and
 * Settings. The field gives up width first; then the names fold away, all at once ([TopBar.fit]).
 */
@Composable
fun TopBarPanel(selected: SidebarPlace, appIcon: String, onSelect: (SidebarPlace) -> Unit, modifier: Modifier = Modifier) {
    val openFiles = rememberOpenFiles()
    val look = Jf.look
    val places = TopBar.places(look)
    val search = TopBar.hasSearch(look)
    val mark = rememberMark()
    // Search is the field, which shows it itself.
    val marks = Modifier.marks(mark, Jf.colors.accentSoft, shows = selected in places || selected == SidebarPlace.Settings)
    GlassSurface(
        modifier.padding(start = PanelMargin, top = PanelMargin, end = PanelMargin).fillMaxWidth().height(TopBarHeight),
        grade = GlassGrade.Mist,
        shape = rounded(Tokens.Radius.r2xl.dp),
        raised = true,
    ) {
        // The mark is as far from the bar's start as from its top; so is the last button from its end.
        Row(Modifier.fillMaxSize().then(marks).padding(start = 14.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            AppMark(appIcon, 28.dp, Modifier.padding(end = 10.dp))
            BoxWithConstraints(Modifier.weight(1f)) {
                val names = places.map { stringResource(placeLabel(it)) }
                val measurer = rememberTextMeasurer()
                val style = JfType.label.copy(fontFamily = look.fontFamily())
                val density = LocalDensity.current
                val gaps = BarGap * (places.size - 1).coerceAtLeast(0)
                val named = remember(names, style, density) {
                    names.fold(gaps) { sum, name -> sum + with(density) { measurer.measure(name, style, maxLines = 1).size.width.toDp() } + NamedPlaceExtra }
                }
                val fit = TopBar.fit((maxWidth - 8.dp).value, named.value, (gaps + BarIcon * places.size).value, search)
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Row(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(BarGap), verticalAlignment = Alignment.CenterVertically) {
                        places.forEachIndexed { i, place ->
                            if (fit.names) {
                                NamedPlaceButton(placeIcon(place), names[i], place == selected, { onSelect(place) }, mark)
                            } else {
                                BarPlace(place, names[i], place == selected, mark) { onSelect(place) }
                            }
                        }
                    }
                    Spacer(Modifier.weight(1f))
                    if (search) BarSearch(selected == SidebarPlace.Search, Modifier.width(fit.field.dp))
                }
            }
            Row(Modifier.padding(start = 8.dp), horizontalArrangement = Arrangement.spacedBy(BarGap)) {
                val label = stringResource(R.string.action_open_files)
                Tip(label, TipSide.Below, Modifier.width(BarIcon)) { JfIconButton(R.drawable.ic_file, label, openFiles, kind = IconKind.Bar) }
                BarPlace(SidebarPlace.Settings, stringResource(placeLabel(SidebarPlace.Settings)), selected == SidebarPlace.Settings, mark) { onSelect(SidebarPlace.Settings) }
            }
        }
    }
}

/** A place as an icon alone, its name in a tip. */
@Composable
private fun BarPlace(place: SidebarPlace, name: String, chosen: Boolean, mark: MarkState, onChoose: () -> Unit) {
    Tip(name, TipSide.Below, Modifier.width(BarIcon)) { PlaceIconButton(placeIcon(place), name, chosen, onChoose, mark, kind = IconKind.Bar) }
}

/**
 * The bar's search field, which stands for Search: typing in it opens the results over the page on
 * screen, Esc clears it, and again goes back to that page. While the results are shown its glyph is in
 * the accent, as the shown place's.
 */
@Composable
private fun BarSearch(shown: Boolean, modifier: Modifier) {
    val nav = LocalNav.current
    var query by LocalSearchQuery.current
    val focus = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    Box(
        modifier.onPreviewKeyEvent { event ->
            if (event.key != Key.Escape) return@onPreviewKeyEvent false
            if (event.type == KeyEventType.KeyDown) {
                if (query.isNotEmpty()) {
                    query = ""
                } else {
                    focus.clearFocus()
                    if (shown) nav.back()
                }
            }
            true
        },
    ) {
        SearchField(
            query = query,
            onQuery = {
                query = it
                if (it.isNotBlank()) nav.openSearch()
            },
            onSubmit = {
                keyboard?.hide()
                if (query.isNotBlank()) nav.openSearch()
            },
            inBar = true,
            shown = shown,
        )
    }
}
