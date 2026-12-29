# Testing Jellyfesh

Three ways to test, from quickest to most complete. Everything the
automated checks play or show is generated during the run (sine tones,
solid-colour images, invented lyric lines), never real recordings.

## 1. Automated tests (any machine, including a cloud session)

```bash
cargo test --workspace
```

Unit, golden, property and end-to-end tests for every crate. Audio goes to
WAV files or a paced null output, so no sound card is needed. CI runs the
same on Linux, macOS and Windows, plus `fmt`, `clippy`, `cargo deny` and
`cargo xtask tokens --check`.

The apps and bindings have their own tests (CI runs all of them):

```bash
cargo xtask bindings --lang kotlin && gradle -p platforms/shared/kotlin test      # Kotlin bindings (JVM)
cargo build -p jf-ffi && dotnet test --project platforms/shared/csharp/Jellyfesh.Tests  # C# bindings (.NET 10)
dotnet test --solution platforms/windows/Jellyfesh.Portable.slnf                   # Windows view models
(cd platforms/android && ./gradlew :logic:test)                                    # Android logic (JVM)
platforms/macos/scripts/build.sh --test                                            # macOS app (needs Xcode)
(cd platforms/web && npm ci && npm run build && npm test && npm run test:e2e)     # Jellyfesh Web (Chromium)
```

Jellyfesh Web's build needs `wasm-bindgen-cli` and the plugin packages from
`plugins/release.sh` first; its end-to-end tests run the built app against
mock Subsonic and Jellyfin servers (`docs/web.md`, "Building and testing").

The core's v0.0.7 tests (`cargo test -p jf-core`) need nothing online either:
`tests/pro.rs` checks Pro codes (ADR-0032) against a list served by a local
server and signed with a key the test makes, on a test clock (entering a
code, every launch rule, the 14 days' grace, the switch, a request that
carries no code), store entitlements, Preview, store builds, the look from the
appearance test plugin, the update check against a local releases list and
resuming on launch; `tests/ai_lyrics.rs` makes lyrics with the maker test
plugin, on this device (a recogniser in the test hears the same invented
words in any generated tone; the "speech model" is a few invented bytes,
downloaded from a local server and verified by their SHA-1) and online (a
local server answers with invented words, after consent); `tests/discover.rs`
covers Discover pages, details, comments, the library's page and quality
labels (tones written with tags in the test, 16-bit and 24-bit/96 kHz) and
source pictures that need a header. `cargo test -p jf-licence -p
jf-licence-tool` checks codes, the signed list and the check's rules on
explicit times, licence keys and the owner's tool with key pairs the tests
make, and the golden vectors in `tests/contract/pro-codes.json` (made with
the fixed **test** seed `[7; 32]`; `UPDATE_GOLDEN=1` rewrites them), which
the control panel's tests in `platforms/web` read too; no release key is in the
repository. `cargo test -p jf-web --test pro` runs the same launches through
the core and through jf-web and compares them step by step. `cargo test -p jf-speech
--features whisper` needs CMake and libclang, as does building `jf-ffi`,
which includes whisper.cpp (except on Windows on Arm).

