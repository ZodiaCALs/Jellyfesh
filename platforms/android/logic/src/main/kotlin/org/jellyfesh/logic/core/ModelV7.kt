package org.jellyfesh.logic.core

// Plain Kotlin mirrors of the core's v0.0.7 types (core/jf-ffi/src/types.rs, docs/core-api.md):
// how the build was distributed, Jellyfesh Pro, updates, AI Lyrics, the look, Discover, details,
// comments, source covers and the decoded format. Unsigned values become Long or Int as in
// Model.kt; colours keep the core's 0xRRGGBB.

// ---- distribution and Pro (ADR-0021) -----------------------------------------------------------

/** How this build reached the person: decides where Pro is sold and whether the core checks for updates. */
enum class Distribution { Direct, AppStore, MicrosoftStore, GooglePlay, Web, Source }

/** A store that sells Jellyfesh Pro. */
enum class Store { AppStore, MicrosoftStore, GooglePlay }

/** What a store says about Jellyfesh Pro, as the app's store glue verified it with the platform. */
data class StoreEntitlement(
    val store: Store,
    /** The store's product id (`pro` on Google Play). */
    val product: String,
    /** Whether the person owns it now (false after a refund or revocation). */
    val active: Boolean,
    /** The store's order id, when it gives one. */
    val transaction: String?,
)

/** Where Pro comes from. */
sealed interface ProSource {
    data object None : ProSource

    /** "Pro features are free in this preview build." */
    data object Preview : ProSource

    /** "Jellyfesh Pro · Purchased". */
    data class Purchased(val store: Store) : ProSource

    /** A code whose last group is [suffix]; [ProSnapshot.code] has its status (ADR-0032). */
    data class Code(val suffix: String) : ProSource
}

/** What the code's checks said (ADR-0032 §5). */
enum class CodeState {
    /** "Pro is on · code …-ABCDE · checked today" (or "checked {date}"). */
    On,

    /** "Checking your code…". */
    Checking,

    /** "Couldn't check your code; Pro stays on until {date}." */
    Unchecked,

    /** Pro is paused, saying why. */
    Paused,

    /** "This code was removed, so Pro is off." */
    Removed,

    /** "This code expired on {date}, so Pro is off." (ADR-0043 §4). */
    Expired,

    /** "This device was signed out of this code, so Pro is off." (ADR-0043 §3). */
    SignedOut,
}

/** Why a check of the code could not answer. */
enum class CodeProblem { Offline, Unavailable, Invalid }

/** Why Enter Code refused a code (the apps word them, docs/ui.md); Limit and Expired come from the Pro server (ADR-0043). */
enum class CodeError { Malformed, NotListed, Offline, Unavailable, Invalid, Limit, Expired }

/** The code kept on this device, and what its checks said. */
data class ProCodeStatus(
    /** The code's last group: "code …-ABCDE". */
    val suffix: String,
    val state: CodeState,
    /** The last successful check, ms since the epoch. */
    val checkedAtMs: Long,
    /** While unchecked: when Pro pauses. */
    val untilMs: Long?,
    /** While unchecked or paused: why. */
    val problem: CodeProblem?,
    /** The controller's switch: codes are checked at every launch. */
    val checkAtLaunch: Boolean,
    /** When the code stops working, if it has an expiry (ADR-0043 §4). */
    val expiresMs: Long? = null,
    /** This device is signed in with the Pro server (ADR-0043). */
    val signedIn: Boolean = false,
)

/**
 * The offer to sign this device in with the Jellyfesh Pro server (ADR-0054): there is one, and this device isn't
 * signed in with it. Nothing is sent to it before [Command.SignInDevice].
 */
data class ProSignIn(
    /** When Pro pauses unless this device signs in, ms since the epoch. */
    val untilMs: Long,
    /** Pro is paused until this device signs in. */
    val needed: Boolean,
    /** The person hasn't seen the offer: show it now, by itself (Not Now is [Command.PutOffSignIn]). */
    val prompt: Boolean,
    /** The sign-in is running: Sign In This Device reads "Signing In…". */
    val signingIn: Boolean,
    /** Why the last try didn't sign this device in, worded as Enter Code's. */
    val error: CodeError?,
    /** With [error] Limit: how many devices the code is signed in on. */
    val devicesInUse: Long?,
    /** The code isn't in the keystore any more: open Enter Code, which signs this device in. */
    val codeNeeded: Boolean,
)

