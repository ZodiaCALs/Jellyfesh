package org.jellyfesh.android.ui.nav

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.Tip
import org.jellyfesh.android.ui.components.TipSide
import org.jellyfesh.android.ui.theme.GlassGrade
import org.jellyfesh.android.ui.theme.GlassSurface
import org.jellyfesh.android.ui.theme.IconKind
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.PlaceIconButton
import org.jellyfesh.android.ui.theme.rounded
import org.jellyfesh.logic.nav.Sidebar
import org.jellyfesh.logic.nav.SidebarPlace
import org.jellyfesh.tokens.Tokens
import org.jellyfesh.android.ui.motion.MarkState
import org.jellyfesh.android.ui.motion.marks
import org.jellyfesh.android.ui.motion.rememberMark

/** The rail's column: its panel of 68 dp and the margin before it. */
val RailWidth = 68.dp + PanelMargin

/**
 * The icon rail (ADR-0050; Settings › Appearance › Layout › Navigation), in windows 761 dp and wider:
 * the sidebar's panel narrowed to 68 dp. The app's mark, the places as icons in circles of 44 dp with
 * their names as tips and for TalkBack, the line, Search and Sources; Open Files… and Settings at its
 * foot. In a low window its list scrolls, as the sidebar's does.
 */
@Composable
fun IconRail(selected: SidebarPlace, appIcon: String, onSelect: (SidebarPlace) -> Unit, modifier: Modifier = Modifier) {
    val openFiles = rememberOpenFiles()
    val mark = rememberMark()
    val scroll = rememberScrollState()
    GlassSurface(
        modifier.padding(start = PanelMargin, top = PanelMargin, bottom = PanelMargin),
        grade = GlassGrade.Mist,
        shape = rounded(Tokens.Radius.r2xl.dp),
        raised = true,
    ) {
        Column(
            Modifier.fillMaxSize().marks(mark, Jf.colors.accentSoft) { scroll.value }.padding(vertical = Tokens.Space.s5.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(Tokens.Space.s2.dp),
        ) {
            AppMark(appIcon, 32.dp, Modifier.padding(bottom = Tokens.Space.s2.dp))
            Column(
                Modifier.weight(1f).verticalScroll(scroll).selectableGroup(),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Sidebar.groups(Jf.look).forEachIndexed { index, group ->
                    if (index > 0) PanelSeparator()
                    group.forEach { place -> RailPlace(place, place == selected, mark) { onSelect(place) } }
                }
            }
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                val label = stringResource(R.string.action_open_files)
                Tip(label, TipSide.End) { JfIconButton(R.drawable.ic_file, label, openFiles, kind = IconKind.Stage) }
                RailPlace(SidebarPlace.Settings, selected == SidebarPlace.Settings, mark) { onSelect(SidebarPlace.Settings) }
            }
        }
    }
}

@Composable
private fun RailPlace(place: SidebarPlace, chosen: Boolean, mark: MarkState, onChoose: () -> Unit) {
    val name = stringResource(placeLabel(place))
    Tip(name, TipSide.End) { PlaceIconButton(placeIcon(place), name, chosen, onChoose, mark) }
}
