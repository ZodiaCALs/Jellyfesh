package org.jellyfesh.logic.motion

/** A sheet under a finger (docs/ui.md, "Movement"): how far it follows, and when it goes. All of it in shares of its height, down being more. */
object SheetDrag {
    /** From this far down, let go, it closes; with a flick at this speed (heights a second) from anywhere. */
    private const val CLOSES_AT = 0.35f
    private const val FLICK = 1.6f

    /** How much of its height a back gesture takes it down at the most, before it closes. */
    const val BACK = 0.2f

    /** Where it is, moved on by [by] from [from]: never above where it rests. */
    fun at(from: Float, by: Float): Float = (from + by).coerceIn(0f, 1f)

    /** Whether it goes down when the finger lets go of it at [down], moving at [speed]. */
    fun closes(down: Float, speed: Float): Boolean = speed > FLICK || down > CLOSES_AT && speed > -FLICK
}
