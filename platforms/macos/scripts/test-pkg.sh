#!/usr/bin/env bash
# Installs an installer package as its two Destination Select choices do and checks where the app
# lands (ADR-0042): Install for me only (the home folder's domain) must put it in ~/Applications and
# nothing in /Applications; Install for all users (as root) in /Applications. Each copy is removed
# again. On a failure it shows where the app went, the receipt and the Installer's log.
#
#   platforms/macos/scripts/test-pkg.sh Jellyfesh-<version>-macOS.pkg
#
# ci.yml and release.yml run it on a macOS runner, whose user may use sudo without a password.
# Written for the bash 3.2 that macOS ships.
set -euo pipefail

pkg="${1:-}"
if [ -z "$pkg" ] || [ ! -f "$pkg" ]; then
  sed -n '2,10p' "$0"
  exit 2
fi
mine="$HOME/Applications/Jellyfesh.app"
everyone="/Applications/Jellyfesh.app"

where() {
  echo "test-pkg.sh: $1" >&2
  find "$HOME" /Applications -maxdepth 3 -name Jellyfesh.app -print 2>/dev/null >&2 || true
  pkgutil --volume "$HOME" --pkg-info org.jellyfesh.Jellyfesh >&2 || true
  pkgutil --pkg-info org.jellyfesh.Jellyfesh >&2 || true
  tail -n 30 /var/log/install.log >&2 || true
  exit 1
}

if [ -e "$mine" ] || [ -e "$everyone" ]; then
  where "Jellyfesh.app is installed already: test on a machine without it"
fi

installer -pkg "$pkg" -target CurrentUserHomeDirectory
[ -x "$mine/Contents/MacOS/Jellyfesh" ] || where "Install for me only did not put the app in ~/Applications"
[ ! -e "$everyone" ] || where "Install for me only wrote into /Applications"
rm -rf "$mine"
echo "test-pkg.sh: Install for me only put Jellyfesh in ~/Applications"

sudo installer -pkg "$pkg" -target /
[ -x "$everyone/Contents/MacOS/Jellyfesh" ] || where "Install for all users did not put the app in /Applications"
[ ! -e "$mine" ] || where "Install for all users wrote into ~/Applications"
sudo rm -rf "$everyone"
echo "test-pkg.sh: Install for all users put Jellyfesh in /Applications"
