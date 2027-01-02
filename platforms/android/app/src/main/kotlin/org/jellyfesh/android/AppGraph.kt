package org.jellyfesh.android

import android.app.Application
import android.content.pm.PackageManager
import android.os.Build
import android.os.Environment
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.jellyfesh.android.billing.PlayBilling
import org.jellyfesh.android.billing.StorePurchases
import org.jellyfesh.android.ffi.PortDrawClock
import org.jellyfesh.android.ffi.UniffiCoreClient
import org.jellyfesh.android.images.ArtworkLoader
import org.jellyfesh.android.library.LibraryAccess
import org.jellyfesh.android.plugins.BundledPlugins
import org.jellyfesh.android.system.DeviceEffects
import org.jellyfesh.android.system.DeviceWatcher
import org.jellyfesh.android.system.LanguageSetting
import org.jellyfesh.android.system.NetworkWatcher
import org.jellyfesh.android.system.PhoneProxies
import org.jellyfesh.android.system.StoragePermission
import org.jellyfesh.android.system.IconSwitcher
import org.jellyfesh.android.system.LocalNetworkPermission
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.theme.PanelMaterial
import org.jellyfesh.logic.core.CoreClient
import org.jellyfesh.logic.core.CoreException
import org.jellyfesh.logic.core.Distribution
import org.jellyfesh.logic.nav.NavState
import org.jellyfesh.logic.opening.Opening
import org.jellyfesh.logic.opening.OpeningCopy
import org.jellyfesh.logic.player.ResumeOnLaunch
import org.jellyfesh.logic.settings.AppLanguage
import org.jellyfesh.logic.settings.BuildFlags
import org.jellyfesh.logic.state.CoreStore
import org.jellyfesh.logic.time.DrawClock
import org.jellyfesh.logic.time.MonotonicBridge

/** Whether the core has started. */
sealed interface CoreStartup {
    data object Starting : CoreStartup
    data object Ready : CoreStartup
    data class Failed(val message: String) : CoreStartup
}

/** The answer of a library query, as views show it. */
sealed interface QueryResult<out T> {
    data object Loading : QueryResult<Nothing>
    data class Ok<T>(val value: T) : QueryResult<T>
    /** The feature arrives later in this release (CoreFfiException.NotAvailable). */
    data class NotAvailable(val message: String) : QueryResult<Nothing>
    data class Failed(val message: String) : QueryResult<Nothing>
}

/** The value of a successful query, else null. */
fun <T> QueryResult<T>.valueOrNull(): T? = (this as? QueryResult.Ok<T>)?.value

/**
 * The app's long-lived parts: the core (started off the main thread), the store that mirrors it,
 * and the platform adapters. One per process, owned by [JellyfeshApp].
 */
class AppGraph(private val app: Application) {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    val store = CoreStore()

    private val _startup = MutableStateFlow<CoreStartup>(CoreStartup.Starting)
    val startup: StateFlow<CoreStartup> = _startup.asStateFlow()

    @Volatile
    var client: CoreClient? = null
        private set

    @Volatile
    private var bridge: MonotonicBridge? = null

    /**
     * Where the person is in the UI. Kept here, for the life of the process, so the place
     * survives the activity being recreated (rotation, appearance or language changes).
     */
    val nav = MutableStateFlow(NavState())

    /** How this build reached the person (BuildConfig.DISTRIBUTION): the core decides from it where Pro is sold. */
    val distribution: Distribution = BuildFlags.distribution(BuildConfig.DISTRIBUTION)

    /**
     * Jellyfesh Pro in this build's store: Google Play Billing in the Google Play build, none in
     * the others. What the store says goes to the core, which decides whether Pro is on.
     */
    private val play: PlayBilling? = if (BuildFlags.usesPlayBilling(distribution)) {
        PlayBilling(app, BuildConfig.PLAY_LICENSE_KEY) { entitlement ->
            scope.launch(Dispatchers.IO) { runCatching { client?.setStoreEntitlement(entitlement) } }
        }
    } else {
        null
    }
    val purchases: StorePurchases? get() = play

    val images = ArtworkLoader(app, this)

    /** What the pages shown last have read. */
    val reads = org.jellyfesh.android.ui.data.PageReads()

    /** Which of the songs shown are favourites, where their list does not say so. */
    val hearts = org.jellyfesh.android.ui.data.Hearts(this)

