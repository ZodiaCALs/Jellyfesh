package org.jellyfesh.android.ui.motion

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.LayoutAwareModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.invalidateDraw
import androidx.compose.ui.platform.InspectorInfo
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.util.lerp
import org.jellyfesh.android.images.ArtKey
import org.jellyfesh.android.ui.components.ArtworkImage
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.shadowOf

// A cover that grows out of its card into the page it opens, and the player's artwork into Now Playing's, and both back
// again (docs/ui.md, "Movement"; docs/android.md, "Movement"). Compose's SharedTransitionLayout does this by measuring
// everything in it twice whenever anything in it is laid out, lists on their way included; here only the cover moves.
// Both of its places stay as they are and draw nothing, and one picture over the pages goes from the one to the other.

/** A place of a cover that can fly: on a card, at the top of a page, in the player, on Now Playing's stage. */
@Stable
class Perch(val page: String, val of: String) {
    internal var art: ArtKey? = null
    internal var title = ""
    internal var radius = 0.dp
    internal var node: PerchNode? = null

    internal val coordinates: LayoutCoordinates? get() = node?.coordinates?.takeIf { it.isAttached }

    /** Its picture is on its way, and this draws nothing. */
    internal fun away(away: Boolean) {
        node?.hide(away)
    }

    companion object {
        /** The cover of a page itself, which the cards on other pages fly to. */
        const val OWN = "own"

        /** The player's artwork, and Now Playing's. */
        const val PLAYER = "player"
        const val STAGE = "stage"
    }
}

/** One end of a flight: the place, once it is there, and where it was last. */
internal class End(val page: String, val of: String, var rect: Rect = Rect.Zero, var radius: Dp = 0.dp) {
    private val candidates = ArrayList<Perch>(1)
    var perch: Perch? = null
        private set

    fun meets(perch: Perch): Boolean = perch.page == page && perch.of == of

    /** A place of this end has come. Of two alike (an album in two rows of a page) it is the one nearer to where it was. */
    fun come(perch: Perch) {
        candidates += perch
        if (this.perch == null) perch.away(true)
    }

    fun gone(perch: Perch) {
        candidates -= perch
        if (this.perch === perch) this.perch = null
    }

    /** Where it is, as [layer] sees it. */
    fun at(layer: LayoutCoordinates): Rect {
        fun of(perch: Perch): Rect? = perch.coordinates?.let { layer.localBoundingBoxOf(it, clipBounds = false) }
        val one = perch ?: candidates.filter { it.coordinates != null }.minByOrNull { of(it)?.center?.minus(rect.center)?.getDistanceSquared() ?: Float.MAX_VALUE }
            ?.also { nearest ->
                perch = nearest
                candidates.forEach { if (it !== nearest) it.away(false) }
            }
        one?.let { of(it) }?.let { rect = it }
        if (one != null) radius = one.radius
        return rect
    }

    fun lands() = candidates.forEach { it.away(false) }
}

/** A cover on its way between its card and its page. */
@Stable
internal class Flight(val art: ArtKey?, val title: String, val card: End, val page: End) {
    /** 0 on the card, 1 on the page; it is there half a pixel before it is. */
    val share = Glide(0f, REST)

    /** Towards the page; back to the card when it turns round. */
    var out by mutableStateOf(true)

    /** A finger has it. */
    var held by mutableStateOf(false)

    /** For how many frames no card was there to land on. */
    private var lost = 0

    /** How much of it shows: where its page was laid out anew and has the card no more, it fades on its way. */
    fun alpha(): Float {
        lost = if (!out && card.perch == null) lost + 1 else 0
        return if (lost > LOST) share.value.coerceIn(0f, 1f) else 1f
    }

    private companion object {
        const val REST = 0.004f

        /** The page is there after a frame or two. */
        const val LOST = 4
    }
}

/** What a page was opened from: what shows of it until it is read, and where its cover goes back to. */
@Stable
class Origin internal constructor(
    internal val page: String,
    internal val of: String,
    internal val rect: Rect,
    internal val radius: Dp,
    val art: ArtKey?,
    val title: String,
    val artist: String?,
)

/** The covers that can fly, and those that do. */
@Stable
class Flights {
    private val perches = ArrayList<Perch>()
    private val origins = HashMap<String, Origin>()

    /** The card pressed last, from which the next page is opened, and whose it is. */
    private var pressed: Perch? = null
    private var artist: String? = null

    /** The cover between two pages, and the artwork between the player and Now Playing. */
    internal var between by mutableStateOf<Flight?>(null)
        private set
    internal var staged by mutableStateOf<Flight?>(null)
        private set

