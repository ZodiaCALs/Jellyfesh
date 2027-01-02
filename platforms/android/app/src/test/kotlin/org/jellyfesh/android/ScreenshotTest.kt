package org.jellyfesh.android

import android.app.Application
import android.content.ComponentName
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.RoborazziTaskType
import com.github.takahirom.roborazzi.captureScreenRoboImage
import java.io.File
import java.time.Duration
import kotlinx.coroutines.flow.MutableSharedFlow
import org.jellyfesh.android.system.GlassTier
import org.jellyfesh.android.ui.AppRoot
import org.jellyfesh.android.ui.opening.OpeningCover
import org.jellyfesh.android.ui.theme.JfEffects
import org.jellyfesh.android.ui.theme.JfTheme
import org.jellyfesh.logic.core.CodeError
import org.jellyfesh.logic.core.CodeState
import org.jellyfesh.logic.core.CollectionLoadingUpdate
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.HomeLayout
import org.jellyfesh.logic.core.ListNotice
import org.jellyfesh.logic.core.MiniPlayerLayout
import org.jellyfesh.logic.core.MiniPlayerSettings
import org.jellyfesh.logic.core.Navigation
import org.jellyfesh.logic.core.ProCodeStatus
import org.jellyfesh.logic.core.ProSignIn
import org.jellyfesh.logic.core.ProSnapshot
import org.jellyfesh.logic.core.ProSource
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.nav.NavState
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.SettingsSection
import org.jellyfesh.logic.nav.Tab
import org.jellyfesh.logic.opening.OpeningRun
import org.jellyfesh.logic.player.NowPlayingPanel
import org.jellyfesh.logic.settings.AppIcons
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowChoreographer

