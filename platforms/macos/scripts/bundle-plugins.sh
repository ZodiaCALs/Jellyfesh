#!/usr/bin/env bash
# Copies the plugins the macOS app bundles into a folder (scripts/build.sh: Generated/Plugins,
# which the project copies into the app's Resources/Plugins):
#
#   bundle-plugins.sh PLUGINS_DIR OUT_DIR DISTRIBUTION
#
# PLUGINS_DIR holds the .jfpkg packages (dist/plugins, made by plugins/release.sh). The app bundles
# every one, the unofficial community plugins too (installed, and off until the person turns on
# Allow Unofficial Plugins), except the Mac App Store build (DISTRIBUTION app-store), which leaves
# out community.unofficial.* as App Review requires (ADR-0033 §1, ADR-0021 §4). OUT_DIR is made
# afresh, and empty when there are no packages. CI runs it with stand-in packages (ci.yml,
# packaging; tools/release/check_bundled_plugins.py).
#
# Written for the bash 3.2 that macOS ships.
set -euo pipefail

if [ $# -ne 3 ]; then
  sed -n '2,13p' "$0" >&2
  exit 2
fi
plugins_dir="$1"
out="$2"
distribution="$3"
case "$distribution" in
  source | direct | app-store) ;;
  *) echo "the distribution must be source, direct or app-store, not '$distribution'" >&2; exit 2 ;;
esac

rm -rf "$out"
mkdir -p "$out"
packages=""
if [ -d "$plugins_dir" ]; then
  packages="$(find "$plugins_dir" -maxdepth 1 -name '*.jfpkg' -type f | sort)"
fi
if [ -z "$packages" ]; then
  echo "note: no plugins in $plugins_dir (run plugins/release.sh first); building without bundled plugins" >&2
  exit 0
fi
printf '%s\n' "$packages" | while IFS= read -r package; do
  name="$(basename "$package")"
  if [ "$distribution" = app-store ]; then
    case "$name" in
      community.unofficial.*) echo "Mac App Store: not bundling $name"; continue ;;
    esac
  fi
  cp "$package" "$out/"
  echo "bundling $name"
done