    /** The layers they fly in, over the pages and over the whole window: what is in sight is known before they draw. */
    internal var pages: LayoutCoordinates? = null
    internal var window: LayoutCoordinates? = null

    internal fun come(perch: Perch) {
        perches += perch
        flights { flight -> listOf(flight.card, flight.page).forEach { if (it.meets(perch)) it.come(perch) } }
    }

    internal fun gone(perch: Perch) {
        perches -= perch
        flights { flight -> listOf(flight.card, flight.page).forEach { it.gone(perch) } }
    }

    private inline fun flights(each: (Flight) -> Unit) {
        between?.let(each)
        staged?.let(each)
    }

    /** [perch]'s card is chosen: the page that opens now comes from it. */
    fun press(perch: Perch, artist: String?) {
        pressed = perch
        this.artist = artist
    }

    /** What [page] was opened from, where a card did it. */
    fun origin(page: String): Origin? = origins[page]

    /** The page [to] opens over [from]: whether its cover flies there. [of] is what the page is of. */
    internal fun open(from: String, to: String, of: String?, flies: Boolean): Boolean {
        val card = pressed?.takeIf { it.page == from && it.of == of }
        pressed = null
        val at = card?.let { sight(it, pages) }
        if (card == null || at == null) {
            origins.remove(to)
            return false
        }
        origins[to] = Origin(from, card.of, at, card.radius, card.art, card.title, artist)
        if (!flies) return false
        start(Flight(card.art, card.title, End(from, card.of, at, card.radius), End(to, Perch.OWN, at, card.radius)), staged = false)
        return true
    }

    /** Back from [from] to [to]: whether the cover flies back to its card, which it does when it is in sight here. */
    internal fun back(from: String, to: String, flies: Boolean): Boolean {
        val now = between
        if (now != null && now.page.page == from && now.card.page == to) {
            // Still on its way there, or held by a finger: it turns round.
            now.held = false
            now.out = false
            return true
        }
        val origin = origins[from]?.takeIf { it.page == to && flies } ?: return false
        val own = perches.lastOrNull { it.page == from && it.of == Perch.OWN } ?: return false
        val at = sight(own, pages) ?: return false
        start(Flight(own.art ?: origin.art, origin.title, End(to, origin.of, origin.rect, origin.radius), End(from, Perch.OWN, at, own.radius)), staged = false, out = false)
        return true
    }

    /** Now Playing opens: the player's artwork flies to its own, where both show one. */
    internal fun stage(opens: Boolean, flies: Boolean): Boolean {
        val now = staged
        if (now != null) {
            now.held = false
            now.out = opens
            return true
        }
        if (!flies) return false
        val from = perches.lastOrNull { it.page == if (opens) Perch.PLAYER else Perch.STAGE } ?: return false
        val at = sight(from, window) ?: return false
        start(Flight(from.art, from.title, End(Perch.PLAYER, Perch.OWN, at, from.radius), End(Perch.STAGE, Perch.OWN, at, from.radius)), staged = true, out = opens)
        return true
    }

    /** A finger has the cover that goes back, [share] of the way. */
    internal fun hold(share: Float) = between?.let { held(it, share) }

    internal fun holdStage(share: Float) = staged?.let { held(it, share) }

    private fun held(flight: Flight, share: Float) {
        flight.held = true
        flight.share.set(1f - share)
    }

    /** It let go without going back. */
    internal fun release() = between?.let(::returns)

    internal fun releaseStage() = staged?.let(::returns)

    private fun returns(flight: Flight) {
        flight.out = true
        flight.held = false
    }

    private fun start(flight: Flight, staged: Boolean, out: Boolean = true) {
        (if (staged) this.staged else between)?.let(::land)
        flight.out = out
        flight.share.set(if (out) 0f else 1f)
        perches.forEach { perch -> listOf(flight.card, flight.page).forEach { if (it.meets(perch)) it.come(perch) } }
        if (staged) this.staged = flight else between = flight
    }

    /** [flight] is where it went: the place there shows its own again. */
    internal fun land(flight: Flight) {
        flight.card.lands()
        flight.page.lands()
        if (between === flight) between = null
        if (staged === flight) staged = null
    }

    /** Where [perch] is in [layer], if at least a part of it is in sight. */
    private fun sight(perch: Perch, layer: LayoutCoordinates?): Rect? {
        if (layer == null || !layer.isAttached) return null
        val at = perch.coordinates ?: return null
        val seen = layer.localBoundingBoxOf(at)
        return layer.localBoundingBoxOf(at, clipBounds = false).takeIf { seen.height > it.height * SEEN && seen.width > it.width * SEEN }
    }