/** The Pro slice. */
data class ProSnapshot(
    val version: Long,
    val active: Boolean,
    val source: ProSource,
    /** A Pro Preview build. */
    val preview: Boolean,
    /** The stores this build sells Pro in: Buy and Restore Purchases only for these. */
    val stores: List<Store>,
    /** Codes work in this build: Enter Code… (false in App Store and Google Play builds). */
    val codes: Boolean,
    /** The code kept on this device, if one was entered. */
    val code: ProCodeStatus?,
    /** Enter Code is reading the list: Activate reads "Checking…". */
    val entering: Boolean,
    /** Why the last code entered was refused. */
    val codeError: CodeError?,
    /** With [codeError] Limit: how many devices the code is signed in on. */
    val devicesInUse: Long? = null,
    /** Entering a code signs this device in with the Jellyfesh Pro server: Settings says what is sent. */
    val signsIn: Boolean = false,
    /** The offer to sign this device in with it (ADR-0054), while there is one. */
    val signIn: ProSignIn? = null,
) {
    companion object {
        val Inactive = ProSnapshot(0, false, ProSource.None, false, emptyList(), true, null, false, null)
    }
}

/** A newer release. */
data class UpdateInfo(val version: String, val url: String)

/** The Update slice (direct downloads). */
data class UpdateSnapshot(
    val version: Long,
    /** Show Check for Updates and its setting. */
    val supported: Boolean,
    val checking: Boolean,
    val available: UpdateInfo?,
    val lastCheckedMs: Long?,
    val auto: Boolean,
    val error: String?,
) {
    companion object {
        val Unsupported = UpdateSnapshot(0, false, false, null, null, false, null)
    }
}

/** Where Settings lists a plugin: a music source (Sources) or an extension such as AI Lyrics or Customize. */
enum class PluginKind { Source, Extension }

// ---- AI Lyrics (ADR-0019) ----------------------------------------------------------------------

enum class AiLyricsMode { OnDevice, Online }

/** What making lyrics would do now. */
data class AiLyricsPlan(
    val mode: AiLyricsMode,
    /** In the plugin's words: "Whisper Base on this device". */
    val engine: String,
    /** The origin the online mode sends audio to. */
    val uploadTo: String?,
    val automatic: Boolean,
)

/** What must happen before lyrics can be made. */
sealed interface AiLyricsNeed {
    data object Nothing : AiLyricsNeed
    data object Pro : AiLyricsNeed
    data object SignIn : AiLyricsNeed
    data class Consent(val origin: String) : AiLyricsNeed
    data class Model(val id: String, val name: String, val bytes: Long) : AiLyricsNeed
    data class Unavailable(val reason: String) : AiLyricsNeed
}

/** Where a lyrics job is. */
sealed interface LyricsJobStage {
    data object Waiting : LyricsJobStage
    data object ReadingAudio : LyricsJobStage
    data class Sending(val origin: String) : LyricsJobStage
    data class Recognising(val fraction: Float) : LyricsJobStage
    data object TimingWords : LyricsJobStage
    data object Done : LyricsJobStage
    data class Failed(val message: String) : LyricsJobStage
    data object Cancelled : LyricsJobStage
}

data class LyricsJob(
    val id: Long,
    val title: String,
    val artist: String?,
    /** The queue entry it is for, when it was made for the song playing. */
    val uid: Long?,
    /** The library track it is for. */
    val libraryId: Long?,
    val stage: LyricsJobStage,
)

sealed interface SpeechModelStatus {
    data object NotDownloaded : SpeechModelStatus
    data class Downloading(val fraction: Float) : SpeechModelStatus
    data object Ready : SpeechModelStatus
    data class Failed(val message: String) : SpeechModelStatus
}

/** What an on-device model is good at: each has its line in On-Device Models (docs/models.md). */
enum class ModelNote { Quickest, Quick, QuickEnglish, Light, Balanced, Exact, ExactQuick, ExactFull, MostExactLight, MostExact, Texts }

/**
 * What On-Device Models says of a model beside its name, its size and its download
 * (docs/models.md): of a speech model and a text model alike.
 */
data class ModelFacts(
    /** What an interrupted download left: the next one goes on from there, Delete… removes it. */
    val keptBytes: Long = 0,
    /** What it is good at: the line under its name. */
    val note: ModelNote? = null,
    /** The memory it takes while it works, at its most. */
    val memoryBytes: Long = 0,
    /** How many languages it understands. */
    val languages: Int = 0,
    /** The language it understands (a BCP 47 tag), when it is one alone. */
    val language: String? = null,
    /** Recommended for this device. */
    val recommended: Boolean = false,
    /** The round mark: the plugin works with it. One of them has it, here or not. */
    val inUse: Boolean = false,
    /** Chosen, and used as soon as its download is done. */
    val next: Boolean = false,
)

data class SpeechModel(
    val id: String,
    val name: String,
    val bytes: Long,
    val state: SpeechModelStatus,
    val facts: ModelFacts = ModelFacts(),
)

/** An origin the person allowed a plugin to send audio to. */
data class AudioConsent(val plugin: String, val origin: String)

