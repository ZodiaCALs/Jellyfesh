#!/usr/bin/env bash
# A dry run of the Linux tarball (ADR-0042; ci.yml runs it, and release.yml on the real tarball):
# with HOME in a temporary folder, it installs the tarball into ~/.local (the default, asked
# nothing), checks the files, the menu entry and the uninstall script, installs again over it,
# uninstalls and checks that only the person's own files are left; then installs into a folder with
# a space in its path, whose menu entry goes into ~/.local/share/applications with absolute paths,
# and uninstalls that; and checks that a folder install.sh cannot use is refused.
#
#   platforms/linux/packaging/test-tarball.sh [TARBALL]
#
# Without TARBALL it makes one with make-tarball.sh from a stand-in binary (/bin/true) and
# whatever dist/plugins holds.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
id=org.jellyfesh.Jellyfesh
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() {
  echo "test-tarball: $*" >&2
  exit 1
}

tarball=${1:-}
if [[ -z "$tarball" ]]; then
  cp /bin/true "$work/jellyfesh"
  tarball=$("$here/make-tarball.sh" --binary "$work/jellyfesh" --label 0.0.0-test --out "$work/out" | tail -n 1)
fi
mkdir "$work/unpacked"
tar -C "$work/unpacked" -xzf "$tarball"
top=$(find "$work/unpacked" -mindepth 1 -maxdepth 1 -type d | head -n 1)
[[ -x "$top/install.sh" && -f "$top/README.txt" && -f "$top/guide/en.txt" ]] || fail "install.sh, README.txt or guide/ is missing"
grep -q '{glibc}\|{version}' "$top/README.txt" "$top"/guide/*.txt && fail "README.txt or the guide still has a placeholder"
grep -q 'glibc [0-9]' "$top/README.txt" || fail "README.txt does not say which glibc"

export HOME="$work/home"
unset XDG_DATA_HOME
export XDG_DATA_DIRS=/usr/local/share:/usr/share
mkdir -p "$HOME/.local/share/jellyfesh"
echo "the person's library" > "$HOME/.local/share/jellyfesh/library.db"
files_count=$(find "$top/files" -type f | wc -l)

# 1. ~/.local, with no terminal to ask in.
"$top/install.sh" < /dev/null > "$work/install.log" || { cat "$work/install.log"; fail "install.sh failed"; }
prefix="$HOME/.local"
[[ -x "$prefix/bin/jellyfesh" ]] || fail "no bin/jellyfesh in $prefix"
desktop="$prefix/share/applications/$id.desktop"
grep -qx "Exec=$prefix/bin/jellyfesh %U" "$desktop" || fail "the menu entry's Exec is not the installed binary: $(grep '^Exec=' "$desktop")"
grep -qx "Icon=$id" "$desktop" || fail "the menu entry's Icon is not the icon's name"
for file in "share/metainfo/$id.metainfo.xml" "share/icons/hicolor/scalable/apps/$id.svg" \
  "share/icons/hicolor/symbolic/apps/$id-symbolic.svg"; do
  [[ -f "$prefix/$file" ]] || fail "no $file"
done
uninstall="$prefix/share/$id/uninstall.sh"
[[ -x "$uninstall" ]] || fail "no uninstall script at $uninstall"
grep -q "$uninstall" "$work/install.log" || fail "install.sh does not say where the uninstall script is"
installed=$(find "$prefix" -type f -not -path "$prefix/share/jellyfesh/*" | wc -l)
(( installed == files_count + 1 )) || fail "installed $installed files, expected $files_count and the uninstall script"

# 2. Again over it: it updates in place.
"$top/install.sh" --yes > /dev/null
again=$(find "$prefix" -type f -not -path "$prefix/share/jellyfesh/*" | wc -l)
(( again == installed )) || fail "a second install left $again files, expected $installed"

# 3. Uninstalled: the person's own files stay, nothing else.
"$uninstall" > /dev/null
left=$(cd "$HOME" && find . -mindepth 1 | sort | tr '\n' ' ')
[[ "$left" == "./.local ./.local/share ./.local/share/jellyfesh ./.local/share/jellyfesh/library.db " ]] ||
  fail "the uninstall left: $left"

# 4. Another folder in the home folder, with a space: the menu entry goes into
# ~/.local/share/applications.
custom="$HOME/Custom Prefix/jellyfesh"
"$top/install.sh" --prefix "$custom" > /dev/null
menu="$HOME/.local/share/applications/$id.desktop"
grep -qx "Exec=\"$custom/bin/jellyfesh\" %U" "$menu" || fail "the menu entry's Exec is not the quoted binary: $(grep '^Exec=' "$menu")"
grep -qx "Icon=$custom/share/icons/hicolor/scalable/apps/$id.svg" "$menu" || fail "the menu entry's Icon is not the icon's path"
"$custom/share/$id/uninstall.sh" > /dev/null
[[ ! -e "$HOME/Custom Prefix" ]] || fail "the uninstall left $(find "$HOME/Custom Prefix" | tr '\n' ' ')"
[[ ! -e "$menu" ]] || fail "the uninstall left the menu entry"

# 5. A folder whose path a menu entry or a script would misread is refused.
if "$top/install.sh" --prefix "$work/it's here" > /dev/null 2>&1; then
  fail "install.sh accepted a folder with a quote in its path"
fi
[[ ! -e "$work/it's here" ]] || fail "the refused folder was made"
echo "test-tarball: $(basename "$tarball") installs, updates and uninstalls cleanly"
