package org.jellyfesh.logic.motion

import org.jellyfesh.logic.core.QueueSnapshot

/**
 * The side a song comes from when it takes the place of another (docs/ui.md, "Movement"): the next one from the end, the
 * one before it from the start. The core says what plays and what is to come, in two events that arrive in either order,
 * and not which button was pressed; so this remembers what was to come, and what was heard.
 */
class SongSides {
    private val heard = ArrayList<Long>()
    private var toCome: List<Long> = emptyList()
    private var side = Side.End

    /** The song [uid] plays now, and [queue] is the latest word on the queue: where the song on screen came from. */
    fun follow(uid: Long?, queue: QueueSnapshot): Side {
        if (uid != null && uid != heard.lastOrNull()) {
            side = if (uid !in toCome && uid in heard) Side.Start else Side.End
            if (side == Side.Start) while (heard.last() != uid) heard.removeAt(heard.lastIndex) else heard += uid
            if (heard.size > HEARD) heard.removeAt(0)
        }
        if (queue.current?.uid == uid) toCome = queue.upNext.map { it.uid }
        return side
    }

    private companion object {
        /** How far back anyone goes. */
        const val HEARD = 200
    }
}
