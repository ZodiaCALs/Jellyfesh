#!/usr/bin/env bash
# Makes the Linux tarball, Jellyfesh-<label>-Linux-<arch>.tar.gz (docs/install.md, ADR-0042), for
# distributions with GTK 4.14+ and libadwaita 1.5+ (Ubuntu 24.04 and later, Debian 13, Fedora 40
# and later):
#
#   Jellyfesh-<label>-Linux-x86_64/
#     install.sh   the guided installer (tarball/install.sh): shows the guide, asks where to install
#                  (~/.local, /usr/local with sudo, or another folder), copies files/, adds the menu
#                  entry, icons and metainfo, and writes an uninstall script
#     README.txt   the guide in English, Japanese and Chinese, with the version and the glibc the
#                  binary needs (tarball/README.txt, written by tools/release/install_guide.py)
#     guide/       what install.sh shows, one file per language
#     files/       the prefix tree packaging/install.sh makes: bin/jellyfesh and share/
#                  (applications, metainfo, icons, locale, org.jellyfesh.Jellyfesh/plugins,
#                  doc/jellyfesh)
#
#   platforms/linux/packaging/make-tarball.sh [--binary PATH] [--label LABEL] [--out DIR]
#
# Without --binary it runs `cargo build --release --locked -p jellyfesh-gtk` first (GGML_NATIVE=OFF:
# whisper.cpp for any x86_64 CPU). LABEL is the version in the file name (default: the workspace's
# version; release.yml passes the release's label). Prints the glibc and the libraries the binary
# needs, and the tarball's path last. Needs objdump (binutils), and msgfmt for the translations
# (packaging/install.sh).
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
binary=
label=
out="$repo/target/dist"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --binary) binary=$2; shift 2 ;;
    --label) label=$2; shift 2 ;;
    --out) out=$2; shift 2 ;;
    -h | --help) sed -n '2,23p' "$0"; exit 0 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
if [[ -z "$binary" ]]; then
  GGML_NATIVE="${GGML_NATIVE:-OFF}" cargo build --release --locked -p jellyfesh-gtk --manifest-path "$repo/Cargo.toml"
  binary="$repo/target/release/jellyfesh"
fi
[[ -x "$binary" ]] || { echo "no binary at $binary" >&2; exit 2; }
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml" | head -n 1)
label=${label:-$version}
name="Jellyfesh-$label-Linux-$(uname -m)"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
top="$stage/$name"

"$here/install.sh" --binary "$binary" --prefix / --destdir "$top/files"

# The glibc the binary needs: the newest version of a symbol it links (a weak one is looked up when
# it runs and may be missing).
glibc=$(objdump -T "$binary" | awk '$2 != "w"' | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//' | sort -uV | tail -n 1)
if [[ -z "$glibc" ]]; then
  echo "could not read which glibc $binary needs (objdump -T)" >&2
  exit 1
fi
echo "the binary needs glibc $glibc and $(objdump -p "$binary" | awk '/NEEDED/ { printf "%s ", $2 }')"

install -m755 "$here/tarball/install.sh" "$top/install.sh"
fill() { sed -e "s/{version}/$label/g" -e "s/<version>/$label/g" -e "s/{glibc}/$glibc/g" "$1"; }
fill "$here/tarball/README.txt" > "$top/README.txt"
mkdir -p "$top/guide"
for guide in "$here"/tarball/guide/*.txt; do
  fill "$guide" > "$top/guide/$(basename "$guide")"
done
chmod -R u=rwX,go=rX "$top"

mkdir -p "$out"
tar --owner=0 --group=0 --numeric-owner --sort=name -C "$stage" -czf "$out/$name.tar.gz" "$name"
echo "$out/$name.tar.gz"
