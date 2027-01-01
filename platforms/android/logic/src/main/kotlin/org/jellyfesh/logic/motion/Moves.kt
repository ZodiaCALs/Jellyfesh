package org.jellyfesh.logic.motion

import kotlin.math.min

/**
 * What each movement of the app is at a level: the whole table of docs/ui.md, "Movement", in one place. The views ask
 * it and hold no number of their own. The numbers are the token groups `movement` (Lively), `switching` and `motion`
 * (Calm), and a test holds them to design/tokens.json.
 *
 * Under [Movement.Fades] each is a fade of its own length, at most motion.dur-1, and nothing travels; with
 * [Movement.None] every change shows at once.
 */
class Moves(val movement: Movement) {
    private val lively = movement == Movement.Lively
    val travels: Boolean get() = movement.travels

    /** One of the four, or what the two quiet ones have in common: a fade, or nothing. */
    private inline fun passage(lively: () -> Passage, calm: () -> Passage, fadeMs: Int): Passage = when (movement) {
        Movement.Lively -> lively()
        Movement.Calm -> calm()
        Movement.Fades -> Passage(Pace.Now, Pace.Over(min(fadeMs, DUR_1)))
        Movement.None -> Passage.Now
    }

    /** A value that travels: [lively], [calm], and at its end at once where nothing may travel. */
    private fun travel(lively: Pace, calm: Pace): Pace = when (movement) {
        Movement.Lively -> lively
        Movement.Calm -> calm
        else -> Pace.Now
    }

    /** What leaves fades out fast, in both levels. */
    private val gone: Pace get() = if (movement == Movement.None) Pace.Now else Pace.Over(FADE_OUT, Curve.Exit)
    private val leaves: Passage get() = Passage(Pace.Now, gone)

    // ---- places and pages

    /** A place chosen, or a page opened from a row or a name: it comes from where it is. */
    fun place(way: Way): Turn = Turn(
        passage(
            { Passage(STANDARD, Pace.Over(FADE), dy = if (way == Way.Below) PAGE_RISE else -PAGE_RISE) },
            { Passage(Pace.Over(PAGE_IN), Pace.Over(PAGE_IN), dy = PAGE_RISE_CALM) },
            PAGE_IN,
        ),
        leaves,
    )

    /** A page whose cover grows into it: the cover flies, its parts rise ([part]) and the rest fades in. */
    val opened: Turn get() = if (lively) Turn(Passage(Pace.Now, Pace.Over(FADE)), leaves) else place(Way.Below)

    /** Back: the page underneath comes from above, or with its cover only fades in; in Calm it fades. */
    fun back(cover: Boolean): Turn = when {
        lively && cover -> opened
        lively -> place(Way.Above)
        else -> Turn(passage({ Passage.Now }, { Passage(Pace.Now, Pace.Over(PAGE_BACK)) }, PAGE_BACK), leaves)
    }

    /** The cover that grows into its page, the player's artwork into Now Playing's, and both back. Only Lively has it. */
    val flight: Pace? get() = STANDARD.takeIf { lively }

    /** The [n]th part of a page or of Now Playing as it opens (the names, the buttons, the pane), from 0. */
    fun part(n: Int): Passage? = if (lively) (STAGE_STEP * (n + 1)).let { Passage(STANDARD.later(it), Pace.Over(FADE).later(it), dy = STAGE_RISE) } else null

    /** The mark of a place, and a tab's: it glides from the old one to the new. */
    val mark: Pace get() = travel(STANDARD, Pace.Over(MARK))

    /** A section of a panel: it comes from the side its tab is on, and the one left goes the other way. */
    fun section(side: Side): Turn {
        val from = if (side == Side.End) 1f else -1f
        return Turn(
            passage(
                { Passage(STANDARD, Pace.Over(FADE), dx = from * SECTION_SHIFT) },
                { Passage(Pace.Over(PANE), Pace.Over(PANE), dx = from * SECTION_SHIFT_CALM) },
                PANE,
            ),
            passage(
                { Passage(Pace.Over(FADE_OUT, Curve.Exit), gone, dx = -from * SECTION_SHIFT / 2) },
                { Passage(Pace.Now, Pace.Over(PANE, Curve.Exit)) },
                PANE,
            ),
        )
    }

    // ---- lists and covers

    /** How a list comes in the first time it shows; null where it comes with its page. */
    val cascade: CascadePlan? get() = if (lively) CascadePlan else null

    /** Rows that make room, and the others when one is dragged. */
    val rows: Pace get() = travel(STANDARD, Pace.Over(ROWS))

