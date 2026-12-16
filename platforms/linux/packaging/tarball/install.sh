#!/usr/bin/env bash
# Installs Jellyfesh from the folder of Jellyfesh-<version>-Linux-x86_64.tar.gz (docs/install.md,
# ADR-0042): shows the guide (guide/<language>.txt), asks where to install, copies files/ into that
# prefix, adds the applications menu entry with its icons and AppStream metadata, and writes an
# uninstall script.
#
#   ./install.sh                 asks where, in a terminal (without one: ~/.local)
#   ./install.sh --prefix DIR    installs into DIR without asking (with sudo when DIR is not yours)
#   ./install.sh --system        the same as --prefix /usr/local
#   ./install.sh --yes           asks nothing: ~/.local, or the --prefix given
#   ./install.sh --help          this text
#
# Installing again into the same prefix updates Jellyfesh there: the earlier version's uninstall
# script removes its files first. Your settings and library (~/.local/share/jellyfesh and
# ~/.cache/jellyfesh) are never touched.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
files="$here/files"
id=org.jellyfesh.Jellyfesh

# The terminal's language for the guide and the questions: Japanese, Chinese or English.
case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in
  ja*) lang=ja ;;
  zh_TW* | zh_HK* | zh_MO* | zh_Hant*) lang=zh_TW ;;
  zh*) lang=zh_CN ;;
  *) lang=en ;;
esac

