package org.jellyfesh.logic.motion

import kotlin.test.Test
import kotlin.test.assertEquals
import org.jellyfesh.logic.core.QueueItem
import org.jellyfesh.logic.core.QueueSnapshot
import org.jellyfesh.logic.core.RepeatMode
import org.jellyfesh.logic.core.TrackRef

class SongSidesTest {
    private fun item(uid: Long) = QueueItem(uid, TrackRef.Library(uid))

    /** A queue of five songs with [at] playing. */
    private fun queue(at: Long) = QueueSnapshot(at, 5, at.toInt(), item(at), false, RepeatMode.Off, (at + 1..4).map(::item))

    @Test
    fun theNextSongComesFromTheEndAndTheOneBeforeFromTheStart() {
        val sides = SongSides()
        assertEquals(Side.End, sides.follow(1, queue(1)))
        assertEquals(Side.End, sides.follow(2, queue(2)))
        assertEquals(Side.End, sides.follow(3, queue(3)))
        assertEquals(Side.Start, sides.follow(2, queue(2)))
        assertEquals(Side.Start, sides.follow(1, queue(1)))
        assertEquals(Side.End, sides.follow(2, queue(2)))
    }

    @Test
    fun theSongMayComeBeforeItsQueueOrAfterIt() {
        val sides = SongSides()
        sides.follow(1, queue(1))
        // The song first, while the queue still says the last one plays; then the queue.
        assertEquals(Side.End, sides.follow(2, queue(1)))
        assertEquals(Side.End, sides.follow(2, queue(2)))
        // The queue first.
        sides.follow(2, queue(1))
        assertEquals(Side.Start, sides.follow(1, queue(1)))
    }

    @Test
    fun aSongFromElsewhereIsTheNextOne() {
        val sides = SongSides()
        sides.follow(1, queue(1))
        assertEquals(Side.End, sides.follow(77, queue(1)))
        // Nothing plays: the side stays what it was.
        assertEquals(Side.End, sides.follow(null, QueueSnapshot.Empty))
    }

    /** With the queue repeating, the first song is to come again: it is not one to go back to. */
    @Test
    fun aQueueThatStartsAgainGoesOn() {
        val sides = SongSides()
        val again = QueueSnapshot(1, 2, 1, item(2), false, RepeatMode.All, listOf(item(1)))
        sides.follow(1, queue(1))
        sides.follow(2, again)
        assertEquals(Side.End, sides.follow(1, again))
    }
}