    /** A row that is added, or is there at last. */
    val rowIn: Pace get() = quick(FADE, ROWS)

    /** A row that is taken away. */
    val rowOut: Pace get() = gone

    /** A row or cover while it is dragged, in both levels. */
    val dragScale: Float get() = if (travels) DRAG_SCALE else 1f

    // ---- under a finger or a pointer

    /** A button or cover held down. */
    val pressScale: Float get() = when (movement) {
        Movement.Lively -> PRESS_SCALE
        Movement.Calm -> PRESS_SCALE_CALM
        else -> 1f
    }

    /** Down under the finger, and back when it lets go. */
    val press: Pace get() = travel(Pace.Over(DUR_0), Pace.Over(DUR_0))
    val pressBack: Pace get() = travel(SNAPPY, Pace.Over(DUR_0))

    /** A cover pointed at: how far it rises and how large it gets, and its play button. */
    val hoverLift: Float get() = when (movement) {
        Movement.Lively -> HOVER_LIFT
        Movement.Calm -> HOVER_LIFT_CALM
        else -> 0f
    }
    val hoverScale: Float get() = if (lively) HOVER_SCALE else 1f
    val hover: Pace get() = travel(SNAPPY, Pace.Over(DUR_1))
    val hoverButton: Turn get() = Turn(
        passage({ Passage(SNAPPY, Pace.Over(FADE), scale = HOVER_BUTTON_SCALE) }, { fade }, DUR_1),
        if (lively) leaves else fade,
    )

    /** A heart given, a tick, "added": the new shape grows to this and springs back. Null where the shapes crossfade ([morph]). */
    val pop: Pop? get() = if (lively) Pop(Pace.Over(DUR_0), SNAPPY, POP_SCALE, POP_AWAY_SCALE) else null

    /** Shapes that change into each other, a switch's knob and a round mark. */
    val morph: Passage get() = passage({ Passage(SNAPPY, Pace.Over(FADE), scale = MORPH_SCALE) }, { Passage(Pace.Over(DUR_1), Pace.Over(DUR_1), scale = MORPH_SCALE) }, DUR_1)
    val morphOut: Passage get() = if (travels) Passage(Pace.Over(FADE_OUT, Curve.Exit), gone, scale = MORPH_SCALE) else leaves
    val slide: Pace get() = travel(SNAPPY, Pace.Over(DUR_1))

    /** A line that thickens under the pointer, and its thumb. */
    val swell: Pace get() = travel(Pace.Over(DUR_1), Pace.Over(DUR_1))

    // ---- what opens over the window

    /** A menu, popover or tip, out of the corner at its button. */
    val popup: Turn get() = Turn(
        passage({ Passage(STANDARD, Pace.Over(FADE), scale = SHEET_SCALE) }, { Passage(Pace.Over(POPUP), Pace.Over(POPUP), scale = SHEET_SCALE_CALM) }, POPUP),
        leaves,
    )

    /** A dialog in the middle of the window, and the dark behind it ([dim]). */
    val dialog: Turn get() = Turn(
        passage(
            { Passage(STANDARD, Pace.Over(FADE), dy = SHEET_RISE, scale = SHEET_SCALE) },
            { Passage(Pace.Over(POPUP), Pace.Over(POPUP), scale = SHEET_SCALE_CALM) },
            POPUP,
        ),
        if (travels) Passage(Pace.Over(FADE_OUT, Curve.Exit), gone, scale = SHEET_SCALE_CALM) else leaves,
    )

    /** A sheet from the lower edge: how it comes up, and goes down again. Where nothing travels it fades where it rests. */
    val sheet: Pace get() = travel(STANDARD, Pace.Over(POPUP))
    val sheetOut: Pace get() = travel(Pace.Over(SHEET_OUT, Curve.Exit), Pace.Over(SHEET_OUT, Curve.Exit))

    /** The dark behind what opened, and the fade of a sheet that does not travel. */
    val dim: Pace get() = quick(FADE, FADE)
    val undim: Pace get() = gone

    /** A notice, from the edge it stands at. */
    val notice: Turn get() = Turn(
        passage({ Passage(SNAPPY, Pace.Over(FADE), dy = NOTICE_SHIFT) }, { Passage(Pace.Over(POPUP), Pace.Over(POPUP), dy = NOTICE_SHIFT_CALM) }, POPUP),
        when (movement) {
            Movement.Lively -> Passage(Pace.Over(FADE_OUT, Curve.Exit), gone, dy = NOTICE_SHIFT)
            Movement.Calm -> Passage(Pace.Over(FADE_OUT, Curve.Exit), gone, dy = NOTICE_SHIFT_CALM)
            else -> leaves
        },
    )

