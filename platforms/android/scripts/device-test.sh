#!/usr/bin/env bash
# Runs the tests that need Android itself (app/src/androidTest) on an emulator: the app with its real core on a real
# system. CI does it after the APK is built; on a machine of your own with an emulator or a phone connected,
# `./gradlew -Pjellyfesh.distribution=direct :app:connectedDebugAndroidTest` is all of it.
#
#   platforms/android/scripts/device-test.sh
#
# Needs ANDROID_HOME with sdkmanager, the core's libraries in core-bindings/src/main/jniLibs (scripts/build.sh puts them
# there), and a processor that runs virtual machines (/dev/kvm).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
android="$(cd "$here/.." && pwd)"
sdk="${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
image="${JF_EMULATOR_IMAGE:-system-images;android-36;google_apis;x86_64}"
log="${RUNNER_TEMP:-/tmp}/emulator.log"

note() { printf '\n==> %s\n' "$*"; }

if [ -e /dev/kvm ] && [ ! -w /dev/kvm ]; then
    echo 'KERNEL=="kvm", GROUP="kvm", MODE="0666", OPTIONS+="static_node=kvm"' | sudo tee /etc/udev/rules.d/99-kvm4all.rules > /dev/null
    sudo udevadm control --reload-rules
    sudo udevadm trigger --name-match=kvm
    sleep 2
fi
[ -w /dev/kvm ] || { echo "error: no /dev/kvm to run an emulator with" >&2; exit 1; }

sdkmanager="$(command -v sdkmanager || echo "$sdk/cmdline-tools/latest/bin/sdkmanager")"
avdmanager="$(dirname "$sdkmanager")/avdmanager"
note "The emulator and $image"
yes 2> /dev/null | "$sdkmanager" --licenses > /dev/null 2>&1 || true
"$sdkmanager" --install emulator platform-tools "$image" > /dev/null
export PATH="$sdk/platform-tools:$sdk/emulator:$PATH"
echo no | "$avdmanager" create avd --force --name jellyfesh --package "$image" --device pixel_6 > /dev/null
df -h "$HOME" | tail -1

note "Starting it"
emulator -avd jellyfesh -no-window -no-audio -no-boot-anim -no-snapshot -no-metrics -gpu swiftshader_indirect \
    -camera-back none -camera-front none -memory 4096 -cores 4 > "$log" 2>&1 &
emulator=$!
trap 'adb emu kill > /dev/null 2>&1 || true; wait "$emulator" 2> /dev/null || true' EXIT
booted=false
for _ in $(seq 1 180); do
    if ! kill -0 "$emulator" 2> /dev/null; then break; fi
    if [ "$(adb shell getprop sys.boot_completed 2> /dev/null | tr -d '\r')" = 1 ]; then booted=true; break; fi
    sleep 2
done
if ! $booted; then
    tail -40 "$log"
    echo "error: the emulator did not start" >&2
    exit 1
fi
adb shell input keyevent 82 || true
adb logcat -c || true

# What the emulator's network says, before anything of Jellyfesh runs on it: a failure below is then read rightly.
note "Its network"
for host in api.github.com huggingface.co; do
    echo "here: $host is $(getent ahosts "$host" | awk '{print $1}' | sort -u | tr '\n' ' '), https $(curl -s -o /dev/null -w '%{http_code}' --max-time 20 "https://$host/" || true)"
    echo "there: $(adb shell "ping -c 1 -W 5 $host | head -2 | tr '\n' ' '; nc -w 5 $host 443 < /dev/null > /dev/null 2>&1; echo \"a connection at 443: \$?\"" | tr -d '\r' || true)"
done
adb shell "ip route show table all | grep default | head -4; getprop | grep -i 'dns\|proxy' | head -6" | tr -d '\r' || true

note "The tests"
code=0
(cd "$android" && ./gradlew --no-daemon -Pjellyfesh.skipCargo=true -Pjellyfesh.distribution=direct :app:connectedDebugAndroidTest) || code=$?

note "What they said"
adb logcat -d -v raw -s JfDevice:I || true
if [ "$code" -ne 0 ]; then
    adb logcat -d -s AndroidRuntime:E TestRunner:E jellyfesh:W RustStdoutStderr:W | tail -120 || true
fi
exit "$code"
