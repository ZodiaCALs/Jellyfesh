package org.jellyfesh.android

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.os.Bundle
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.jellyfesh.android.playback.PlaybackService
import org.jellyfesh.android.system.LanguageSetting
import org.jellyfesh.android.system.PictureInPicture
import org.jellyfesh.android.system.SplashScreens
import org.jellyfesh.android.ui.AppRoot

/**
 * The one activity. It hosts the Compose UI and connects a Media3 controller while visible, which
 * binds [PlaybackService] so the session (notification, lock screen, buttons) exists whenever
 * playback starts from the UI.
 */
class MainActivity : ComponentActivity() {
    private var controller: ListenableFuture<MediaController>? = null

    /** The mini player as picture-in-picture (ADR-0026 §4), following the core's state. */
    private var pictureInPicture: PictureInPicture? = null
    private var pictureInPictureUpdates: Job? = null
    private val openMiniPlayer: () -> Unit = { pictureInPicture?.open() }

    /** Android's splash screen, which the opening animation starts from (ADR-0047). */
    private var splash: SplashScreens? = null

    private val app: JellyfeshApp get() = application as JellyfeshApp

    /** The language chosen in Settings, where the system does not keep it (before Android 13; ADR-0055). */
    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(newBase)
        LanguageSetting.override(newBase)?.let(::applyOverrideConfiguration)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        handle(intent)
        // Resume on Launch and the opening animation, when the process started for this window (ResumeOnLaunch).
        app.graph.windowCreated(android.os.SystemClock.uptimeMillis())
        splash = SplashScreens(this, app.graph.opening).also { it.handOver() }
        val pip = PictureInPicture(this)
        pictureInPicture = pip
        pictureInPictureUpdates = app.graph.scope.launch { app.graph.store.state.collect { pip.update(it) } }
        app.graph.miniPlayerOpener = openMiniPlayer
        app.graph.pictureInPicture.value = isInPictureInPictureMode
        setContent { AppRoot(app.graph, app.authRedirects) }
    }

    override fun onDestroy() {
        pictureInPictureUpdates?.cancel()
        pictureInPictureUpdates = null
        // A newer activity may already have set its own.
        if (app.graph.miniPlayerOpener === openMiniPlayer) app.graph.miniPlayerOpener = null
        super.onDestroy()
    }

    /** Before Android 12 the mini player opens here when the person leaves while music plays. */
    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        pictureInPicture?.onUserLeaveHint()
    }

    override fun onPictureInPictureModeChanged(isInPictureInPictureMode: Boolean, newConfig: Configuration) {
        super.onPictureInPictureModeChanged(isInPictureInPictureMode, newConfig)
        app.graph.pictureInPicture.value = isInPictureInPictureMode
    }

    override fun onStart() {
        super.onStart()
        controller = MediaController.Builder(this, SessionToken(this, ComponentName(this, PlaybackService::class.java))).buildAsync()
        splash?.follow(app.graph.openingCopy, app.graph.scope)
    }

    override fun onResume() {
        super.onResume()
        // A purchase may have completed while Jellyfesh was away (Play Billing's guidance).
        app.graph.purchases?.refresh()
    }

    override fun onStop() {
        controller?.let { MediaController.releaseFuture(it) }
        controller = null
        splash?.stop()
        super.onStop()
    }

    /** Any key ends the opening animation, and does what it does. */
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.action == KeyEvent.ACTION_DOWN) app.graph.opening.skip()
        return super.dispatchKeyEvent(event)
    }

    /** Esc closes what opened over a page, as Back does: a sheet, a dialog, the lyrics' menu, Now Playing. */
    override fun onKeyUp(keyCode: Int, event: KeyEvent): Boolean {
        if (keyCode != KeyEvent.KEYCODE_ESCAPE || event.isCanceled || !app.graph.covered) return super.onKeyUp(keyCode, event)
        onBackPressedDispatcher.onBackPressed()
        return true
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    /** OAuth redirects come back as `jellyfesh://auth?...`. */
    private fun handle(intent: Intent?) {
        val uri = intent?.data ?: return
        if (uri.scheme == "jellyfesh" && uri.host == "auth") app.authRedirects.tryEmit(uri.toString())
    }
}
