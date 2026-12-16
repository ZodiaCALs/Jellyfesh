#!/usr/bin/env bash
# Packs the direct download's app as an installer package, Jellyfesh-<version>-macOS.pkg (ADR-0042,
# docs/install.md), whose steps show the guide and let the person choose where Jellyfesh goes:
#
#   * Introduction, Read Me and Summary: installer/resources/<language>.lproj/welcome.html,
#     readme.html and conclusion.html (tools/release/install_guide.py), in English, Japanese and
#     both Chinese; no licence to accept while the legal texts are drafts;
#   * Destination Select: Install for me only (~/Applications) or Install for all users of this
#     computer (/Applications); Customize's Location column for another folder
#     (installer/distribution.xml).
#
#   platforms/macos/scripts/package-pkg.sh APP OUT.pkg
#
# Signed with JF_MACOS_INSTALLER_IDENTITY, a "Developer ID Installer" identity (scripts/keychain.sh
# finds it from APPLE_DEVELOPER_ID_INSTALLER_P12; JF_MACOS_KEYCHAIN names its keychain). Without one
# the package is unsigned and says so in a GitHub Actions notice; scripts/notarize.sh notarizes a
# signed one. The Installer never relocates the app onto another copy of Jellyfesh it finds
# (BundleIsRelocatable off), so it goes where the person chose.
#
# Written for the bash 3.2 that macOS ships.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
macos="$(cd "$here/.." && pwd)"
app="${1:-}"
pkg="${2:-}"
if [ -z "$app" ] || [ -z "$pkg" ]; then
  sed -n '2,24p' "$0"
  exit 2
fi
if [ ! -d "$app" ]; then
  echo "package-pkg.sh: no app at $app" >&2
  exit 2
fi
version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/root" "$work/packages"
ditto "$app" "$work/root/Jellyfesh.app"

# The component: Jellyfesh.app into the chosen domain's Applications folder.
pkgbuild --analyze --root "$work/root" "$work/components.plist"
plutil -replace 0.BundleIsRelocatable -bool NO "$work/components.plist"
pkgbuild --root "$work/root" --component-plist "$work/components.plist" \
  --identifier org.jellyfesh.Jellyfesh --version "$version" --install-location /Applications \
  "$work/packages/Jellyfesh.pkg"
sed "s/{version}/$version/g" "$macos/installer/distribution.xml" > "$work/distribution.xml"

sign_args=()
if [ -n "${JF_MACOS_INSTALLER_IDENTITY:-}" ]; then
  sign_args=(--sign "$JF_MACOS_INSTALLER_IDENTITY" --timestamp)
  if [ -n "${JF_MACOS_KEYCHAIN:-}" ]; then sign_args+=(--keychain "$JF_MACOS_KEYCHAIN"); fi
else
  echo "::notice title=Installer package not signed::$(basename "$pkg") is unsigned and not notarized: the secret APPLE_DEVELOPER_ID_INSTALLER_P12 (a Developer ID Installer certificate) is not set (docs/github.md)"
fi
mkdir -p "$(dirname "$pkg")"
rm -f "$pkg"
productbuild --distribution "$work/distribution.xml" --resources "$macos/installer/resources" \
  --package-path "$work/packages" ${sign_args[@]+"${sign_args[@]}"} "$pkg"
if [ ${#sign_args[@]} -gt 0 ]; then
  pkgutil --check-signature "$pkg"
fi
echo "package-pkg.sh: wrote $pkg"
