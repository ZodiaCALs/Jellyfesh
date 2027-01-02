package org.jellyfesh.logic.settings

import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ModelFacts
import org.jellyfesh.logic.core.SpeechModel
import org.jellyfesh.logic.core.SpeechModelStatus
import org.jellyfesh.logic.core.TextModelState
import org.jellyfesh.logic.core.TextModelStatus

/** How a model of On-Device Models stands. */
sealed interface ModelStatus {
    /** Not on the device; [stoppedAt] per cent of it are when its download was interrupted, and it goes on from there. */
    data class Away(val stoppedAt: Int? = null, val failed: String? = null) : ModelStatus

    data class Downloading(val fraction: Float) : ModelStatus

    data object Ready : ModelStatus
}

/** One row of On-Device Models: a speech model or a text model, which the list shows alike (docs/models.md). */
data class DeviceModel(val id: String, val name: String, val bytes: Long, val status: ModelStatus, val facts: ModelFacts)

/** What choosing a row does. */
sealed interface ModelChoice {
    /** Nothing: it is the one in use, and no other was chosen. */
    data object Nothing : ModelChoice

    /** It is used at once, or as soon as the download that runs is done. */
    data object Chosen : ModelChoice

    /** It is downloaded first, which is asked; [meanwhile] is the model used until then, when it is here. */
    data class Asks(val meanwhile: String?) : ModelChoice
}

/** Whose models they are: AI Lyrics' or AI Sorting's. What is sent is the core's. */
enum class ModelKind {
    Speech, Text;

    fun choose(id: String): Command = if (this == Speech) Command.ChooseSpeechModel(id) else Command.ChooseTextModel(id)
    fun download(id: String): Command = if (this == Speech) Command.DownloadSpeechModel(id) else Command.DownloadTextModel(id)
    fun cancel(id: String): Command = if (this == Speech) Command.CancelSpeechModelDownload(id) else Command.CancelTextModelDownload(id)
    fun delete(id: String): Command = if (this == Speech) Command.DeleteSpeechModel(id) else Command.DeleteTextModel(id)
}

/** On-Device Models: the list of AI Lyrics' speech models and of AI Sorting's text models, which is also where one is chosen. */
object DeviceModels {
    fun speech(models: List<SpeechModel>): List<DeviceModel> = models.map { model ->
        DeviceModel(
            model.id, model.name, model.bytes,
            when (val state = model.state) {
                SpeechModelStatus.NotDownloaded -> away(model.facts, model.bytes, null)
                is SpeechModelStatus.Downloading -> ModelStatus.Downloading(state.fraction.coerceIn(0f, 1f))
                SpeechModelStatus.Ready -> ModelStatus.Ready
                is SpeechModelStatus.Failed -> away(model.facts, model.bytes, state.message)
            },
            model.facts,
        )
    }

    fun texts(models: List<TextModelState>): List<DeviceModel> = models.map { model ->
        DeviceModel(
            model.id, model.name, model.bytes,
            when (val state = model.state) {
                TextModelStatus.NotDownloaded -> away(model.facts, model.bytes, null)
                is TextModelStatus.Downloading -> ModelStatus.Downloading(state.fraction.coerceIn(0f, 1f))
                TextModelStatus.Ready -> ModelStatus.Ready
                is TextModelStatus.Failed -> away(model.facts, model.bytes, state.message)
            },
            model.facts,
        )
    }

    private fun away(facts: ModelFacts, bytes: Long, failed: String?) =
        ModelStatus.Away(facts.keptBytes.takeIf { it > 0 && bytes > 0 }?.let { (it * 100 / bytes).toInt().coerceIn(0, 99) }, failed)

    /** Whether the rows have marks: no row is in use where a plugin of someone else's chooses its model itself. */
    fun areChosen(models: List<DeviceModel>): Boolean = models.any { it.facts.inUse }

    /** Whether there is something of it to delete: all of it, or what an interrupted download left. */
    fun canDelete(model: DeviceModel): Boolean = model.status == ModelStatus.Ready || (model.status as? ModelStatus.Away)?.stoppedAt != null

    fun choice(model: DeviceModel, models: List<DeviceModel>): ModelChoice {
        val here = model.status !is ModelStatus.Away
        return when {
            here && model.facts.inUse && models.none { it.facts.next } -> ModelChoice.Nothing
            here -> ModelChoice.Chosen
            else -> ModelChoice.Asks(models.firstOrNull { it.facts.inUse && it.status == ModelStatus.Ready && it.id != model.id }?.name)
        }
    }
}