The official plugins' tests (`cargo test -p jf-subsonic -p jf-jellyfin
-p jf-qqmusic -p jf-spotify -p jf-netease`) run each plugin in the real host
against a mock server; the online services' mocks are written from their
documentation (or, for NetEase, from what its official client sends) with
invented data, and stand in for services these tests never reach.

The community plugins' tests (`cargo test -p jf-community-netease
-p jf-community-qqmusic -p jf-community-common -p jf-community-testsupport`)
run their `mock-service` builds the same way, installed unsigned as
community plugins, against mocks of the services' web interfaces written
from the author's understanding of them, with invented data
(`plugins/community/README.md`).

### Screenshots

CI keeps pictures of the apps it cannot show anywhere else, as artifacts of
the `CI` workflow; `gh run download <run id> -n <artifact>` fetches one.
Every picture whose name ends in `-sample-data` shows an invented library
(the web mock servers' artists, albums and lyrics and four more albums;
generated tones and gradient covers), never anyone's music, and each folder
has a README that says so.

| Artifact | Made by | What it shows |
| --- | --- | --- |
| `macos-screenshots-sample-data` | `platforms/macos/Tests/ScreenshotTests.swift` (the unit tests, with `TEST_RUNNER_JF_SNAPSHOT_DIR` set) | The main window's RootView in a window styled as the app's: Now Playing with every pane, backdrop and appearance, short and narrow windows, long names and a look's largest type; the pages under the player bar and the capsule. The window server draws them, materials included. `real-window*.png` is the test host's own window, pictured first; `diagnostics.txt` (also in the job's log) has both windows' title bars, safe areas and least sizes, the least sizes SwiftUI gives RootView and its parts, and where Now Playing's Library button, views control, mini player button and dock landed as the views report it (`NowPlayingFrames`), with whether each is inside the window, clear of the title bar and the traffic lights (the test fails when one is not), and drawn in the picture. |
| `macos-26-screenshots-sample-data` | The same test in the "macOS app on macOS 26" job: a `macos-26` runner and its default Xcode 26 | The app's own window as macOS 26 draws a build made with Xcode 26, the only SDK that compiles the app's Liquid Glass (the dock, the scrubber thumb, the player bar and the capsule): with nothing playing, with the sample song under the player bar and on Now Playing. The test's own window is left out there: on macOS 26 it widens pass after pass until AppKit ends the test host, which the app's window does not. |
| `windows-screenshots-sample-data` | `Jellyfesh.exe --smoke-test` with `JF_SMOKE_SCREENSHOTS` and `JF_SMOKE_MUSIC` (`platforms/windows/scripts/smoke-test.ps1 -Screenshots -SampleMusic`) | Every place, the player bar, an album, Now Playing's panes light and dark and the phone layout, as RenderTargetBitmap draws the window's XAML (without Mica, flyouts and tooltips); from v0.1.2 also the lyrics' states, the layouts, the guides, the opening animation and every mini player, most of them taken from the screen, once more in Japanese with 130 % text (`ja-*`), and one start as a person has it (`start-*`), which fails when Enter in the welcome guide opens a browser. The sample music comes from `tools/screenshots/sample-music.mjs` and plays to a null output (`JELLYFESH_NULL_OUTPUT=1`). |
| `android-screenshots-sample-data` | `platforms/android/app/src/test/kotlin/org/jellyfesh/android/ScreenshotTest.kt` (`./gradlew :app:testDebugUnitTest -Pjellyfesh.screenshots=<folder>`) | The whole app on a phone and on a wide window, light and dark, drawn by Robolectric's native graphics (Roborazzi) on the JVM. |

The Linux app and Jellyfesh Web run here: the web's own screenshots are
`JF_SCREENSHOTS=1 npx playwright test screenshots` (`docs/web.md`), and the
Linux app runs under Xvfb.

Where artifacts cannot be downloaded, a run by hand can print small copies
of chosen pictures of the Mac, Windows and Android apps into the job's log,
which the GitHub API serves as text (`tools/ci/pictures.py`), and can build
only the jobs it names:

```bash
gh workflow run ci.yml --ref <branch> -f jobs=windows-smoke -f pictures='home*,now-playing*'
gh api repos/OWNER/REPO/actions/jobs/<job id>/logs > job.log
python3 tools/ci/pictures.py read job.log pictures/
```

### How quickly the apps switch

ADR-0045 measured switching where it can run:
* **Jellyfesh Web:** `npx playwright test switching` prints how long each
  place and Now Playing take to arrive, measured in the page; the test fails
  only past generous budgets (1.5 s for a place, 2 s for Now Playing).
* **Linux:** with `JELLYFESH_FRAME_TIMES=1`, the app writes every frame of
  its main window to standard error, `jf-frame <start> <took> <gap>` in µs
  (how long GTK took for the frame, and the gap since the frame before), and
  `jf-mark <time> <what>` where each switch starts (a place, Now Playing
  opening or closing, a pane). Drive it with the `show` action (`gapplication
  action org.jellyfesh.Jellyfesh show "'albums'"`) and compare the frames
  after each mark. Under Xvfb GTK draws with software GL, so compare builds
  run one after the other on the same machine rather than absolute times.
* **Windows** (v0.1.1 hotfix): every start writes `timing:` lines to
  `app.log` (milliseconds since the process started: the core's start, the
  window's build and the core's first state, the window shown, its first
  frame), and `Jellyfesh.exe --smoke-test` adds Home's first content, each
  page it opens (built, loaded, its content, drawn), the covers each step
  asked for and, with `JF_SMOKE_TIMING=1`, playing and Now Playing
  (`Shell/Timing.cs`, `Shell/SmokeTest.cs`). `scripts/smoke-test.ps1` prints
  them after each run, and with `-SampleMusic` starts the app a second time
  on the same folders, a start with a library. CI runners differ about
  twofold in speed, so compare builds timed in one job (docs/windows.md,
  "How quickly it starts").

## 2. The real audio-device path without a sound card (cloud, CI)

```bash
cargo build --release -p jf-cli
tools/cloud-audio-check/run.sh
```

The script starts a private PulseAudio server with a virtual 48 kHz
speaker, points ALSA at it for `jf` only, plays generated albums through
`jf play` (cpal → ALSA → PulseAudio, the same path as on a desktop), records
the speaker and checks the recording:

* **gapless:** a continuous sine split into three FLAC, MP3 and Vorbis
  tracks must come out as one unbroken sine;
* **dropouts and pitch:** no silence inside the tone; 1000 Hz after
  resampling from 44.1 kHz;
* **start and end:** how much audio is lost when playback starts and when
  the queue ends;
* **lyric sync:** `jf play --lyrics` runs in a pseudo-terminal while the
  speaker is read on the same clock; every line must appear within 30 ms of
  its own tone being heard.

It needs Linux with `pulseaudio pulseaudio-utils libasound2-plugins flac
lame vorbis-tools python3`, changes nothing outside a temporary folder, and
takes about a minute. CI runs it as the `audio` job.

To listen yourself in a cloud session, render to a file and download it:
`jf play <files or folder> --out render.wav`.

## 3. On your own computer, by ear

What a machine with real speakers or headphones adds: device latency, pause
and resume, Bluetooth and USB devices, and your own music. The checklist is
in the v0.0.1 notes: [`releases/v0.0.1.md`](releases/v0.0.1.md) ("Try it").
When something is wrong, send the OS, the output device and a log:
`jf -vv play "<album>" 2> jf-log.txt`.
