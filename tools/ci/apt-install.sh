#!/usr/bin/env bash
# Installs Ubuntu packages on a GitHub-hosted runner: apt-get update, then apt-get install.
#
#   tools/ci/apt-install.sh libasound2-dev cmake
#
# The runner images also list Microsoft's package repository (packages.microsoft.com),
# which no Jellyfesh build uses and which has answered 403 at times (December 2026), failing
# the whole update. Its lists are left out first, so the update reads Ubuntu's archives only.
set -euo pipefail

if [ "$#" -eq 0 ]; then
  echo "usage: tools/ci/apt-install.sh PACKAGE..." >&2
  exit 2
fi

for list in /etc/apt/sources.list.d/*.list /etc/apt/sources.list.d/*.sources; do
  [ -f "$list" ] || continue
  if grep -q "packages\.microsoft\.com" "$list"; then
    echo "apt-install: leaving out $list (packages.microsoft.com)"
    sudo rm -f "$list"
  fi
done

sudo apt-get update
sudo apt-get install -y "$@"