    // ---- the player

    /** Now Playing: in Lively its artwork flies and its parts rise over a backdrop that fades in; in Calm it rises out of the player. */
    val nowPlaying: Turn get() = Turn(
        passage({ Passage(Pace.Now, Pace.Over(FADE)) }, { Passage(Pace.Over(OPEN), Pace.Over(OPEN), dy = STAGE_RISE_CALM) }, OPEN),
        passage({ leaves }, { Passage(Pace.Over(CLOSE, Curve.Exit), Pace.Over(CLOSE, Curve.Exit), dy = STAGE_SINK_CALM) }, CLOSE),
    )

    /** The player when the first song starts, from below the window's edge, and when the queue ends. */
    fun player(height: Float): Turn = Turn(
        passage({ Passage(STANDARD, Pace.Over(FADE), dy = height) }, { Passage(Pace.Over(POPUP), Pace.Over(POPUP), dy = PAGE_RISE_CALM) }, POPUP),
        if (lively) Passage(Pace.Over(SHEET_OUT, Curve.Exit), Pace.Over(SHEET_OUT, Curve.Exit), dy = height) else leaves,
    )

    /** The next song's artwork from the side it is on, the one before to the other ([side] End: Next). */
    fun song(side: Side): Turn = aside(side, SONG_SHIFT, SONG_SCALE, 0)

    /** Its names, a little later; in the player bar the cover too, [NAMES_SHIFT] only. */
    fun names(side: Side): Turn = aside(side, NAMES_SHIFT, 1f, NAMES_LATER)
    fun barSong(side: Side): Turn = aside(side, NAMES_SHIFT, 1f, 0)

    private fun aside(side: Side, shift: Float, scale: Float, later: Int): Turn {
        val from = if (side == Side.End) 1f else -1f
        return Turn(
            passage({ Passage(STANDARD.later(later), Pace.Over(FADE).later(later), dx = from * shift, scale = scale) }, { Passage(Pace.Now, Pace.Over(DUR_3)) }, DUR_3),
            passage(
                { Passage(STANDARD.later(later), Pace.Over(FADE, Curve.Exit).later(later), dx = -from * shift, scale = scale) },
                { Passage(Pace.Now, Pace.Over(DUR_3)) },
                DUR_3,
            ),
        )
    }

    /** The artwork as it rests while paused, and comes back. */
    val rest: Pace get() = travel(STANDARD, Pace.Over(DUR_3))

    /** The lyrics' lines on their way to the next one: in Lively each further down starts a little later ([LINE_STEP]). */
    val lines: Pace get() = travel(STANDARD, Pace.Over(DUR_3))
    val lineStep: Int get() = if (lively) LINE_STEP else 0

    /** A line's colours when it becomes the current one and when it stops, and its words on their way down: slowly with Gradual Change. */
    fun line(gradual: Boolean): Pace = when (movement) {
        Movement.Lively, Movement.Calm -> Pace.Over(if (gradual) LINE_GRADUAL else DUR_2)
        Movement.Fades -> Pace.Over(DUR_1)
        Movement.None -> Pace.Now
    }

    // ---- values, content and colours

    /** A number, a bar or a ring that runs to its new value. */
    val value: Pace get() = travel(Pace.Over(DUR_2), Pace.Over(DUR_2))

    /** Content in the place of what stood for it while it loaded. */
    val loaded: Pace get() = quick(FADE, FADE)

    /** A new theme, accent, appearance or backdrop. */
    val colours: Pace get() = when (movement) {
        Movement.Lively, Movement.Calm -> Pace.Over(DUR_4)
        Movement.Fades -> Pace.Over(DUR_1)
        Movement.None -> Pace.Now
    }

    /** A picture that fills its place fades in over the one before it, which stays until it is hidden: nothing shows through. */
    val backdrop: Turn get() = Turn(
        Passage(Pace.Now, colours),
        when (val pace = colours) {
            is Pace.Over -> Passage(Pace.Now, Pace.Over(1, Curve.Exit, delayMs = pace.ms))
            else -> Passage.Now
        },
    )

    /** A control's colour and a small thing that only fades, and two shapes that fade into each other ([fade]). */
    val tint: Pace get() = quick(DUR_1, DUR_1)
    val fade: Passage get() = Passage(Pace.Now, tint)

