package org.jellyfesh.logic.player

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.RadioExplore
import org.jellyfesh.logic.core.RadioSnapshot
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.player.RadioModel.CardAction
import org.jellyfesh.logic.player.RadioModel.CardText
import org.jellyfesh.logic.state.CoreReducer
import org.jellyfesh.logic.state.CoreState

class RadioModelTest {
    private fun radio(on: Boolean, seeds: Int, version: Long = 1) = RadioSnapshot(version, on = on, seeds = seeds, finding = false)

    @Test
    fun theCardAsksForLikedSongsThenStartsAndStops() {
        assertEquals(RadioModel.Card(CardText.LikeFirst, CardAction.None), RadioModel.card(radio(on = false, seeds = 0)))
        assertEquals(RadioModel.Card(CardText.About, CardAction.Start), RadioModel.card(radio(on = false, seeds = 3)))
        assertEquals(RadioModel.Card(CardText.Playing, CardAction.Stop), RadioModel.card(radio(on = true, seeds = 3)))
        assertEquals(Command.StartRadio, RadioModel.command(CardAction.Start))
        assertEquals(Command.StopRadio, RadioModel.command(CardAction.Stop))
        assertNull(RadioModel.command(CardAction.None))
    }

    @Test
    fun exploreGoesFromFamiliarToAdventurousAndSendsTheSettingsOnce() {
        assertEquals(listOf(RadioExplore.Familiar, RadioExplore.Balanced, RadioExplore.Adventurous), RadioModel.exploreSteps)
        assertEquals(RadioExplore.Balanced, Settings().radioExplore, "Balanced by default, as in the core")
        val settings = Settings()
        assertNull(RadioModel.explore(settings, RadioExplore.Balanced), "already chosen")
        assertEquals(
            Command.SetSettings(settings.copy(radioExplore = RadioExplore.Adventurous)),
            RadioModel.explore(settings, RadioExplore.Adventurous),
        )
    }

    @Test
    fun thePlayerSaysRadioOnlyWhileItPlays() {
        assertTrue(RadioModel.playing(radio(on = true, seeds = 1)))
        assertFalse(RadioModel.playing(radio(on = false, seeds = 1)))
        assertFalse(RadioModel.playing(RadioSnapshot.Off))
    }

    @Test
    fun theCoresRefusalsAreRecognised() {
        assertEquals(RadioModel.Refusal.LikeFirst, RadioModel.refusal("Like a few songs, then start Radio."))
        assertEquals(RadioModel.Refusal.Offline, RadioModel.refusal("You're offline, and none of your liked songs is on this device."))
        assertNull(RadioModel.refusal("the queue is empty"))
    }

    @Test
    fun theStoreKeepsTheNewestRadioSlice() {
        var state = CoreReducer.reduce(CoreState(), CoreEvent.Radio(radio(on = true, seeds = 2, version = 4)))
        state = CoreReducer.reduce(state, CoreEvent.Radio(radio(on = false, seeds = 2, version = 3)))
        assertTrue(state.radio.on, "an older slice never replaces a newer one")
        state = CoreReducer.reduce(state, CoreEvent.Radio(radio(on = false, seeds = 2, version = 5)))
        assertFalse(state.radio.on)
    }
}
