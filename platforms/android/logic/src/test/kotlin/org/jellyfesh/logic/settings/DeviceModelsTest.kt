package org.jellyfesh.logic.settings

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ModelFacts
import org.jellyfesh.logic.core.SpeechModel
import org.jellyfesh.logic.core.SpeechModelStatus
import org.jellyfesh.logic.core.TextModelState
import org.jellyfesh.logic.core.TextModelStatus

class DeviceModelsTest {
    private fun speech(id: String, state: SpeechModelStatus, facts: ModelFacts = ModelFacts()) = SpeechModel(id, id, 1_000, state, facts)
    private val models = DeviceModels.speech(
        listOf(
            speech("tiny", SpeechModelStatus.NotDownloaded),
            speech("base", SpeechModelStatus.Ready, ModelFacts(inUse = true)),
            speech("small", SpeechModelStatus.Ready),
            speech("medium", SpeechModelStatus.Downloading(0.35f)),
            speech("large", SpeechModelStatus.Failed("no room"), ModelFacts(keptBytes = 400)),
        ),
    )
    private fun model(id: String) = models.first { it.id == id }

    @Test
    fun aSpeechAndATextModelStandTheSameWay() {
        assertEquals(ModelStatus.Away(), model("tiny").status)
        assertEquals(ModelStatus.Ready, model("base").status)
        assertEquals(ModelStatus.Downloading(0.35f), model("medium").status)
        assertEquals(ModelStatus.Away(stoppedAt = 40, failed = "no room"), model("large").status)
        fun text(state: TextModelStatus, kept: Long = 0) = DeviceModels.texts(listOf(TextModelState("t", "T", 1_000, state, ModelFacts(keptBytes = kept)))).single().status
        assertEquals(listOf(ModelStatus.Away(), ModelStatus.Ready, ModelStatus.Downloading(1f), ModelStatus.Away(99, "x")), listOf(text(TextModelStatus.NotDownloaded), text(TextModelStatus.Ready), text(TextModelStatus.Downloading(3f)), text(TextModelStatus.Failed("x"), kept = 1_000)))
    }

    @Test
    fun choosingOneAsksBeforeItIsDownloaded() {
        assertEquals(ModelChoice.Nothing, DeviceModels.choice(model("base"), models))
        assertEquals(ModelChoice.Chosen, DeviceModels.choice(model("small"), models))
        assertEquals(ModelChoice.Chosen, DeviceModels.choice(model("medium"), models))
        assertEquals(ModelChoice.Asks("base"), DeviceModels.choice(model("tiny"), models))
        assertEquals(ModelChoice.Asks("base"), DeviceModels.choice(model("large"), models))
        // Another one waits for its download: going back to the one in use takes that back.
        val waiting = models.map { if (it.id == "medium") it.copy(facts = it.facts.copy(next = true)) else it }
        assertEquals(ModelChoice.Chosen, DeviceModels.choice(model("base"), waiting))
        // The one in use is not here itself: nothing is used meanwhile.
        val none = DeviceModels.speech(listOf(speech("tiny", SpeechModelStatus.NotDownloaded, ModelFacts(inUse = true)), speech("base", SpeechModelStatus.NotDownloaded)))
        assertEquals(ModelChoice.Asks(null), DeviceModels.choice(none[1], none))
        assertEquals(ModelChoice.Asks(null), DeviceModels.choice(none[0], none))
    }

    @Test
    fun whatAnInterruptedDownloadLeftCanBeDeletedToo() {
        assertEquals(listOf("base", "small", "large"), models.filter(DeviceModels::canDelete).map { it.id })
    }

    @Test
    fun thereAreNoMarksWhereThePluginChoosesItself() {
        assertTrue(DeviceModels.areChosen(models))
        assertFalse(DeviceModels.areChosen(models.map { it.copy(facts = ModelFacts()) }))
    }

    @Test
    fun eachKindHasItsOwnCommands() {
        assertEquals(listOf(Command.ChooseSpeechModel("a"), Command.DownloadSpeechModel("a"), Command.CancelSpeechModelDownload("a"), Command.DeleteSpeechModel("a")), ModelKind.Speech.run { listOf(choose("a"), download("a"), cancel("a"), delete("a")) })
        assertEquals(listOf(Command.ChooseTextModel("a"), Command.DownloadTextModel("a"), Command.CancelTextModelDownload("a"), Command.DeleteTextModel("a")), ModelKind.Text.run { listOf(choose("a"), download("a"), cancel("a"), delete("a")) })
    }
}