    private companion object {
        /** A cover of which less than this shows does not fly: it would come out of nowhere. */
        const val SEEN = 0.25f
    }
}

val LocalFlights = staticCompositionLocalOf<Flights?> { null }

/** This cover can fly from and to [perch]. */
@Composable
internal fun Modifier.perch(perch: Perch?, art: ArtKey?, title: String, radius: Dp): Modifier {
    val flights = LocalFlights.current
    if (perch == null || flights == null) return this
    perch.art = art
    perch.title = title
    perch.radius = radius
    return this then PerchElement(perch, flights)
}

private data class PerchElement(val perch: Perch, val flights: Flights) : ModifierNodeElement<PerchNode>() {
    override fun create() = PerchNode(perch, flights)

    override fun update(node: PerchNode) = node.become(perch, flights)

    override fun InspectorInfo.inspectableProperties() {
        name = "perch"
    }
}

internal class PerchNode(private var perch: Perch, private var flights: Flights) : Modifier.Node(), DrawModifierNode, LayoutAwareModifierNode {
    var coordinates: LayoutCoordinates? = null
        private set
    private var hidden = false

    override fun onAttach() = enter()

    override fun onDetach() = leave()

    fun become(perch: Perch, flights: Flights) {
        if (perch === this.perch && flights === this.flights) return
        leave()
        this.perch = perch
        this.flights = flights
        enter()
    }

    private fun enter() {
        perch.node = this
        flights.come(perch)
    }

    private fun leave() {
        flights.gone(perch)
        if (perch.node === this) perch.node = null
        hidden = false
    }

    fun hide(hide: Boolean) {
        if (hidden == hide) return
        hidden = hide
        if (isAttached) invalidateDraw()
    }

    override fun onPlaced(coordinates: LayoutCoordinates) {
        this.coordinates = coordinates
    }

    override fun ContentDrawScope.draw() {
        if (!hidden) drawContent()
    }
}

/**
 * Draws the cover that is on its way, over what it flies over. Its picture is the one its own page shows, as large as
 * that wants it; until that is read, the card's (ArtworkLoader).
 */
@Composable
internal fun FlightLayer(flights: Flights, staged: Boolean, modifier: Modifier = Modifier) {
    Box(modifier.fillMaxSize().onPlaced { if (staged) flights.window = it else flights.pages = it }) {
        val flight = (if (staged) flights.staged else flights.between) ?: return@Box
        val scope = rememberCoroutineScope()
        val pace = Jf.effects.moves.flight
        LaunchedEffect(flight, flight.out, flight.held) {
            if (flight.held) return@LaunchedEffect
            if (pace == null) flights.land(flight) else flight.share.go(scope, if (flight.out) 1f else 0f, pace) { flights.land(flight) }
        }
        val density = LocalDensity.current
        // Now Playing's artwork has its shadow on the way too.
        val shadow = if (staged) shadowOf(3) else null
        key(flight) {
            ArtworkImage(
                flight.art,
                flight.title,
                SIDE,
                RectangleShape,
                Modifier.graphicsLayer {
                    val own = (if (staged) flights.window else flights.pages)?.takeIf { it.isAttached } ?: return@graphicsLayer
                    val share = flight.share.value
                    val card = flight.card.at(own)
                    val page = flight.page.at(own)
                    val at = lerp(card, page, share)
                    transformOrigin = TransformOrigin(0f, 0f)
                    translationX = at.left
                    translationY = at.top
                    val scale = at.width / size.width
                    scaleX = scale
                    scaleY = at.height / size.height
                    val round = lerp(minOf(flight.card.radius.toPx(), card.width / 2f), minOf(flight.page.radius.toPx(), page.width / 2f), share.coerceIn(0f, 1f))
                    shape = RoundedCornerShape(if (scale > 0f) (round / scale).coerceAtLeast(0f) else 0f)
                    clip = true
                    if (shadow != null) {
                        shadowElevation = shadow.elevation.toPx()
                        ambientShadowColor = shadow.ambient.copy(alpha = shadow.ambient.alpha * share.coerceIn(0f, 1f))
                        spotShadowColor = shadow.spot.copy(alpha = shadow.spot.alpha * share.coerceIn(0f, 1f))
                    }
                    alpha = flight.alpha()
                },
                want = with(density) { maxOf(flight.card.rect.width, flight.page.rect.width, SIDE.toPx()).toInt() },
            )
        }
    }
}

/** How large the picture that flies is laid out; it is drawn as large as it is just then. */
private val SIDE = 240.dp
