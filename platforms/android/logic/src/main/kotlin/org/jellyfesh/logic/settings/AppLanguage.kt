package org.jellyfesh.logic.settings

/**
 * Settings › Appearance › Language (ADR-0055), in the order every app lists it: the system's language, or one of
 * the app's, each with its name in its own language and script.
 */
enum class AppLanguage(
    /** What the app's list of languages has it as (res/xml/locales_config.xml), which the system's own page shows too; blank for the system's. */
    val tag: String,
    /** Its name in itself; null for System, which is a word of the app. */
    val ownName: String?,
    /** What the core calls it ([org.jellyfesh.logic.core.CoreClient.setLanguage]). */
    val core: String?,
) {
    System("", null, null),
    English("en", "English", "en"),
    SimplifiedChinese("zh-CN", "简体中文", "zh-Hans"),
    TraditionalChinese("zh-TW", "繁體中文", "zh-Hant"),
    Japanese("ja", "日本語", "ja");

    companion object {
        /**
         * The choice that [tag] is, as the system or an earlier start has it: `zh-CN`, `zh-Hans-SG` and `zh` are
         * Simplified Chinese, `zh-HK` and `zh-Hant` are Traditional. A blank one, and a language the app has not,
         * are the system's.
         */
        fun of(tag: String?): AppLanguage {
            val parts = tag?.trim()?.replace('_', '-')?.split('-')?.map { it.lowercase() }.orEmpty()
            return when (parts.firstOrNull()) {
                "en" -> English
                "ja" -> Japanese
                "zh" -> if ("hant" in parts || "hans" !in parts && parts.any { it in TRADITIONAL }) TraditionalChinese else SimplifiedChinese
                else -> System
            }
        }

        /** Where Chinese is written in the traditional script, when a tag names no script. */
        private val TRADITIONAL = setOf("tw", "hk", "mo")

        /** The heading's second half, for whoever cannot read the language the app is in ("言語 · Language"); null in English. */
        fun englishHeading(inUse: AppLanguage): String? = if (inUse == English) null else "Language"
    }
}
