package org.jellyfesh.android.ui.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.intl.LocaleList
import androidx.compose.ui.unit.dp
import org.jellyfesh.android.R
import org.jellyfesh.android.system.LanguageSetting
import org.jellyfesh.android.ui.components.ChoiceRow
import org.jellyfesh.android.ui.components.Divider
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.findActivity
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.logic.settings.AppLanguage

/**
 * Language (ADR-0055): the system's, or one of the app's, each in its own words, so that whoever cannot read the one
 * the app is in finds theirs; the heading has a globe and says "Language" too. It applies at once: the system (or,
 * before Android 13, the app) makes the activity again, where it was.
 */
@Composable
internal fun LanguageCard() {
    val context = LocalContext.current
    // The system's page for the app changes it too, which brings another configuration.
    val chosen = remember(context, LocalConfiguration.current) { LanguageSetting.chosen(context) }
    val english = AppLanguage.englishHeading(AppLanguage.of(stringResource(R.string.language_tag)))
    val title = listOfNotNull(stringResource(R.string.language_title), english).joinToString(" · ")
    SettingsCard(title, icon = R.drawable.ic_globe) {
        JfText(
            stringResource(R.string.language_desc),
            Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 4.dp),
            JfType.settingHelp,
            Jf.colors.ink70,
        )
        Column(Modifier.selectableGroup()) {
            AppLanguage.entries.forEachIndexed { i, language ->
                if (i > 0) Divider()
                ChoiceRow(
                    language.ownName ?: stringResource(R.string.appearance_system),
                    language == chosen,
                    { context.findActivity()?.let { LanguageSetting.choose(it, language) } },
                    inset = 16.dp,
                    // Each in the letters of its own language, where two share a character.
                    locales = language.core?.let(::LocaleList),
                )
            }
        }
    }
}
