package org.jellyfesh.android.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.AppGraph
import org.jellyfesh.android.BuildConfig
import org.jellyfesh.android.R
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.Overlays
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.logic.settings.AboutInfo
import org.jellyfesh.logic.settings.WelcomeModel
import org.jellyfesh.logic.settings.WelcomeModel.CodeCheck
import org.jellyfesh.logic.settings.WelcomeModel.ProLine

/**
 * The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide"): where Jellyfesh is (Android keeps
 * it, and can move it to an SD card where the phone allows it), what is free, what Jellyfesh Pro
 * adds and how this build unlocks it, privacy in short, and the Licence Agreement, Privacy Policy
 * and Terms of Sale as links to the website. It opens once at launch while the core's
 * `welcomeSeen` is off, and closing it (Continue, Back or a tap outside) turns that on; Settings ›
 * About › Welcome Guide… opens it again ([WelcomeModel] decides what it says).
 */
@Stable
class WelcomeGuide internal constructor(
    private val overlays: Overlays,
    private val context: android.content.Context,
    private val graph: AppGraph,
) {
    fun open() {
        overlays.showSheet(context.getString(R.string.welcome_title), onClose = {
            WelcomeModel.closed(graph.store.state.value.settings)?.let(graph::send)
        }) { dismiss -> WelcomeContent(dismiss) }
    }
}

@Composable
fun rememberWelcomeGuide(): WelcomeGuide {
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val graph = LocalGraph.current
    return remember(overlays, context, graph) { WelcomeGuide(overlays, context, graph) }
}

@Composable
private fun Heading(text: String) {
    JfText(text, style = JfType.body.copy(fontWeight = FontWeight(600)), color = Jf.colors.ink90, modifier = Modifier.padding(top = 6.dp).semantics { heading() })
}

@Composable
private fun Paragraph(text: String) {
    JfText(text, style = JfType.body, color = Jf.colors.ink90)
}

@Composable
private fun WelcomeContent(dismiss: () -> Unit) {
    val graph = LocalGraph.current
    val context = LocalContext.current
    val state by graph.store.state.collectAsState()
    val links = remember { AboutInfo.links(BuildConfig.WEBSITE) }
    Column(Modifier.padding(horizontal = 20.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        JfText(stringResource(R.string.welcome_tagline), style = JfType.small, color = Jf.colors.ink70)
        Heading(stringResource(R.string.welcome_where_title))
        Paragraph(stringResource(R.string.welcome_where_android))
        Heading(stringResource(R.string.welcome_free_title))
        Paragraph(stringResource(R.string.welcome_free))
        Heading(stringResource(R.string.pro_title))
        Paragraph(stringResource(R.string.pro_pitch))
        for (line in WelcomeModel.proLines(state.pro)) {
            Paragraph(
                stringResource(
                    when (line) {
                        ProLine.Preview -> R.string.pro_preview
                        ProLine.Code -> R.string.welcome_pro_code
                        ProLine.Store -> R.string.welcome_pro_store
                        ProLine.StoreCopies -> R.string.welcome_pro_store_copies
                    },
                ),
            )
        }
        Heading(stringResource(R.string.welcome_privacy_title))
        Paragraph(stringResource(R.string.welcome_privacy))
        Paragraph(
            stringResource(
                when (WelcomeModel.codeCheck(state.pro)) {
                    CodeCheck.List -> R.string.welcome_privacy_code
                    CodeCheck.Server -> R.string.welcome_privacy_server
                },
            ),
        )
        if (links != null) {
            // One under another: the three never fit side by side on a phone in every language.
            Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.Start) {
                JfButton(stringResource(R.string.about_licence_agreement), { openLink(context, links.licenceAgreement) }, style = ButtonStyle.Quiet)
                JfButton(stringResource(R.string.about_privacy_policy), { openLink(context, links.privacyPolicy) }, style = ButtonStyle.Quiet)
                JfButton(stringResource(R.string.about_terms_of_sale), { openLink(context, links.termsOfSale) }, style = ButtonStyle.Quiet)
            }
        }
        JfButton(stringResource(R.string.welcome_continue), dismiss, Modifier.fillMaxWidth(), style = ButtonStyle.Accent)
    }
}
