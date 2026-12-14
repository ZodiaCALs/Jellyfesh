package org.jellyfesh.logic.library

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.DownloadChoices
import org.jellyfesh.logic.core.DownloadQuality
import org.jellyfesh.logic.core.DownloadSettings
import org.jellyfesh.logic.core.DownloadTags
import org.jellyfesh.logic.core.DownloadTarget
import org.jellyfesh.logic.core.ItemKind

/** The Download sheet (ADR-0041). */
class DownloadSheetTest {
    private val album = DownloadTarget.Collection("org.jellyfesh.jellyfin", "al-1", ItemKind.Album)

    @Test
    fun downloadAsksFirstWhileAskEachTimeIsOnWhichItIsByDefault() {
        val settings = DownloadSettings()
        assertTrue(settings.askEachTime)
        val asked = assertIs<DownloadStart.Ask>(DownloadSheets.start(album, "Slow Tide", settings))
        assertEquals("Slow Tide", asked.sheet.name)
        assertEquals(DownloadSheet.choicesFrom(settings), asked.sheet.choices)
        assertEquals(
            DownloadStart.Now(Command.Download(album)),
            DownloadSheets.start(album, "Slow Tide", settings.copy(askEachTime = false)),
        )
    }

    @Test
    fun theSheetStartsFromTheSettingsAndSendsItsChoices() {
        val settings = DownloadSettings(quality = DownloadQuality.High, saveLrcFiles = true, tags = DownloadTags(genre = false))
        val first = DownloadSheet.choicesFrom(settings)
        assertNull(first.folder, "the settings' folder")
        assertEquals(DownloadQuality.High, first.quality)
        assertTrue(first.saveLrcFiles && !first.saveCoverImage && !first.addMissingTags)
        assertFalse(first.tags.genre)
        assertFalse(first.useNextTime || first.dontAskAgain)

        var sheet = DownloadSheet(album, "Slow Tide", first)
        assertTrue(sheet.tagsApply, "a converted file takes the tags")
        sheet = sheet.copy(choices = sheet.choices.copy(quality = DownloadQuality.Original))
        assertFalse(sheet.tagsApply, "an original without Add Missing Tags: greyed")
        sheet = sheet.copy(choices = sheet.choices.copy(addMissingTags = true, saveCoverImage = true))
        assertTrue(sheet.tagsApply)
        val command = assertIs<Command.Download>(sheet.command())
        assertEquals(album, command.target)
        assertEquals(
            DownloadChoices(quality = DownloadQuality.Original, addMissingTags = true, tags = DownloadTags(genre = false), saveLrcFiles = true, saveCoverImage = true),
            command.choices,
            "for this download only",
        )
    }

    @Test
    fun dontAskAgainKeepsTheChoicesToo() {
        var sheet = DownloadSheet(album, "Slow Tide", DownloadSheet.choicesFrom(DownloadSettings()))
        assertFalse(sheet.useNextTimeTicked)
        assertTrue(sheet.useNextTimeFree)
        assertFalse(sheet.showsDontAskNote)
        sheet = sheet.copy(choices = sheet.choices.copy(dontAskAgain = true))
        assertTrue(sheet.useNextTimeTicked, "ticked")
        assertFalse(sheet.useNextTimeFree, "and held")
        assertTrue(sheet.showsDontAskNote)
        val choices = assertIs<Command.Download>(sheet.command()).choices!!
        assertTrue(choices.useNextTime && choices.dontAskAgain)
        // Unticked again, Use These Settings Next Time is as the person left it.
        sheet = sheet.copy(choices = sheet.choices.copy(dontAskAgain = false))
        assertFalse(sheet.useNextTimeTicked)
        assertTrue(sheet.useNextTimeFree)
    }
}
