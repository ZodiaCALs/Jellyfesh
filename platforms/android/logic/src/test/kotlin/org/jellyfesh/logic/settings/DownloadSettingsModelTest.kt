package org.jellyfesh.logic.settings

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.CoreSnapshot
import org.jellyfesh.logic.core.DevicesSnapshot
import org.jellyfesh.logic.core.DownloadItem
import org.jellyfesh.logic.core.DownloadQuality
import org.jellyfesh.logic.core.DownloadSettings
import org.jellyfesh.logic.core.DownloadState
import org.jellyfesh.logic.core.DownloadTags
import org.jellyfesh.logic.core.DownloadsSnapshot
import org.jellyfesh.logic.core.NameEdit
import org.jellyfesh.logic.core.NameField
import org.jellyfesh.logic.core.NameIssue
import org.jellyfesh.logic.core.NamePart
import org.jellyfesh.logic.core.PlaybackSnapshot
import org.jellyfesh.logic.core.QueueSnapshot
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.ShownTemplate
import org.jellyfesh.logic.core.SourceTrack
import org.jellyfesh.logic.core.SourcesSnapshot
import org.jellyfesh.logic.state.FakeCoreClient

/** Settings › Downloads (ADR-0025 §2, ADR-0034). */
class DownloadSettingsModelTest {
    @Test
    fun theNamePickerOffersEveryFieldThenTheFolderAndTheSeparators() {
        assertEquals(
            listOf(NameField.Artist, NameField.AlbumArtist, NameField.Album, NameField.Title, NameField.Track, NameField.Disc, NameField.Year, NameField.Source),
            DownloadSettingsModel.FIELDS,
        )
        assertEquals(listOf("/", "␣", "-", "."), DownloadSettingsModel.MARKS.map { DownloadSettingsModel.symbol(it) })
        assertNull(DownloadSettingsModel.symbol(NamePart.Field(NameField.Title)), "a field shows its name")
        assertNull(DownloadSettingsModel.symbol(NamePart.Text("feat.")))
        assertFalse(DownloadSettingsModel.canMoveLeft(0))
        assertTrue(DownloadSettingsModel.canMoveLeft(1))
        assertTrue(DownloadSettingsModel.canMoveRight(1, 3))
        assertFalse(DownloadSettingsModel.canMoveRight(2, 3))
        assertTrue(DownloadSettingsModel.isError(NameIssue.EmptyFolder))
        assertTrue(DownloadSettingsModel.isError(NameIssue.UnknownField("genre")))
        assertFalse(DownloadSettingsModel.isError(NameIssue.NoTitle), "a warning: the template is still saved")
    }

    @Test
    fun aDraftIsSavedOnlyWhenValidAndNew() {
        val draft = NameDraft.of("{artist}/{title}")
        assertNull(draft.change("{artist}/{title}", valid = true).save, "already saved")
        val broken = draft.change("{artist}//{title}", valid = false)
        assertNull(broken.save, "a template with an error stays on the page")
        assertEquals("{artist}//{title}", broken.draft.text)
        val fixed = broken.draft.change("{album}/{title}", valid = true)
        assertEquals("{album}/{title}", fixed.save)
        assertNull(fixed.draft.change("{album}/{title}", valid = true).save, "saved once")
    }

    @Test
    fun aDraftFollowsTheSavedTemplate() {
        val typed = NameDraft.of("{title}").type("{title} {year}")
        assertEquals("{title} {year}", typed.text)
        assertEquals(typed, typed.follow("{title}"), "the same saved template keeps what is typed")
        assertEquals(NameDraft.of("{album}/{title}"), typed.follow("{album}/{title}"))
        assertEquals("{album_artist}/{album}/{track} {title}", NameDraft.DEFAULT_TEMPLATE)
        assertTrue(NameDraft.of(NameDraft.DEFAULT_TEMPLATE).isDefault)
        assertFalse(NameDraft.of("{title}").isDefault)
    }

