# The Linux app

GTK 4 and libadwaita in Rust (`platforms/linux`), on the core directly (no
FFI). It runs on GTK 4.14 and libadwaita 1.5 or later; the release builds a
Flatpak on the GNOME 51 runtime, and `platforms/linux/packaging/` also makes
a tarball. This page covers what is particular to the Flatpak's sandbox; the
interface is [`ui.md`](ui.md)'s.

## The Flatpak's permissions

`platforms/linux/packaging/org.jellyfesh.Jellyfesh.json` asks for:

| Permission | Why |
| --- | --- |
| `--share=network` | sources, covers, lyrics, plugin updates |
| `--share=ipc`, `--socket=wayland`, `--socket=fallback-x11`, `--device=dri` | the window, drawn with the GPU |
| `--socket=pulseaudio` | sound (PipeWire answers it too) |
| `--filesystem=xdg-music:ro` | the Music folder, read only: the library reads it |
| `--filesystem=xdg-music/Jellyfesh:create` | the downloads folder, read and write (v0.1.1, below) |
| `--own-name=org.mpris.MediaPlayer2.Jellyfesh` | MPRIS, for the desktop's media controls |
| `--talk-name=org.freedesktop.secrets` | sign-ins in the Secret Service (ADR-0015) |

Any other folder (a music folder elsewhere, or a downloads folder chosen
with Change…) comes through the file chooser portal, which makes the folder
the person picks available to the app, read and write, and keeps it so
across restarts.

### The downloads folder (v0.1.1, ADR-0041 §5)

Until v0.1.0 the Flatpak could only read the Music folder, so the default
downloads folder, `Jellyfesh` in it, could be neither made nor written, and
downloads failed until the person chose another folder.

* **`--filesystem=xdg-music/Jellyfesh:create`** gives that one folder,
  read and write, and makes it when it is missing. The rest of the Music
  folder stays read only.
* **How it works** (Flatpak's own sources, checked on 2026-12-14; see
  ADR-0041 for the details):
  * `xdg-music/<path>` is a folder below the Music folder; `:create`
    reads, writes and makes the folder;
  * Flatpak makes it on the host before the sandbox starts, so the
    read-only Music folder above it does not get in the way;
  * it mounts what it shares in path order, parents first, so the folder's
    own read-write mount covers the read-only one from the Music folder.
* **Which folder.** The app asks GLib for the Music folder
  (`user-dirs.dirs`; Flatpak writes the real path into the sandbox's copy)
  and downloads to `Jellyfesh` in it (`logic::downloads::default_folder`),
  whatever the Music folder is called (`~/音楽`, `~/音乐`, `~/Musik`). Before
  v0.1.1 the core used `~/Music/Jellyfesh` unless `XDG_MUSIC_DIR` was set
  in the environment; downloads made there stay where they are, and the
  folder stays in the library.
* **No Music folder.** Where xdg-user-dirs turns the Music folder off (it
  is set to the home folder) or it is not set, Flatpak skips both
  permissions: choose a downloads folder in Settings › Downloads (or in
  the Download sheet), and the portal makes it writable.
* **Check it** on an installed Flatpak: `flatpak info --show-permissions
  org.jellyfesh.Jellyfesh` lists `xdg-music:ro` and
  `xdg-music/Jellyfesh:create` under `filesystems`. Someone who wants less
  can take the folder away with `flatpak override --user
  --nofilesystem=xdg-music/Jellyfesh org.jellyfesh.Jellyfesh`, then choose a
  downloads folder through the portal.
