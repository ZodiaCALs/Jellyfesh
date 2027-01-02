package org.jellyfesh.logic.settings

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import org.w3c.dom.Element

class AppLanguageTest {
    @Test
    fun theChoicesAreInTheirOwnWordsAndOrder() {
        assertEquals(listOf(null, "English", "简体中文", "繁體中文", "日本語"), AppLanguage.entries.map { it.ownName })
        assertEquals(listOf(null, "en", "zh-Hans", "zh-Hant", "ja"), AppLanguage.entries.map { it.core })
    }

    @Test
    fun aTagIsTheLanguageItIsWrittenIn() {
        for (language in AppLanguage.entries) {
            assertEquals(language, AppLanguage.of(language.tag))
            language.core?.let { assertEquals(language, AppLanguage.of(it)) }
        }
        // What the system's own page writes, and what a phone may be set to.
        assertEquals(AppLanguage.SimplifiedChinese, AppLanguage.of("zh-Hans-CN"))
        assertEquals(AppLanguage.SimplifiedChinese, AppLanguage.of("zh-Hans-HK"))
        assertEquals(AppLanguage.SimplifiedChinese, AppLanguage.of("zh"))
        assertEquals(AppLanguage.TraditionalChinese, AppLanguage.of("zh_TW"))
        assertEquals(AppLanguage.TraditionalChinese, AppLanguage.of("zh-Hant-HK"))
        assertEquals(AppLanguage.TraditionalChinese, AppLanguage.of("zh-MO"))
        assertEquals(AppLanguage.English, AppLanguage.of("en-GB"))
        assertEquals(AppLanguage.Japanese, AppLanguage.of("ja-JP"))
        assertEquals(AppLanguage.System, AppLanguage.of("fr-FR"))
        assertEquals(AppLanguage.System, AppLanguage.of(null))
        assertEquals(AppLanguage.System, AppLanguage.of(" "))
    }

    @Test
    fun theHeadingSaysItInEnglishTooUnlessTheAppIsInEnglish() {
        assertNull(AppLanguage.englishHeading(AppLanguage.English))
        assertEquals("Language", AppLanguage.englishHeading(AppLanguage.Japanese))
    }

    /** The system's page for the app's language lists the same ones, and each catalogue says which it is. */
    @Test
    fun theAppsListAndItsCataloguesAreTheseLanguages() {
        val res = generateSequence(File("").absoluteFile) { it.parentFile }.map { it.resolve("app/src/main/res") }.first { it.isDirectory }
        fun parse(path: String) = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(res.resolve(path)).documentElement
        val listed = parse("xml/locales_config.xml").getElementsByTagName("locale").let { all -> (0 until all.length).map { (all.item(it) as Element).getAttribute("android:name") } }
        assertEquals(AppLanguage.entries.drop(1).map { it.tag }, listed)
        for ((folder, language) in listOf("values" to AppLanguage.English, "values-zh-rCN" to AppLanguage.SimplifiedChinese, "values-zh-rTW" to AppLanguage.TraditionalChinese, "values-ja" to AppLanguage.Japanese)) {
            val strings = parse("$folder/strings.xml").getElementsByTagName("string")
            val tag = (0 until strings.length).map { strings.item(it) as Element }.firstOrNull { it.getAttribute("name") == "language_tag" }
            assertEquals(language.core, assertNotNull(tag, folder).textContent)
        }
    }
}
