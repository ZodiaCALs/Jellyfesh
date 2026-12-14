#!/usr/bin/env bash
# Signs an APK as an unofficial build: with a key made here for this one build and thrown away,
# never with a key that could pass for Jellyfesh's own (docs/android.md, docs/github.md).
#
#   platforms/android/scripts/sign-unofficial.sh UNSIGNED.apk OUT.apk
#
# release.yml uses it when the Android release keystore's secrets are not set (the owner's
# decision of 2026-12-14, "make android release unofficial for now"); CI runs it on every push so
# the release's path stays tested. Needs keytool (a JDK), openssl and apksigner ($APKSIGNER, else
# on PATH). Android installs an update only over an app signed with the same key, so a later APK
# can't install over one signed here.
set -euo pipefail
if [ "$#" -ne 2 ]; then
  echo "usage: platforms/android/scripts/sign-unofficial.sh UNSIGNED.apk OUT.apk" >&2
  exit 2
fi
in=$1
out=$2
[ -f "$in" ] || { echo "sign-unofficial: no APK at $in" >&2; exit 1; }
apksigner=${APKSIGNER:-apksigner}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
keystore="$work/unofficial.p12"
UNOFFICIAL_PASSWORD=$(openssl rand -hex 32)
export UNOFFICIAL_PASSWORD
if [ -n "${GITHUB_ACTIONS:-}" ]; then echo "::add-mask::$UNOFFICIAL_PASSWORD"; fi

keytool -genkeypair -keystore "$keystore" -storetype PKCS12 -alias unofficial \
  -keyalg RSA -keysize 3072 -validity 10000 \
  -dname "CN=Jellyfesh unofficial build, OU=Not signed by Jellyfesh, O=Unofficial" \
  -storepass:env UNOFFICIAL_PASSWORD -keypass:env UNOFFICIAL_PASSWORD
# No v4 signature: its .idsig file serves incremental installs from a computer, not a download.
"$apksigner" sign --ks "$keystore" --ks-pass env:UNOFFICIAL_PASSWORD \
  --ks-key-alias unofficial --key-pass env:UNOFFICIAL_PASSWORD --v4-signing-enabled false \
  --out "$out" "$in"
"$apksigner" verify --print-certs "$out"
echo "sign-unofficial: wrote $out, an unofficial build signed with a key that is now gone"
