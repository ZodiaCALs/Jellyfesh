#!/usr/bin/env python3
"""Makes the direct download's disk image (scripts/build.sh; ADR-0042): Jellyfesh.app, a link to
/Applications and "Read Me.txt" (installer/ReadMe.txt, the guide in English, Japanese and both
Chinese, from tools/release/install_guide.py) in a window with the background
scripts/dmg-background.swift draws ("Drag Jellyfesh to Applications, or any folder you like") and
the icons placed under it.

    make-dmg.py --app APP --readme TXT --background PNG --volume NAME --out DMG

It runs dmgbuild (build.sh installs the pinned version in a virtual environment), which writes the
window's layout (.DS_Store) itself rather than scripting Finder, so it works on a CI runner with no
one logged in to Finder. A background@2x.png beside the PNG is the Retina version.
"""
import argparse

import dmgbuild

# Where the icons' centres go, from the window's top left, in points (dmg-background.swift draws the
# arrow between the first two).
APP = (165, 215)
APPLICATIONS = (495, 215)
README = (330, 330)
WINDOW = (660, 440)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--app", required=True)
    parser.add_argument("--readme", required=True)
    parser.add_argument("--background", required=True)
    parser.add_argument("--volume", required=True, help="the volume's name, e.g. Jellyfesh 0.1.1")
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    settings = {
        "format": "UDZO",
        "filesystem": "HFS+",
        "files": [args.app, (args.readme, "Read Me.txt")],
        "symlinks": {"Applications": "/Applications"},
        "hide_extensions": ["Jellyfesh.app"],
        "icon_locations": {"Jellyfesh.app": APP, "Applications": APPLICATIONS, "Read Me.txt": README},
        "background": args.background,
        "window_rect": ((200, 120), WINDOW),
        "default_view": "icon-view",
        "icon_size": 112,
        "text_size": 13,
        "show_status_bar": False,
        "show_tab_view": False,
        "show_toolbar": False,
        "show_pathbar": False,
        "show_sidebar": False,
        "include_icon_view_settings": True,
        "include_list_view_settings": False,
    }
    dmgbuild.build_dmg(args.out, args.volume, settings=settings)
    print(f"make-dmg.py: wrote {args.out}")


if __name__ == "__main__":
    main()