    /** Whether something lies over the pages that Esc closes. */
    var covered = false
    val icons = IconSwitcher(app)
    val library = LibraryAccess(app, this)

    /** Android 17's Local Network permission, asked before connecting to a source the core calls local. */
    val localNetwork = LocalNetworkPermission(app)

    /** Android 8 and 9's storage permission, asked once before the first download (ADR-0025 §2). */
    val storage = StoragePermission(app)

    /** The opening animation over the window (ADR-0047). */
    val opening = Opening()

    /** Small things this device keeps of the app's looks. */
    private val looks by lazy { app.getSharedPreferences("appearance", android.content.Context.MODE_PRIVATE) }

    /** What the opening needs of the settings: the last start's copy until the core is up, then as they are. */
    val openingCopy: StateFlow<OpeningCopy> get() = _openingCopy
    private val _openingCopy by lazy { MutableStateFlow(OpeningCopy.of { looks.getString(it, null) }) }

    /** Whether the window is the mini player in picture-in-picture (ADR-0026 §4); MainActivity sets it. */
    val pictureInPicture = MutableStateFlow(false)

    /** Whether this device has picture-in-picture, Android's mini player (low-RAM devices have none). */
    val pictureInPictureSupported: Boolean = app.packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)

    /** Opens the mini player at once (the full bar's button); MainActivity sets it while it exists. */
    var miniPlayerOpener: (() -> Unit)? = null

    fun openMiniPlayer() {
        miniPlayerOpener?.invoke()
    }
    private var devices: DeviceWatcher? = null

    /** The network as Android reports it, told to the core (Auto quality, whether downloads wait). */
    private var network: NetworkWatcher? = null

    /** Starts the core on a background thread; views show a placeholder until it is ready. */
    fun start() {
        scope.launch(Dispatchers.IO) {
            val started = try {
                UniffiCoreClient.start(
                    context = app.applicationContext,
                    dataDir = File(app.filesDir, "core").path,
                    cacheDir = File(app.cacheDir, "core").path,
                    bundledPlugins = BundledPlugins.prepare(app),
                    distribution = distribution,
                    // The process may have started without its window (a media button, the system
                    // restarting the media service): the app resumes itself (ResumeOnLaunch).
                    resumeOnStart = false,
                    downloadsDir = defaultDownloadsDir(),
                )
            } catch (e: CoreException) {
                _startup.value = CoreStartup.Failed(e.message.orEmpty())
                return@launch
            } catch (e: UnsatisfiedLinkError) {
                _startup.value = CoreStartup.Failed(e.message.orEmpty())
                return@launch
            }
            // Before anything is fetched: the update check goes out soon after the start (docs/proxy.md).
            started.setSystemProxies(PhoneProxies::proxiesFor)
            language = LanguageSetting.inUse(app).also { started.setLanguage(it.core ?: "en") }
            bridge = MonotonicBridge(coreNow = started::monotonicNowNs, platformNow = System::nanoTime)
            // The core's word on source pictures goes straight to the artwork loader.
            store.artworkListener = images.covers::onReady
            store.attach(started)
            client = started
            _startup.value = CoreStartup.Ready
            withContext(Dispatchers.Main) {
                devices = DeviceWatcher(app) { send(Command.RefreshDevices) }.also { it.start() }
                network = NetworkWatcher(app) { send(it) }.also { it.start() }
                followAppIcon()
                keepForOpening()
                // What Google Play says about Pro, now that the core can hear it.
                play?.start()
                moveKeptAppearance()
                maybeResume()
            }
            send(Command.RefreshDevices)
            library.onCoreReady()
        }
    }

    /** The language the core was told last. */
    @Volatile
    private var language: AppLanguage? = null

    /** Tells the core the language the app is in, when it became another (ADR-0055): what sources tell people comes in it. */
    fun sayLanguage() {
        val core = client ?: return
        val now = LanguageSetting.inUse(app)
        if (now == language) return
        language = now
        runCatching { core.setLanguage(now.core ?: "en") }
    }

    /**
     * The Panel Material that v0.0.10's first builds kept on this device, moved to the core's
     * settings once (`Settings.panel_material`), then forgotten here. Main thread.
     */
    private fun moveKeptAppearance() {
        val kept = looks.getString("panel_material", null) ?: return
        val settings = store.state.value.settings
        PanelMaterial.moved(kept, settings.panelMaterial)?.let { send(Command.SetSettings(settings.copy(panelMaterial = it))) }
        looks.edit().remove("panel_material").apply()
    }

    /** When the process started (uptime), to tell a start for the window from one without it. */
    private val processStartMs: Long = android.os.Process.getStartUptimeMillis()

    /** Whether the process started for its window; null until the first window is created. */
    private var startedWithWindow: Boolean? = null
    private var resumeDecided = false

    /**
     * The activity's window was created ([uptimeMs]): the first one tells whether the process
     * started for it, which is a cold start and has the opening animation. Main thread.
     */
    fun windowCreated(uptimeMs: Long) {
        if (startedWithWindow == null) {
            val cold = ResumeOnLaunch.startedWithWindow(processStartMs, uptimeMs)
            startedWithWindow = cold
            if (cold) opening.start(openingCopy.value, systemNone = DeviceEffects.animationsRemoved(app), splash = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S)
        }
        maybeResume()
    }

    /**
     * Resume on Launch, once per process: Play when the process started for its window and the
     * restored queue has a song (the core starts with `resumeOnStart` false). Main thread.
     */
    private fun maybeResume() {
        if (resumeDecided) return
        val window = startedWithWindow ?: return
        val state = store.state.value
        if (!state.ready) return
        resumeDecided = true
        ResumeOnLaunch.command(state, window)?.let(::send)
    }

    /**
     * Where downloads go unless the person chose a folder (ADR-0025 §2): `Music/Jellyfesh` in shared
     * storage, which needs no all-files permission. The core shows it in Settings › Downloads.
     */
    @Suppress("DEPRECATION") // Only the shared Music folder's path; no file is opened here.
    private fun defaultDownloadsDir(): String =
        File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MUSIC), "Jellyfesh").path

    /**
     * For the screenshot test (app/src/test, docs/testing.md "Screenshots"): the views as a running
     * core would fill them, answered by [sample] (an invented library) while the core never starts.
     * The app never calls it.
     */
    internal fun showSampleWithoutCore(sample: CoreClient) {
        store.attach(sample)
        client = sample
        _startup.value = CoreStartup.Ready
    }

    /** Sends a command; 0 when the core is not running. */
    fun send(command: Command): Long = client?.send(command) ?: 0

    /** Commands whose failure the view that sent them shows: no message says it too. Main thread. */
    private val quiet = HashSet<Long>()

    /** Sends a command whose failure its view shows itself. */
    fun sendQuietly(command: Command): Long = send(command).also { if (it != 0L) quiet += it }

    /** Whether [id] was sent by [sendQuietly]; asked once, when it failed. */
    fun wasQuiet(id: Long): Boolean = quiet.remove(id)

    /** Now, on the clock the core stamps anchors with (see [MonotonicBridge]). */
    fun nowNs(): Long = bridge?.nowNs() ?: System.nanoTime()

    /** A frame time (`System.nanoTime` base) on the core's clock. */
    fun toCoreNs(platformNs: Long): Long = bridge?.toCore(platformNs) ?: platformNs

    /** A new ported `DisplayClock`, for one view tree. */
    fun newDrawClock(): DrawClock = PortDrawClock()

    /** Runs a synchronous core query on the IO dispatcher. */
    suspend fun <T> query(block: (CoreClient) -> T): QueryResult<T> = withContext(Dispatchers.IO) {
        val core = client ?: return@withContext QueryResult.Loading
        try {
            QueryResult.Ok(block(core))
        } catch (e: CoreException.NotAvailable) {
            QueryResult.NotAvailable(e.message.orEmpty())
        } catch (e: CoreException) {
            QueryResult.Failed(e.message.orEmpty())
        }
    }

    /** The next start opens by the settings as they are now, before the core can say them (ADR-0047 §4). */
    private fun keepForOpening() {
        scope.launch {
            store.state.map { OpeningCopy(it.settings) }.distinctUntilChanged().collect { copy ->
                _openingCopy.value = copy
                looks.edit().apply { copy.entries().forEach { (key, value) -> putString(key, value) } }.apply()
            }
        }
    }

    /** The launcher icon follows the app_icon setting (ADR-0017); the UI confirms before changing it. */
    private fun followAppIcon() {
        scope.launch {
            store.state.map { it.settings.appIcon }.distinctUntilChanged().collect { icons.apply(it) }
        }
    }
}
