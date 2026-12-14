package org.jellyfesh.logic.library

import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.DownloadChoices
import org.jellyfesh.logic.core.DownloadQuality
import org.jellyfesh.logic.core.DownloadSettings
import org.jellyfesh.logic.core.DownloadTarget

/**
 * The Download sheet (ADR-0041; docs/ui.md, "Download"): "Download “{name}”" with the folder
 * (Music/Jellyfesh on Android, shown without Change…), the Quality, What to Include (Add Missing Tags, the
 * tags written, greyed while they change nothing, Save .lrc Files and Save Cover Image), the File Names
 * preview, Use These Settings Next Time and Don't Ask Again. It starts from Settings › Downloads; its
 * choices go with that download only unless the person keeps them. Don't Ask Again ticks and holds Use
 * These Settings Next Time: without the sheet, later downloads use the settings, so they must be these.
 */
data class DownloadSheet(
    val target: DownloadTarget,
    /** The title's name: the song's, album's or playlist's. */
    val name: String,
    val choices: DownloadChoices,
) {
    /** Whether the tags' checkboxes change anything, by Settings' rule (ADR-0034 §3). */
    val tagsApply: Boolean
        get() = choices.quality != DownloadQuality.Original || choices.addMissingTags

    /** Use These Settings Next Time as shown: ticked while the person ticked it or Don't Ask Again holds it. */
    val useNextTimeTicked: Boolean
        get() = choices.useNextTime || choices.dontAskAgain

    /** Whether the person can change Use These Settings Next Time (not while Don't Ask Again holds it). */
    val useNextTimeFree: Boolean
        get() = !choices.dontAskAgain

    /** The note under Don't Ask Again, while it is ticked. */
    val showsDontAskNote: Boolean
        get() = choices.dontAskAgain

    /** Download: the command, with these choices. */
    fun command(): Command = Command.Download(target, choices.copy(useNextTime = useNextTimeTicked))

    companion object {
        /** The sheet's first choices: Settings › Downloads as they are, the folder left to them, nothing kept. */
        fun choicesFrom(settings: DownloadSettings): DownloadChoices = DownloadChoices(
            folder = null,
            quality = settings.quality,
            addMissingTags = settings.addMissingTags,
            tags = settings.tags,
            saveLrcFiles = settings.saveLrcFiles,
            saveCoverImage = settings.saveCoverImage,
        )
    }
}

/** What choosing Download does (ADR-0041 §3). */
sealed interface DownloadStart {
    /** Ask Each Time is off: this command, with the settings as they are. */
    data class Now(val command: Command) : DownloadStart

    /** The Download sheet, starting from the settings. */
    data class Ask(val sheet: DownloadSheet) : DownloadStart
}

object DownloadSheets {
    /** Download on [target], named [name]: the sheet while Ask Each Time is on, else at once. */
    fun start(target: DownloadTarget, name: String, settings: DownloadSettings): DownloadStart =
        if (settings.askEachTime) {
            DownloadStart.Ask(DownloadSheet(target, name, DownloadSheet.choicesFrom(settings)))
        } else {
            DownloadStart.Now(Command.Download(target))
        }
}