/** The AiLyrics slice. */
data class AiLyricsSnapshot(
    val version: Long,
    /** Offer Create Synced Lyrics ([need] may still ask for something first). */
    val available: Boolean,
    val plugin: String?,
    val plan: AiLyricsPlan?,
    val need: AiLyricsNeed,
    val jobs: List<LyricsJob>,
    val models: List<SpeechModel>,
    val consents: List<AudioConsent>,
) {
    companion object {
        val Empty = AiLyricsSnapshot(0, false, null, null, AiLyricsNeed.Nothing, emptyList(), emptyList(), emptyList())
    }
}

/** A song to make lyrics for. */
sealed interface SongRef {
    /** The song playing now. */
    data object Current : SongRef

    data class Library(val id: Long) : SongRef
}

// ---- the look (ADR-0020) -----------------------------------------------------------------------

enum class Typeface { System, Rounded, Serif, Mono }

enum class Density { Compact, Standard, Roomy }

enum class LyricsWeight { Regular, Medium, Semibold, Bold, Heavy }

/** The colour of the sung part of lyrics. */
sealed interface LyricsHighlight {
    data object Artwork : LyricsHighlight
    data object Accent : LyricsHighlight

    /** `0xRRGGBB`. */
    data class Custom(val rgb: Int) : LyricsHighlight
}

enum class Place { Home, Albums, Artists, Songs, Playlists, Favourites, Search, Sources }

enum class HomeSection { Summary, RecentlyAdded, RecentlyPlayed, MostPlayed, Favourites }

enum class NowPlayingLayout { Stage, Artwork, Lyrics }

enum class MiniPlayerStyle { Bar, Compact, Floating }

/** The Look slice: every value resolved, so the app applies one thing (ADR-0020 §2). Lyrics have no
 *  glow (ADR-0038 §1). */
data class LookSnapshot(
    val version: Long,
    /** Radii ×, 0–2. */
    val cornerScale: Float,
    /** Glass alpha and blur ×, 0–1 (Reduce Transparency and the Transparency setting still win). */
    val glass: Float,
    /** The field's strength, 0–1. */
    val aurora: Float,
    val typeface: Typeface,
    /** Every type size ×, 0.85–1.30. */
    val textScale: Float,
    val density: Density,
    val lyricsWeight: LyricsWeight,
    val lyricsHighlight: LyricsHighlight,
    /** The places shown, in order (Settings is never listed). */
    val sidebar: List<Place>,
    /** Home's sections, in order. */
    val home: List<HomeSection>,
    val nowPlaying: NowPlayingLayout,
    val miniPlayer: MiniPlayerStyle,
    /** An appearance plugin sets the look; false: every value it gives is the Luminous default (and [vinyl] follows Pro alone). */
    val customized: Boolean,
    val plugin: String?,
    /** The interface font: a family the plugin's Typeface names (ADR-0039), or null for [typeface]. */
    val fontFamily: String? = null,
    /** The glass style to draw: Settings' while Pro is active, else Standard (ADR-0039). */
    val glassStyle: GlassStyle = GlassStyle.Standard,
    val glassRecipe: GlassRecipe = GlassRecipe.Standard,
    /** The Now Playing backdrop to draw: Settings', with Fluid as Artwork while Pro is off. */
    val backdrop: NowPlayingBackground = NowPlayingBackground.Artwork,
    /** While [backdrop] is Fluid: how its glows move. */
    val fluid: FluidSpec? = null,
    /** Now Playing's artwork as a turning record (ADR-0038 §4): the Vinyl setting while Pro is active. */
    val vinyl: Boolean = false,
    /** The mini player's window (ADR-0049), from its settings and this look's corners and text size. */
    val miniWindow: MiniWindow = MiniWindow.Default,
) {
    companion object {
        /** The Luminous defaults (`LookSnapshot::defaults`), before the core's first Look slice. */
        val Default = LookSnapshot(
            version = 0,
            cornerScale = 1f,
            glass = 1f,
            aurora = 0.75f,
            typeface = Typeface.System,
            textScale = 1f,
            density = Density.Standard,
            lyricsWeight = LyricsWeight.Bold,
            lyricsHighlight = LyricsHighlight.Artwork,
            sidebar = Place.entries,
            home = listOf(HomeSection.Summary, HomeSection.RecentlyAdded, HomeSection.RecentlyPlayed, HomeSection.MostPlayed),
            nowPlaying = NowPlayingLayout.Stage,
            miniPlayer = MiniPlayerStyle.Bar,
            customized = false,
            plugin = null,
        )
    }
}

/** How a glass style draws Misty's grades (jf_palette::GlassRecipe): each grade's tint alpha and blur ×, the
 * saturation behind it, a theme colour that tints every grade (or null for each grade's own), a thickness step. */
