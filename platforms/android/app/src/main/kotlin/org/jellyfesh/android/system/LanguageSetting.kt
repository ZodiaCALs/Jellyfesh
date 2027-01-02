package org.jellyfesh.android.system

import android.app.Activity
import android.app.LocaleManager
import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import android.os.Build
import android.os.LocaleList
import org.jellyfesh.android.R
import org.jellyfesh.logic.settings.AppLanguage

/**
 * The language the app is in (ADR-0055). From Android 13 the system keeps one for each app, which its own page
 * changes too (Settings › Apps › Language): that one place is read and written, so the two never disagree. Before, the
 * app keeps the choice itself, and every context that shows words takes it ([override], [localized]).
 *
 * Either way a change makes the activity again: the place is the process's ([org.jellyfesh.android.AppGraph.nav]), and
 * what the pages keep through a rotation (where they are scrolled to, what is being typed) they keep through this.
 */
object LanguageSetting {
    private const val KEPT = "language"

    private fun kept(context: Context) = context.getSharedPreferences("appearance", Context.MODE_PRIVATE)

    /** What is chosen now. */
    fun chosen(context: Context): AppLanguage =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            AppLanguage.of(context.getSystemService(LocaleManager::class.java).applicationLocales.let { if (it.isEmpty) null else it[0].toLanguageTag() })
        } else {
            AppLanguage.of(kept(context).getString(KEPT, null))
        }

    /** The language the words come in: the chosen one, or of the system's the first the app has. */
    fun inUse(context: Context): AppLanguage = AppLanguage.of(localized(context).getString(R.string.language_tag))

    /** Chooses [language] and shows the app in it. */
    fun choose(activity: Activity, language: AppLanguage) {
        if (language == chosen(activity)) return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            // The system makes the activity again by itself.
            activity.getSystemService(LocaleManager::class.java).applicationLocales = LocaleList.forLanguageTags(language.tag)
            return
        }
        kept(activity).edit().putString(KEPT, language.tag).apply()
        useForFormats(activity)
        activity.recreate()
    }

    /** Once, as the process starts: a choice made before the phone had Android 13 goes to the system. */
    fun start(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            useForFormats(context)
            return
        }
        val own = AppLanguage.of(kept(context).getString(KEPT, null) ?: return)
        kept(context).edit().remove(KEPT).apply()
        val manager = context.getSystemService(LocaleManager::class.java)
        if (own != AppLanguage.System && manager.applicationLocales.isEmpty) manager.applicationLocales = LocaleList.forLanguageTags(own.tag)
    }

    /** What an activity of the app adds to its configuration before Android 13; null where there is nothing to add. */
    fun override(context: Context): Configuration? {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) return null
        val language = AppLanguage.of(kept(context).getString(KEPT, null))
        if (language == AppLanguage.System) return null
        return Configuration().apply {
            // The person's own text size stays: this says nothing about it.
            fontScale = 0f
            setLocales(LocaleList.forLanguageTags(language.tag))
        }
    }

    /** [context] in the app's language: for words shown from outside an activity. */
    fun localized(context: Context): Context = override(context)?.let(context::createConfigurationContext) ?: context

    /** Before Android 13: dates, numbers and lengths of time follow the process's own locale, which the system sets from then on. */
    private fun useForFormats(context: Context) {
        val locales = override(context)?.locales ?: Resources.getSystem().configuration.locales
        LocaleList.setDefault(locales)
    }
}