# say KEY [VALUES...]: a line in the terminal's language; ask KEY: the same without its newline.
text() {
  case "$lang:$1" in
    ja:where) echo 'Jellyfesh のインストール先を選んでください：' ;;
    ja:you) echo '  1) 自分だけ：%s（標準、パスワード不要）' ;;
    ja:all) echo '  2) このコンピュータの全員：/usr/local（sudo を使います）' ;;
    ja:other) echo '  3) ほかのフォルダ' ;;
    ja:choose) echo '1、2、3 のどれかを入力してください [1]： ' ;;
    ja:folder) echo 'フォルダ： ' ;;
    ja:confirm) echo 'Jellyfesh を %s にインストールしますか？ [Y/n] ' ;;
    ja:cancelled) echo 'インストールを中止しました。' ;;
    ja:noterm) echo '端末がないため、%s にインストールします。' ;;
    ja:sudo) echo '%s は自分のフォルダではないため、sudo でインストールします。' ;;
    ja:badpath) echo 'このフォルダは使えません。引用符、バックスラッシュ、改行を含まないフォルダを選んでください：%s' ;;
    ja:update) echo '%s にある以前のバージョンを削除しています…' ;;
    ja:installing) echo '%s にインストールしています…' ;;
    ja:finished) echo 'Jellyfesh を %s にインストールしました。' ;;
    ja:start) echo 'アプリケーションメニューから、または次のコマンドで起動します：%s' ;;
    ja:path) echo '%s は PATH に含まれていません。フルパスで起動するか、PATH に追加してください。' ;;
    ja:uninstall) echo 'アンインストールするには、次を実行します：%s' ;;
    ja:kept) echo '設定とライブラリは ~/.local/share/jellyfesh と ~/.cache/jellyfesh に残ります。' ;;
    ja:missing) echo 'files/ が見つかりません。展開した tarball のフォルダから install.sh を実行してください。' ;;
    zh_CN:where) echo '请选择 Jellyfesh 的安装位置：' ;;
    zh_CN:you) echo '  1) 只为你：%s（默认，无需密码）' ;;
    zh_CN:all) echo '  2) 这台电脑上的所有人：/usr/local（使用 sudo）' ;;
    zh_CN:other) echo '  3) 其他文件夹' ;;
    zh_CN:choose) echo '请输入 1、2 或 3 [1]： ' ;;
    zh_CN:folder) echo '文件夹： ' ;;
    zh_CN:confirm) echo '将 Jellyfesh 安装到 %s？ [Y/n] ' ;;
    zh_CN:cancelled) echo '已取消安装。' ;;
    zh_CN:noterm) echo '没有终端，安装到 %s。' ;;
    zh_CN:sudo) echo '%s 不属于你，将使用 sudo 安装。' ;;
    zh_CN:badpath) echo '无法使用此文件夹，请选择路径中不含引号、反斜杠或换行的文件夹：%s' ;;
    zh_CN:update) echo '正在移除 %s 中的旧版本…' ;;
    zh_CN:installing) echo '正在安装到 %s…' ;;
    zh_CN:finished) echo 'Jellyfesh 已安装到 %s。' ;;
    zh_CN:start) echo '可从应用程序菜单启动，或运行：%s' ;;
    zh_CN:path) echo '%s 不在 PATH 中：请用完整路径启动，或将它加入 PATH。' ;;
    zh_CN:uninstall) echo '如需卸载，请运行：%s' ;;
    zh_CN:kept) echo '你的设置和资料库保留在 ~/.local/share/jellyfesh 和 ~/.cache/jellyfesh 中。' ;;
    zh_CN:missing) echo '找不到 files/：请在解压后的 tarball 文件夹中运行 install.sh。' ;;
    zh_TW:where) echo '請選擇 Jellyfesh 的安裝位置：' ;;
    zh_TW:you) echo '  1) 只為你：%s（預設，無需密碼）' ;;
    zh_TW:all) echo '  2) 這部電腦上的所有人：/usr/local（使用 sudo）' ;;
    zh_TW:other) echo '  3) 其他資料夾' ;;
    zh_TW:choose) echo '請輸入 1、2 或 3 [1]： ' ;;
    zh_TW:folder) echo '資料夾： ' ;;
    zh_TW:confirm) echo '將 Jellyfesh 安裝到 %s？ [Y/n] ' ;;
    zh_TW:cancelled) echo '已取消安裝。' ;;
    zh_TW:noterm) echo '沒有終端機，安裝到 %s。' ;;
    zh_TW:sudo) echo '%s 不屬於你，將使用 sudo 安裝。' ;;
    zh_TW:badpath) echo '無法使用此資料夾，請選擇路徑中不含引號、反斜線或換行的資料夾：%s' ;;
    zh_TW:update) echo '正在移除 %s 中的舊版本⋯' ;;
    zh_TW:installing) echo '正在安裝到 %s⋯' ;;
    zh_TW:finished) echo 'Jellyfesh 已安裝到 %s。' ;;
    zh_TW:start) echo '可從應用程式選單啟動，或執行：%s' ;;
    zh_TW:path) echo '%s 不在 PATH 中：請用完整路徑啟動，或將它加入 PATH。' ;;
    zh_TW:uninstall) echo '如需解除安裝，請執行：%s' ;;
    zh_TW:kept) echo '你的設定和資料庫保留在 ~/.local/share/jellyfesh 和 ~/.cache/jellyfesh 中。' ;;
    zh_TW:missing) echo '找不到 files/：請在解壓縮後的 tarball 資料夾中執行 install.sh。' ;;
    *:where) echo 'Where should Jellyfesh be installed?' ;;
    *:you) echo '  1) For you only: %s (the default, no password)' ;;
    *:all) echo '  2) For everyone on this computer: /usr/local (with sudo)' ;;
    *:other) echo '  3) Another folder' ;;
    *:choose) echo 'Choose 1, 2 or 3 [1]: ' ;;
    *:folder) echo 'Folder: ' ;;
    *:confirm) echo 'Install Jellyfesh into %s? [Y/n] ' ;;
    *:cancelled) echo 'Nothing was installed.' ;;
    *:noterm) echo 'No terminal to ask in: installing into %s.' ;;
    *:sudo) echo '%s is not yours: installing with sudo.' ;;
    *:badpath) echo 'Choose a folder whose path has no quotes, backslashes or line breaks: %s' ;;
    *:update) echo 'Removing the earlier version from %s…' ;;
    *:installing) echo 'Installing into %s…' ;;
    *:finished) echo 'Jellyfesh is installed in %s.' ;;
    *:start) echo 'Start it from your applications menu, or with: %s' ;;
    *:path) echo '%s is not on your PATH: start Jellyfesh with its full path, or add the folder to PATH.' ;;
    *:uninstall) echo 'To uninstall it, run: %s' ;;
    *:kept) echo 'Your settings and library stay in ~/.local/share/jellyfesh and ~/.cache/jellyfesh.' ;;
    *:missing) echo 'files/ is missing: run install.sh in the folder of the unpacked tarball.' ;;
  esac
}
say() {
  local format
  format="$(text "$1")"
  shift
  # shellcheck disable=SC2059 # the format is one of ours, above
  printf "$format\n" "$@"
}
ask() {
  local format
  format="$(text "$1")"
  shift
  # shellcheck disable=SC2059
  printf "$format" "$@"
}

