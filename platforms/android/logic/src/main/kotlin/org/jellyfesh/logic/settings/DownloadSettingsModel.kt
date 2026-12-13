package org.jellyfesh.logic.settings

import org.jellyfesh.logic.core.CoreClient
import org.jellyfesh.logic.core.DownloadQuality
import org.jellyfesh.logic.core.DownloadSettings
import org.jellyfesh.logic.core.DownloadTags
import org.jellyfesh.logic.core.DownloadsSnapshot
import org.jellyfesh.logic.core.NameEdit
import org.jellyfesh.logic.core.NameField
import org.jellyfesh.logic.core.NameIssue
import org.jellyfesh.logic.core.NamePart
import org.jellyfesh.logic.core.NameSeparator

/**
 * Settings › Downloads (ADR-0025 §2, ADR-0034; docs/ui.md, "Settings"): the name picker's fields,
 * folder break and separators, its draft ([NameDraft]), the tags' checkboxes and when they apply,
 * Downloads at Once kept within 1 to 4, and whether Remove All Downloads… has anything to remove. A template's parts,
 * issues, edits and preview, the folder and the space used are the core's.
 */
object DownloadSettingsModel {
    /** The fields the name picker adds, in the order Settings offers them. */
    val FIELDS: List<NameField> = NameField.entries

    /** The folder break and the separators, offered after the fields. */
    val MARKS: List<NamePart> = listOf(
        NamePart.Folder,
        NamePart.Separator(NameSeparator.Space),
        NamePart.Separator(NameSeparator.Dash),
        NamePart.Separator(NameSeparator.Dot),
    )

    /** What a folder break's or separator's chip shows; null for a field or typed text, shown by name. */
    fun symbol(part: NamePart): String? = when (part) {
        NamePart.Folder -> "/"
        is NamePart.Separator -> when (part.separator) {
            NameSeparator.Space -> "␣"
            NameSeparator.Dash -> "-"
            NameSeparator.Dot -> "."
        }
        is NamePart.Field, is NamePart.Text -> null
    }

    /** A chip's Move Left applies after the first part, Move Right before the last. */
    fun canMoveLeft(index: Int): Boolean = index > 0

    fun canMoveRight(index: Int, count: Int): Boolean = index + 1 < count

    /** Whether an issue keeps the template from being saved (all but the missing title). */
    fun isError(issue: NameIssue): Boolean = issue != NameIssue.NoTitle

    /** The tags' checkboxes, in the order Settings lists them. */
    val TAGS: List<TagOption> = listOf(
        TagOption("title", { it.title }, { t, on -> t.copy(title = on) }),
        TagOption("artist", { it.artist }, { t, on -> t.copy(artist = on) }),
        TagOption("album", { it.album }, { t, on -> t.copy(album = on) }),
        TagOption("album_artist", { it.albumArtist }, { t, on -> t.copy(albumArtist = on) }),
        TagOption("track", { it.track }, { t, on -> t.copy(track = on) }),
        TagOption("disc", { it.disc }, { t, on -> t.copy(disc = on) }),
        TagOption("year", { it.year }, { t, on -> t.copy(year = on) }),
        TagOption("genre", { it.genre }, { t, on -> t.copy(genre = on) }),
        TagOption("cover", { it.cover }, { t, on -> t.copy(cover = on) }),
        TagOption("lyrics", { it.lyrics }, { t, on -> t.copy(lyrics = on) }),
    )

    /**
     * Whether the tags' checkboxes change anything (ADR-0034 §3): converted files always take the checked
     * tags, originals only with Add Missing Tags on. At Original quality with it off no file gets a tag, so
     * Settings greys the checkboxes, as Jellyfesh Web does.
     */
    fun tagsApply(settings: DownloadSettings): Boolean =
        settings.quality != DownloadQuality.Original || settings.addMissingTags

    const val AT_ONCE_MIN = 1
    const val AT_ONCE_MAX = 4

    /** Downloads at Once's choices. */
    val AT_ONCE: List<Int> = (AT_ONCE_MIN..AT_ONCE_MAX).toList()

    fun atOnce(value: Int): Int = value.coerceIn(AT_ONCE_MIN, AT_ONCE_MAX)

    /** How long typing in File Names' text field pauses before the template is saved. */
    const val TEMPLATE_SAVE_DELAY_MS: Long = 600

    /** Whether Remove All Downloads… has anything to remove. */
    fun canRemoveAll(downloads: DownloadsSnapshot): Boolean = downloads.items.isNotEmpty() || downloads.bytesUsed > 0
}

/** A tag's checkbox under Settings › Downloads › Tags: its key in the core's settings, and how it reads and sets the tag. */
class TagOption(val key: String, val of: (DownloadTags) -> Boolean, val with: (DownloadTags, Boolean) -> DownloadTags)

/**
 * File Names' draft (ADR-0034 §1): what the picker shows ([text]) and the template last saved. A
 * draft is saved only when the core says it is valid and it is not saved already; one that is not
 * valid stays on the page with its issue.
 */
data class NameDraft(val text: String, val saved: String) {
    /** The saved template from the settings: it replaces the draft when it changed. */
    fun follow(saved: String): NameDraft = if (saved == this.saved) this else NameDraft(saved, saved)

    /** Text as it is typed: shown, saved once typing pauses. */
    fun type(typed: String): NameDraft = copy(text = typed)

    /** Shows [next]; [Change.save] is it when the core says it is [valid] and it is not saved already. */
    fun change(next: String, valid: Boolean): Change =
        if (valid && next != saved) Change(NameDraft(next, next), next) else Change(copy(text = next), null)

    /** A chip's menu or an Add button: the core makes the template, and says whether it can be saved. */
    fun edit(core: CoreClient, edit: NameEdit): Change {
        val next = core.editDownloadTemplate(text, edit)
        return change(next, core.downloadTemplate(next).valid)
    }

    /** [template] (the typed text once typing pauses, or Use Default's), saved when the core says it is valid. */
    fun commit(core: CoreClient, template: String = text.trim()): Change = change(template, core.downloadTemplate(template).valid)

    /** Use Default shows while the draft is not the default. */
    val isDefault: Boolean get() = text == DEFAULT_TEMPLATE

    data class Change(val draft: NameDraft, val save: String?)

    companion object {
        /** The core's default File Names. */
        val DEFAULT_TEMPLATE: String = DownloadSettings().nameTemplate

        fun of(saved: String): NameDraft = NameDraft(saved, saved)
    }
}