data class GlassRecipe(val alpha: Float, val blur: Float, val saturation: Float, val tint: String?, val thickness: Int) {
    companion object {
        /** Standard: Misty's grades as they are. */
        val Standard = GlassRecipe(alpha = 1f, blur = 1f, saturation = 1.75f, tint = null, thickness = 0)
    }
}

/** One keyframe of a Fluid glow's path, in shares of the window's longer side. */
data class FluidKeyframe(val dx: Float, val dy: Float, val scale: Float)

/**
 * One glow of the Fluid backdrop: at `t` ms, dx = travelX·cos(2π·t/periodMs + phaseX), dy = travelY·sin(4π·t/periodMs
 * + phaseY) (shares of the longer side), scale = 1 + pulse·sin(2π·t/periodMs + phaseY); [path] samples that curve.
 */
data class FluidGlow(
    val color: Int,
    val x: Float,
    val y: Float,
    val radius: Float,
    val periodMs: Long,
    val travelX: Float,
    val travelY: Float,
    val pulse: Float,
    val phaseX: Float,
    val phaseY: Float,
    val path: List<FluidKeyframe>,
)

/** How the Fluid backdrop moves: fill with colour 0, then draw each glow in order. */
data class FluidSpec(val motion: FluidMotion, val glows: List<FluidGlow>)

// ---- quality, details, comments, Discover and covers (ADR-0022) ---------------------------------

/** How good what plays is, as the core judges it (the apps word it, never compute it). */
enum class QualityLabel { HiResLossless, Lossless, High, Standard }

/** The format of what plays (as decoded) or of a file. */
data class AudioFormat(
    val codec: String?,
    val sampleRateHz: Int?,
    val bitDepth: Int?,
    val channels: Int?,
    val bitrateKbps: Int?,
    val lossless: Boolean?,
    val quality: QualityLabel?,
)

/** ReplayGain values: gains in dB, peaks as linear amplitude. */
data class ReplayGainValues(val trackGainDb: Float?, val trackPeak: Float?, val albumGainDb: Float?, val albumPeak: Float?)

data class TechnicalInfo(
    val format: AudioFormat,
    val container: String?,
    val fileSizeBytes: Long?,
    val durationMs: Long?,
    val replaygain: ReplayGainValues?,
    val path: String?,
)

/** What a fact is: known keys the app words, or the service's own label. */
sealed interface FactKey {
    data object Version : FactKey
    data object Genre : FactKey
    data object Language : FactKey
    data object Released : FactKey
    data object Label : FactKey
    data object Composer : FactKey
    data object Lyricist : FactKey
    data object Arranger : FactKey
    data object Producer : FactKey
    data object Popularity : FactKey
    data object Quality : FactKey
    data object Isrc : FactKey
    data object Disc : FactKey
    data object Track : FactKey
    data class Other(val label: String) : FactKey
}

data class Fact(val key: FactKey, val value: String)

/** An item to show details or comments for. */
sealed interface ItemRef {
    data class Track(val id: Long) : ItemRef
    data class Album(val id: Long) : ItemRef
    data class Artist(val id: Long) : ItemRef

    /** An audio file that is not in the library. */
    data class File(val path: String) : ItemRef

    /** An item a source listed: its `SourceItem.source`, kind and id. */
    data class Source(val plugin: String, val kind: ItemKind, val id: String) : ItemRef
}

/** An item's details (`Command.Details`). */
data class DetailsPage(
    val request: Long,
    val item: ItemRef,
    val title: String,
    val subtitle: String?,
    /** Album notes, an artist's biography. */
    val description: String?,
    val image: ArtworkRef?,
    val facts: List<Fact>,
    val technical: TechnicalInfo?,
    val commentCount: Long?,
    val attribution: String?,
    val error: String?,
)

data class CommentEntry(
    val id: String,
    val author: String,
    val avatar: ArtworkRef?,
    val text: String,
    val likes: Long?,
    val timeMs: Long?,
    val replies: Long?,
)

/** A page of comments (`Command.Comments`): the hot ones on the first page only. */
data class CommentsPage(
    val request: Long,
    val item: ItemRef,
    val hot: List<CommentEntry>,
    val comments: List<CommentEntry>,
    val total: Long?,
    /** The page to ask for next. */
    val next: String?,
    val attribution: String?,
    val error: String?,
)

enum class ShelfStyle { Row, Grid, Chart }

/** One shelf of a Discover page; [more] is a node to browse for See All. */
data class Shelf(val id: String, val title: String, val style: ShelfStyle, val items: List<SourceItem>, val more: String?)

/** A Discover page (`Command.Discover`). */
data class DiscoverPage(val request: Long, val source: String, val shelves: List<Shelf>, val error: String?)

/** A source picture asked for with `sourceArtwork` is cached ([path]), or cannot be had (null). */
data class ArtworkReady(val url: String, val sizePx: Int, val path: String?)