prefix=
assume_yes=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix) prefix=${2:?--prefix needs a folder}; shift 2 ;;
    --prefix=*) prefix=${1#--prefix=}; shift ;;
    --system) prefix=/usr/local; shift ;;
    --yes | -y) assume_yes=1; shift ;;
    -h | --help) sed -n '2,15p' "$0"; exit 0 ;;
    *) echo "unknown option $1 (see --help)" >&2; exit 2 ;;
  esac
done
if [[ ! -x "$files/bin/jellyfesh" ]]; then
  say missing >&2
  exit 1
fi
user_prefix="$HOME/.local"

guide="$here/guide/$lang.txt"
[[ -f "$guide" ]] || guide="$here/guide/en.txt"
if [[ -f "$guide" ]]; then
  cat "$guide"
  echo
fi
interactive=0
if [[ -z "$prefix" && $assume_yes -eq 0 && -t 0 ]]; then
  interactive=1
fi

# Where: asked, given, or the default.
if [[ -z "$prefix" ]]; then
  if [[ $interactive -eq 1 ]]; then
    say where
    say you "$user_prefix"
    say all
    say other
    ask choose
    read -r answer || answer=
    case "$answer" in
      2) prefix=/usr/local ;;
      3)
        ask folder
        read -r prefix || prefix=
        [[ -n "$prefix" ]] || { say cancelled; exit 1; }
        ;;
      "" | 1) prefix="$user_prefix" ;;
      *) say cancelled; exit 1 ;;
    esac
  else
    prefix="$user_prefix"
    [[ $assume_yes -eq 1 ]] || say noterm "$prefix"
  fi
fi
# ~ at the start (typed at the question, where the shell expanded nothing), a relative path, a
# trailing slash.
# shellcheck disable=SC2088 # the patterns are a typed, literal ~
case "$prefix" in
  "~") prefix="$HOME" ;;
  "~/"*) prefix="$HOME/${prefix#"~/"}" ;;
esac
[[ "$prefix" == /* ]] || prefix="$PWD/$prefix"
while [[ "$prefix" == */ && "$prefix" != / ]]; do prefix=${prefix%/}; done
# Characters a desktop entry's Exec cannot carry plainly, or a shell script would misread.
case "$prefix" in
  *[\"\'\\\$\`%$'\n']*) say badpath "$prefix" >&2; exit 2 ;;
esac
if [[ $interactive -eq 1 ]]; then
  ask confirm "$prefix"
  read -r answer || answer=
  case "$answer" in
    "" | [yY]*) ;;
    *) say cancelled; exit 1 ;;
  esac
fi

# With sudo when the prefix (or the nearest folder that exists on its way) is not writable.
writable() {
  local dir=$1
  while [[ ! -e "$dir" ]]; do dir=$(dirname "$dir"); done
  [[ -w "$dir" ]]
}
use_sudo=0
if [[ $EUID -ne 0 ]] && ! writable "$prefix"; then
  use_sudo=1
  say sudo "$prefix"
fi
run() {
  if [[ $use_sudo -eq 1 ]]; then sudo "$@"; else "$@"; fi
}

# The menu entry is found where the desktop looks: the prefix's share/applications when that is
# one of the XDG data folders, otherwise a copy with absolute paths in the user's applications
# folder, or /usr/local's for an install for everyone (with sudo, or by root outside its home).
standard=0
IFS=: read -r -a data_dirs <<< "${XDG_DATA_HOME:-$HOME/.local/share}:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
for dir in "${data_dirs[@]}"; do
  [[ "${dir%/}" == "$prefix/share" ]] && standard=1
done
if [[ $standard -eq 1 ]]; then
  menu_dir=