    /** The soft fill under something pressed: there almost at once, and gone slowly, so that a quick tap shows too. */
    val fillIn: Pace get() = quick(DUR_0, DUR_0)
    val fillOut: Pace get() = quick(DUR_2, DUR_2)

    private fun quick(livelyMs: Int, calmMs: Int): Pace = when (movement) {
        Movement.Lively -> Pace.Over(livelyMs)
        Movement.Calm -> Pace.Over(calmMs)
        Movement.Fades -> Pace.Over(min(calmMs, DUR_1))
        Movement.None -> Pace.Now
    }

    /**
     * A heart or a mark: the way there ([up]) and back on the spring, how large the new shape gets, and how small the old
     * one when it is taken away.
     */
    data class Pop(val up: Pace, val back: Pace.Spring, val scale: Float, val away: Float)

    /** How a list's first rows or covers come in, [STEP] after one another; the rest come with the last of them. */
    object CascadePlan {
        const val STEP = 24
        const val ROWS = 14
        const val RISE = 16f
        const val COVER_SCALE = 0.97f

        fun delayMs(index: Int): Int = STEP * index.coerceIn(0, ROWS - 1)

        /** How much of row [index]'s way is done [ms] after the list showed: 0 to 1, a little past it on the spring. */
        fun travelled(index: Int, ms: Float): Float = STANDARD.at(ms - delayMs(index))

        /** How much of it shows by then. */
        fun shown(index: Int, ms: Float): Float = Curve.Fluid.ease((ms - delayMs(index)) / FADE)

        /** When the last of them rests. */
        val ENDS_MS: Int = delayMs(ROWS - 1) + STANDARD.settlesMs
    }

    companion object {
        // movement: what Lively adds.
        const val RESPONSE = 340
        const val BOUNCE = 0.16f
        const val SNAPPY_RESPONSE = 260
        const val SNAPPY_BOUNCE = 0.34f
        const val FADE = 140
        const val FADE_OUT = 90
        const val PAGE_RISE = 24f
        const val SECTION_SHIFT = 32f
        const val SECTION_SHIFT_CALM = 8f
        const val PRESS_SCALE = 0.95f
        const val PRESS_SCALE_CALM = 0.98f
        const val HOVER_LIFT = 4f
        const val HOVER_SCALE = 1.02f
        const val HOVER_LIFT_CALM = 2f
        const val POP_SCALE = 1.3f
        const val SHEET_SCALE = 0.92f
        const val SHEET_RISE = 16f
        const val STAGE_STEP = 40
        const val STAGE_RISE = 20f
        const val SONG_SHIFT = 72f
        const val SONG_SCALE = 0.9f
        const val NOTICE_SHIFT = 24f
        const val DRAG_SCALE = 1.03f

        /** The spring for pages, panels, sheets, rows and everything that travels. */
        val STANDARD = Pace.Spring(RESPONSE, BOUNCE)

        /** The spring of small things under a finger or a pointer. */
        val SNAPPY = Pace.Spring(SNAPPY_RESPONSE, SNAPPY_BOUNCE)

        // switching: Calm's lengths (ADR-0045).
        const val PAGE_IN = 180
        const val PAGE_BACK = 120
        const val OPEN = 240
        const val CLOSE = 200
        const val POPUP = 180
        const val PANE = 120

        // motion.
        const val DUR_0 = 80
        const val DUR_1 = 160
        const val DUR_2 = 240
        const val DUR_3 = 380
        const val DUR_4 = 600

        /** When the last of a page's parts sets out: what follows them, its rows, starts then. */
        const val PARTS_MS = 3 * STAGE_STEP

        /** lyrics.stagger and lyrics.change-gradual. */
        const val LINE_STEP = 40
        const val LINE_GRADUAL = 600

        // What the table of docs/ui.md says and no token holds.
        private const val PAGE_RISE_CALM = 8f
        private const val MARK = 180
        private const val ROWS = 180
        private const val HOVER_BUTTON_SCALE = 0.8f
        private const val POP_AWAY_SCALE = 0.8f
        private const val MORPH_SCALE = 0.6f
        private const val SHEET_SCALE_CALM = 0.96f
        private const val NOTICE_SHIFT_CALM = 8f
        private const val STAGE_RISE_CALM = 32f
        private const val STAGE_SINK_CALM = 24f
        private const val NAMES_SHIFT = 12f
        private const val NAMES_LATER = 30

        /** A sheet as high as the screen cannot be gone in 90 ms without a jump: it takes motion.dur-1, as before. */
        private const val SHEET_OUT = DUR_1
    }
}
