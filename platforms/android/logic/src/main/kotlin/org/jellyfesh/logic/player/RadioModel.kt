package org.jellyfesh.logic.player

import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.RadioExplore
import org.jellyfesh.logic.core.RadioSnapshot
import org.jellyfesh.logic.core.Settings

/**
 * Radio (docs/ui.md, "Radio"; ADR-0035, ADR-0040): what the app shows of the core's Radio slice and
 * Settings › Playback › Radio. The core picks the songs and keeps the queue filled; this says what
 * For You's card says and offers, when the player and the queue say "Playing from Radio" with Stop
 * Radio, how the core's refusals read, and what choosing an Explore step sends.
 */
object RadioModel {
    /** The line under the card's title. */
    enum class CardText {
        /** "Playing from Radio". */
        Playing,

        /** "Songs like your favourites, from your library and your sources." */
        About,

        /** "Like a few songs, then start Radio." */
        LikeFirst,
    }

    /** The card's button; [None] when there is nothing to start from. */
    enum class CardAction { Start, Stop, None }

    data class Card(val text: CardText, val action: CardAction)

    /** For You's Radio card. */
    fun card(radio: RadioSnapshot): Card = when {
        radio.on -> Card(CardText.Playing, CardAction.Stop)
        radio.seeds > 0 -> Card(CardText.About, CardAction.Start)
        else -> Card(CardText.LikeFirst, CardAction.None)
    }

    /** What the card's button sends. */
    fun command(action: CardAction): Command? = when (action) {
        CardAction.Start -> Command.StartRadio
        CardAction.Stop -> Command.StopRadio
        CardAction.None -> null
    }

    /** The player, Now Playing's More and the queue say "Playing from Radio", with Stop Radio. */
    fun playing(radio: RadioSnapshot): Boolean = radio.on

    /** Explore's steps, in the segmented control's order: Familiar, Balanced, Adventurous. */
    val exploreSteps: List<RadioExplore> = RadioExplore.entries

    /** What choosing Explore's [step] sends: the settings with it, or nothing when it is chosen. */
    fun explore(settings: Settings, step: RadioExplore): Command? =
        if (step == settings.radioExplore) null else Command.SetSettings(settings.copy(radioExplore = step))

    /** The core's refusals of Start Radio that the app words itself. */
    enum class Refusal { LikeFirst, Offline }

    /** Which of the core's refusals [error] is, if any (the core's words are English). */
    fun refusal(error: String): Refusal? = when (error) {
        "Like a few songs, then start Radio." -> Refusal.LikeFirst
        "You're offline, and none of your liked songs is on this device." -> Refusal.Offline
        else -> null
    }
}