elif [[ $use_sudo -eq 1 || ( $EUID -eq 0 && "$prefix" != "$HOME"/* ) ]]; then
  menu_dir=/usr/local/share/applications
else
  menu_dir="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
fi

# An earlier version here goes first, with the files it installed.
uninstaller="$prefix/share/$id/uninstall.sh"
if [[ -f "$uninstaller" ]]; then
  say update "$prefix"
  bash "$uninstaller" --quiet
fi

say installing "$prefix"
installed=()
made=()
# make_dir DIR: makes DIR and the folders missing on its way, remembering each one made.
make_dir() {
  local dir=$1 missing=()
  while [[ ! -d "$dir" ]]; do
    missing=("$dir" "${missing[@]}")
    dir=$(dirname "$dir")
  done
  for dir in "${missing[@]}"; do
    run mkdir -- "$dir"
    made+=("$dir")
  done
}
while IFS= read -r -d '' source; do
  target="$prefix/${source#"$files"/}"
  make_dir "$(dirname "$target")"
  mode=644
  [[ -x "$source" ]] && mode=755
  run install -m "$mode" -- "$source" "$target"
  installed+=("$target")
done < <(find "$files" -type f -print0 | sort -z)

# Exec as the installed binary's path (the prefix's bin may not be on PATH); Icon by name in the
# XDG data folders, else as the icon's path.
binary="$prefix/bin/jellyfesh"
exec_value="$binary"
case "$binary" in
  *[[:space:]\;\&\|\<\>\(\)\*\?\#~]*) exec_value="\"$binary\"" ;;
esac
icon_path="$prefix/share/icons/hicolor/scalable/apps/$id.svg"
desktop_entry() {
  local icon=$1 line
  while IFS= read -r line || [[ -n "$line" ]]; do
    case "$line" in
      Exec=*) printf 'Exec=%s %%U\n' "$exec_value" ;;
      Icon=*) printf 'Icon=%s\n' "$icon" ;;
      *) printf '%s\n' "$line" ;;
    esac
  done < "$files/share/applications/$id.desktop"
}
if [[ $standard -eq 1 ]]; then
  desktop_entry "$id" | run tee "$prefix/share/applications/$id.desktop" > /dev/null
else
  desktop_entry "$icon_path" | run tee "$prefix/share/applications/$id.desktop" > /dev/null
  make_dir "$menu_dir"
  desktop_entry "$icon_path" | run tee "$menu_dir/$id.desktop" > /dev/null
  installed+=("$menu_dir/$id.desktop")
fi

# The caches some desktops keep: refreshed only where they already exist, so nothing is left
# behind once Jellyfesh is uninstalled.
refresh() {
  local applications=$1 icons=$2
  if [[ -f "$applications/mimeinfo.cache" ]] && command -v update-desktop-database > /dev/null; then
    run update-desktop-database -q "$applications" || true
  fi
  if [[ -f "$icons/icon-theme.cache" ]]; then
    for tool in gtk4-update-icon-cache gtk-update-icon-cache; do
      if command -v "$tool" > /dev/null; then
        run "$tool" -q -t -f "$icons" || true
        break
      fi
    done
  fi
}

# The uninstall script: every file and folder this run made, removed again.
quote() { [[ $# -eq 0 ]] || printf '%q ' "$@"; }
make_dir "$(dirname "$uninstaller")"
installed+=("$uninstaller")
script="#!/usr/bin/env bash
# Uninstalls Jellyfesh from $prefix, as its install.sh installed it (docs/install.md).
# Your settings and library (~/.local/share/jellyfesh and ~/.cache/jellyfesh) stay; delete
# them yourself to start afresh.
set -euo pipefail
files=($(quote "${installed[@]}"))
folders=($(quote ${made[@]+"${made[@]}"}))
use_sudo=$use_sudo
run() {
  if [[ \$use_sudo -eq 1 && \$EUID -ne 0 ]]; then sudo \"\$@\"; else \"\$@\"; fi
}
for file in \"\${files[@]}\"; do
  run rm -f -- \"\$file\"
done
for (( i = \${#folders[@]} - 1; i >= 0; i-- )); do
  run rmdir -- \"\${folders[i]}\" 2> /dev/null || true
done
$(declare -f refresh)
refresh $(quote "$prefix/share/applications" "$prefix/share/icons/hicolor")
${menu_dir:+refresh $(quote "$menu_dir" "$prefix/share/icons/hicolor")}
if [[ \${1:-} != --quiet ]]; then
  echo $(quote "Jellyfesh is uninstalled from $prefix.")
  echo 'Your settings and library stay in ~/.local/share/jellyfesh and ~/.cache/jellyfesh.'
fi
"
printf '%s' "$script" | run tee "$uninstaller" > /dev/null
run chmod 755 "$uninstaller"

refresh "$prefix/share/applications" "$prefix/share/icons/hicolor"
[[ -z "$menu_dir" ]] || refresh "$menu_dir" "$prefix/share/icons/hicolor"

echo
say finished "$prefix"
case ":$PATH:" in
  *":$prefix/bin:"*) say start jellyfesh ;;
  *)
    say start "$binary"
    say path "$prefix/bin"
    ;;
esac
say uninstall "$uninstaller"
say kept