/**
 * Screenshots for CI (docs/testing.md, "Screenshots"): the whole app (AppRoot) drawn by Robolectric's
 * native graphics on the JVM, on a phone and on a wide window, light and dark, with an invented
 * library (the same artists, albums and lyrics as the other apps' screenshots; gradient covers made
 * here) answered by [SampleLibrary] while the core never starts. Each picture's name ends in
 * "-sample-data". Only with `-Pjellyfesh.screenshots=<folder>` (app/build.gradle.kts), which says
 * where the pictures go; otherwise skipped.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class)
@OptIn(ExperimentalRoborazziApi::class)
class ScreenshotTest {
    private data class Shot(
        val name: String,
        val qualifiers: String,
        val nav: NavState,
        val state: SampleState = SampleState(),
        /** The opening animation over the window, this long after it started; else it is not there. */
        val openingMs: Int? = null,
        /** The window is the mini player's, in picture-in-picture. */
        val mini: Boolean = false,
        /** What the core says once the window is there. */
        val says: CoreEvent? = null,
    )

    @Test
    fun screens() {
        val folder = System.getProperty(FOLDER_PROPERTY)?.takeIf { it.isNotBlank() }?.let(::File)
        assumeTrue("screenshots only with -P$FOLDER_PROPERTY=<folder>", folder != null)
        val out = folder!!.apply { mkdirs() }
        val app = ApplicationProvider.getApplicationContext<Application>()
        shadowOf(app.packageManager).addActivityIfNotPresent(ComponentName(app, ComponentActivity::class.java))
        val options = RoborazziOptions(taskType = RoborazziTaskType.Record)
        // Frames come as the time passes here. Else each one is there as soon as it is asked for, and a page where something
        // goes on for ever (the bars of the song that plays) never lets go of the looper.
        ShadowChoreographer.setPaused(true)
        ShadowChoreographer.setFrameDelay(Duration.ofMillis(FRAME_MS))
        // An empty window first, before anything of the app runs: Robolectric's native code looks up its Java classes at the
        // first picture, and has ended the process there ("JniConstants: Class not found") while the app's threads were at work.
        val first = File(app.cacheDir, "first.png")
        Robolectric.buildActivity(ComponentActivity::class.java).setup().also { empty ->
            settle(1)
            captureScreenRoboImage(first, options)
            empty.pause().stop().destroy()
        }
        System.err.println("an empty window was drawn")
        val graph = AppGraph(app)
        val sample = SampleLibrary(File(app.cacheDir, "sample-media"), graph::nowNs)

        val library = Screen.Library()
        val album = Screen.Album(1, SampleLibrary.ALBUMS[0].title)
        val lyrics = NavState(nowPlayingOpen = true, nowPlayingPanel = NowPlayingPanel.Lyrics)
        val shots = listOf(
            Shot("now-playing-phone-light", "$PHONE-notnight-xhdpi", NavState(nowPlayingOpen = true)),
            Shot("now-playing-phone-dark", "$PHONE-night-xhdpi", NavState(nowPlayingOpen = true)),
            Shot("home-phone-light", "$PHONE-notnight-xhdpi", NavState()),
            Shot("albums-phone-dark", "$PHONE-night-xhdpi", NavState(tab = Tab.Library)),
            Shot("album-phone-light", "$PHONE-notnight-xhdpi", stacked(Tab.Library, library, album)),
            Shot("settings-phone-light", "$PHONE-notnight-xhdpi", NavState(tab = Tab.Settings)),
            Shot("now-playing-wide-light", "$WIDE-notnight-hdpi", NavState(nowPlayingOpen = true)),
            Shot("now-playing-wide-dark", "$WIDE-night-hdpi", NavState(nowPlayingOpen = true)),
            Shot("home-wide-light", "$WIDE-notnight-hdpi", NavState()),
            Shot("albums-wide-light", "$WIDE-notnight-hdpi", NavState(tab = Tab.Library)),
            Shot("album-wide-dark", "$WIDE-night-hdpi", stacked(Tab.Library, library, album)),
            Shot("settings-wide-dark", "$WIDE-night-hdpi", NavState(tab = Tab.Settings)),
            // The middle of a word in a line that wraps, with its translation; then Kana with a romanization,
            // and the two pauses: a short one keeps the line just sung, a long one dims it.
            Shot("lyrics-word-phone-light", "$PHONE-notnight-xhdpi", lyrics, sungTo(3_130)),
            Shot("lyrics-word-phone-dark", "$PHONE-night-xhdpi", lyrics, sungTo(3_130)),
            Shot("lyrics-word-wide-light", "$WIDE-notnight-hdpi", lyrics, sungTo(3_130)),
            Shot("lyrics-word-wide-dark", "$WIDE-night-hdpi", lyrics, sungTo(3_130)),
            Shot("lyrics-kana-phone-light", "$PHONE-notnight-xhdpi", lyrics, sungTo(7_300)),
            Shot("lyrics-gap-phone-light", "$PHONE-notnight-xhdpi", lyrics, sungTo(23_000)),
            Shot("lyrics-long-gap-phone-dark", "$PHONE-night-xhdpi", lyrics, sungTo(40_000)),
            // Without Gradual Change (ADR-0051): a sharp edge in the word, and less of the pane fades.
            Shot("lyrics-sharp-phone-light", "$PHONE-notnight-xhdpi", lyrics, sungTo(3_130) { copy(lyricsGradual = false) }),
            // The lyrics bar with a line longer than its column, above the capsule and in the full bar.
            Shot("lyrics-bar-phone-light", "$PHONE-notnight-xhdpi", NavState(), sungTo(3_130) { copy(showLyricsBar = true) }),
            Shot("lyrics-bar-wide-dark", "$WIDE-night-hdpi", NavState(), sungTo(3_130) { copy(showLyricsBar = true) }),
            // The other page layouts (ADR-0050): the top bar, as icons where its names do not fit, the icon rail,
            // and Home in columns of small rows.
            Shot("top-bar-wide-light", "$WIDE-notnight-hdpi", NavState(), laidOut(Navigation.TopBar)),
            Shot("top-bar-search-wide-dark", "$WIDE-night-hdpi", NavState(tab = Tab.Search), laidOut(Navigation.TopBar)),
            Shot("top-bar-narrow-light", "$TABLET-notnight-hdpi", NavState(tab = Tab.Library), laidOut(Navigation.TopBar)),
            Shot("rail-wide-light", "$WIDE-notnight-hdpi", NavState(tab = Tab.Library), laidOut(Navigation.Rail)),
            Shot("rail-wide-dark", "$WIDE-night-hdpi", NavState(), laidOut(Navigation.Rail)),
            Shot("home-compact-phone-light", "$PHONE-notnight-xhdpi", NavState(), laidOut(home = HomeLayout.Compact)),
            Shot("home-compact-phone-dark", "$PHONE-night-xhdpi", NavState(), laidOut(home = HomeLayout.Compact)),
            Shot("home-compact-wide-light", "$WIDE-notnight-hdpi", NavState(), laidOut(home = HomeLayout.Compact)),
            Shot("home-compact-top-bar-wide-dark", "$WIDE-night-hdpi", NavState(), laidOut(Navigation.TopBar, HomeLayout.Compact)),
            // The plugin guide's first page, as it opens by itself once the welcome guide has been seen (ADR-0048).
            Shot("plugin-guide-phone-light", "$PHONE-notnight-xhdpi", NavState(), SampleState(settings = Settings(welcomeSeen = true))),
            Shot("plugin-guide-wide-dark", "$WIDE-night-hdpi", NavState(), SampleState(settings = Settings(welcomeSeen = true))),
            // The offer to sign this device in (ADR-0054): by itself, when Pro waits for it, when it failed, and in Settings.
            Shot("sign-in-offer-phone-light", "$PHONE-notnight-xhdpi", NavState(), offered()),
            Shot("sign-in-offer-phone-dark", "$PHONE-night-xhdpi", NavState(), offered()),
            Shot("sign-in-needed-phone-light", "$PHONE-notnight-xhdpi", NavState(), offered { copy(needed = true) }),
            Shot("sign-in-error-phone-dark", "$PHONE-night-xhdpi", NavState(), offered { copy(error = CodeError.Limit, devicesInUse = 3) }),
            Shot("settings-pro-sign-in-phone-light", "$PHONE-notnight-xhdpi", stacked(Tab.Settings, Screen.Settings(SettingsSection.Extensions)), offered { copy(prompt = false) }),
            // The opening animation (ADR-0047) while it draws, once all of it is there, and as it lets the window through.
            Shot("opening-drawing-phone-light", "$PHONE-notnight-xhdpi", NavState(), openingMs = 480),
            Shot("opening-phone-light", "$PHONE-notnight-xhdpi", NavState(), openingMs = 1_100),
            Shot("opening-phone-dark", "$PHONE-night-xhdpi", NavState(), openingMs = 1_100),
            Shot("opening-wide-light", "$WIDE-notnight-hdpi", NavState(), openingMs = 1_100),
            Shot("opening-leaving-phone-light", "$PHONE-notnight-xhdpi", NavState(), openingMs = 1_380),
            // The mini player (ADR-0049) at the sizes a phone gives its layouts: the Card beside its lines, and the Cover.
            Shot("mini-card-light", "$CARD-notnight-xxhdpi", NavState(), inMini(MiniPlayerLayout.Card), mini = true),
            Shot("mini-card-dark", "$CARD-night-xxhdpi", NavState(), inMini(MiniPlayerLayout.Card), mini = true),
            Shot("mini-cover-light", "$COVER-notnight-xxhdpi", NavState(), inMini(MiniPlayerLayout.Cover), mini = true),
            // A source's long list whose service is busy (ADR-0053): while it waits, and once it was left.
            Shot("busy-source-phone-light", "$PHONE-notnight-xhdpi", NavState(), says = gathered(done = false)),
            Shot("busy-source-left-phone-dark", "$PHONE-night-xhdpi", NavState(), says = gathered(done = true)),
            Shot("busy-source-left-wide-light", "$WIDE-notnight-hdpi", NavState(), says = gathered(done = true)),
            Shot("settings-pro-sign-in-phone-dark", "$PHONE-night-xhdpi", stacked(Tab.Settings, Screen.Settings(SettingsSection.Extensions)), offered { copy(prompt = false, needed = true) }),
        ) + SettingsSection.entries.drop(1).flatMap { section ->
            val name = "settings-${section.name.lowercase()}"
            listOf(
                Shot("$name-phone-light", "$PHONE-notnight-xhdpi", stacked(Tab.Settings, Screen.Settings(section))),
                Shot("$name-wide-dark", "$WIDE-night-hdpi", stacked(Tab.Settings, Screen.Settings(section))),
            )
        }
        val watch = Watch(Thread.currentThread())
        var taken = 0
        for (shot in shots) {
            watch.takes(shot.name)
            try {
                RuntimeEnvironment.setQualifiers(shot.qualifiers)
                graph.nav.value = shot.nav
                graph.pictureInPicture.value = shot.mini
                sample.state = shot.state
                graph.showSampleWithoutCore(sample)
                val controller = Robolectric.buildActivity(ComponentActivity::class.java).setup()
                controller.get().setContent {
                    AppRoot(graph, MutableSharedFlow())
                    shot.openingMs?.let { ms ->
                        JfTheme(null, isSystemInDarkTheme(), JfEffects(GlassTier.Solid)) {
                            OpeningCover(OpeningRun(1, AppIcons.AUTOMATIC, still = false), onTouch = {}, onEnd = {}, atMs = ms)
                        }
                    }
                }
                settle()
                shot.says?.let {
                    sample.say(it)
                    settle()
                }
                // Nothing is drawn here but for a picture, and a list lays out its rows when it is drawn: the first one lets
                // them come, with their covers and their bars.
                captureScreenRoboImage(first, options)
                settle()
                captureScreenRoboImage(File(out, "${shot.name}-sample-data.png"), options)
                controller.pause().stop().destroy()
                taken++
            } catch (e: Throwable) {
                System.err.println("screenshot ${shot.name} failed: $e")
                e.printStackTrace()
            }
        }
        watch.ends()
        File(out, "README.md").writeText(README)
        assertTrue("no screenshot could be taken", taken > 0)
    }

    /**
     * Says how long each picture took, and ends the whole test when one takes longer than [LIMIT_S]: a page that never
     * comes to rest holds its thread for good, which a test's own time limit cannot end. First it says where that [thread] is.
     */
    private class Watch(private val thread: Thread) {
        private var shot = ""
        private var since = 0L

        init {
            kotlin.concurrent.thread(isDaemon = true, name = "screenshot-watch") {
                while (true) {
                    Thread.sleep(1_000)
                    val (name, seconds) = now()
                    if (name.isEmpty() || seconds < LIMIT_S) continue
                    repeat(STACKS) { at ->
                        val stack = thread.stackTrace.joinToString("\n") { "    at $it" }
                        System.err.println("screenshot $name is not done after ${seconds.toInt()} s (${at + 1} of $STACKS); ${thread.state}:\n$stack")
                        Thread.sleep(2_000)
                    }
                    Runtime.getRuntime().halt(STUCK)
                }
            }
        }

        fun takes(name: String) {
            ends()
            System.err.println("screenshot $name")
            synchronized(this) {
                shot = name
                since = System.nanoTime()
            }
        }

        fun ends() {
            val (name, seconds) = now()
            if (name.isNotEmpty()) System.err.println("screenshot $name was taken in %.1f s".format(seconds))
            synchronized(this) { shot = "" }
        }

        private fun now(): Pair<String, Double> = synchronized(this) { shot to (System.nanoTime() - since) / 1e9 }

        private companion object {
            /** A picture takes about two seconds on a machine of CI, the first one some more. */
            const val LIMIT_S = 120
            const val STACKS = 6
            const val STUCK = 3
        }
    }

    /** Lets pictures decode off the main thread, and frames, animations and their results run on it. */
    private fun settle(times: Int = 15) {
        val looper = shadowOf(Looper.getMainLooper())
        repeat(times) {
            Thread.sleep(40)
            repeat(6) { looper.idleFor(Duration.ofMillis(FRAME_MS)) }
        }
    }

    private fun stacked(tab: Tab, vararg screens: Screen): NavState {
        val base = NavState(tab = tab)
        return base.copy(stacks = base.stacks + (tab to screens.toList()))
    }

    /** The page layouts of Settings › Appearance › Layout. */
    private fun laidOut(navigation: Navigation = Navigation.Sidebar, home: HomeLayout = HomeLayout.Shelves) =
        SampleState(settings = Settings(welcomeSeen = true, pluginGuideSeen = true, navigation = navigation, homeLayout = home))

    /** A device whose Pro code was entered before codes signed devices in, and the offer to do that now. */
    private fun offered(offer: ProSignIn.() -> ProSignIn = { this }): SampleState {
        val signIn = ProSignIn(1_798_761_600_000, needed = false, prompt = true, signingIn = false, error = null, devicesInUse = null, codeNeeded = false).offer()
        val state = if (signIn.needed) CodeState.Paused else CodeState.On
        val code = ProCodeStatus("7KQ2M", state, System.currentTimeMillis(), null, null, true)
        val source = if (signIn.needed) ProSource.None else ProSource.Code(code.suffix)
        return SampleState(more = { it.copy(pro = ProSnapshot.Inactive.copy(version = 1, active = !signIn.needed, source = source, code = code, signsIn = true, signIn = signIn)) })
    }

    /** The song timed word by word, paused there: the picture is the same however long it takes to draw. */
    private fun sungTo(positionMs: Long, change: Settings.() -> Settings = { this }) =
        SampleState(SampleLyrics.byWord, positionMs, playing = false).let { it.copy(settings = it.settings.change()) }

    /** 340 of a list's 1,200 songs came before its service was busy. */
    private fun gathered(done: Boolean) =
        CoreEvent.CollectionLoading(CollectionLoadingUpdate(4, 340, 1_200, 10_000, done, capped = false, notice = ListNotice.Busy("Example Source")))

    /** The mini player while the song is sung word by word. */
    private fun inMini(layout: MiniPlayerLayout) = sungTo(3_130) { copy(showLyricsBar = true, miniPlayer = MiniPlayerSettings(androidPip = true, layout = layout)) }

    companion object {
        const val FOLDER_PROPERTY = "jellyfesh.screenshots"
        private const val FRAME_MS = 17L
        private const val PHONE = "w411dp-h891dp-port"
        private const val WIDE = "w1280dp-h800dp-land"
        private const val TABLET = "w800dp-h1280dp-port"

        // Android's own windows on a phone: 108 dp high at 2.39 to 1, and a square.
        private const val CARD = "w258dp-h108dp-land"
        private const val COVER = "w156dp-h156dp-port"
        private const val README = "# Android screenshots (sample data)\n\n" +
            "Made by app/src/test/kotlin/org/jellyfesh/android/ScreenshotTest.kt in CI: the app drawn by Robolectric's " +
            "native graphics on the JVM, with an invented library (made-up names and lyrics, generated gradient covers, " +
            "no core). Every picture's name ends in -sample-data.\n"
    }
}