    @Test
    fun editsAndTypedNamesGoThroughTheCore() {
        val core = FakeCoreClient(
            CoreSnapshot(PlaybackSnapshot.Initial, QueueSnapshot.Empty, null, null, null, 0, false, Settings(), DevicesSnapshot.Empty, SourcesSnapshot.Empty, false),
        )
        core.templates["{album}/{title}/"] = ShownTemplate(emptyList(), listOf(NameIssue.EndsWithFolder), false, "")
        core.editTemplate = { template, _ -> "$template/" }
        val added = NameDraft.of("{album}/{title}").edit(core, NameEdit.Add(NamePart.Folder))
        assertEquals(listOf<Pair<String, NameEdit>>("{album}/{title}" to NameEdit.Add(NamePart.Folder)), core.templateEdits.toList())
        assertEquals("{album}/{title}/", added.draft.text)
        assertNull(added.save, "what the core calls wrong is not saved")

        core.editTemplate = { _, _ -> "{album}/{title}/{year}" }
        val fixed = added.draft.edit(core, NameEdit.Add(NamePart.Field(NameField.Year)))
        assertEquals("{album}/{title}/{year}", fixed.save)

        val typed = fixed.draft.type("  {artist} - {title} ")
        assertEquals("{artist} - {title}", typed.commit(core).save, "typed text is saved trimmed")
        assertNull(typed.commit(core, " ").save, "a blank template is not saved")
        assertEquals(NameDraft.DEFAULT_TEMPLATE, typed.commit(core, NameDraft.DEFAULT_TEMPLATE).save, "Use Default")
    }

    @Test
    fun eachTagsCheckboxSetsItsOwnTag() {
        assertEquals(
            listOf("title", "artist", "album", "album_artist", "track", "disc", "year", "genre", "cover", "lyrics"),
            DownloadSettingsModel.TAGS.map { it.key },
        )
        var tags = DownloadTags()
        DownloadSettingsModel.TAGS.forEachIndexed { i, tag ->
            assertTrue(tag.of(tags), tag.key)
            tags = tag.with(tags, false)
            assertFalse(tag.of(tags), tag.key)
            assertEquals(DownloadSettingsModel.TAGS.size - i - 1, DownloadSettingsModel.TAGS.count { it.of(tags) }, tag.key)
        }
        assertEquals(DownloadTags(false, false, false, false, false, false, false, false, false, false), tags)
    }

    @Test
    fun theTagsApplyUnlessOriginalFilesAreKeptAsTheyAre() {
        val defaults = DownloadSettings()
        assertEquals(DownloadQuality.Original, defaults.quality)
        assertFalse(defaults.addMissingTags)
        assertFalse(DownloadSettingsModel.tagsApply(defaults), "originals stay byte for byte: greyed")
        assertTrue(DownloadSettingsModel.tagsApply(defaults.copy(addMissingTags = true)), "originals gain the checked tags they lack")
        for (quality in listOf(DownloadQuality.High, DownloadQuality.Normal, DownloadQuality.Low)) {
            assertTrue(DownloadSettingsModel.tagsApply(defaults.copy(quality = quality)), "$quality: converted files take the checked tags")
            assertTrue(DownloadSettingsModel.tagsApply(defaults.copy(quality = quality, addMissingTags = true)), "$quality")
        }
    }

    @Test
    fun downloadsAtOnceStaysWithinOneToFour() {
        assertEquals(listOf(1, 2, 3, 4), DownloadSettingsModel.AT_ONCE)
        assertEquals(1, DownloadSettingsModel.atOnce(0))
        assertEquals(4, DownloadSettingsModel.atOnce(9))
        assertEquals(3, DownloadSettingsModel.atOnce(3))
    }

    @Test
    fun removeAllNeedsSomethingToRemove() {
        assertFalse(DownloadSettingsModel.canRemoveAll(DownloadsSnapshot.Empty))
        val queued = DownloadItem(1, SourceTrack("org.jellyfesh.jellyfin", "t-1", "Morning Harbour"), DownloadState.Queued, 0, null, null, null, false)
        assertTrue(DownloadSettingsModel.canRemoveAll(DownloadsSnapshot.Empty.copy(items = listOf(queued))))
        assertTrue(DownloadSettingsModel.canRemoveAll(DownloadsSnapshot.Empty.copy(bytesUsed = 1_024)))
    }
}
