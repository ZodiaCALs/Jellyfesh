#!/usr/bin/env python3
"""Builds the website for a release into dist/site/.

    python3 tools/release/build_site.py VERSION [--base-url URL] [--app PATH]
                                        [--releases FILE]
                                        [--release-assets FILE --sums FILE]

* copies website/ and, from dist/, every release file of VERSION into
  site/downloads/ (or links to --base-url, e.g. the GitHub release page's
  download URL, instead of copying). A release has these files:
  Jellyfesh-<version>-macOS.dmg and -macOS.pkg (the installer package),
  -Windows-Setup.exe, -Linux.flatpak and -Linux-x86_64.tar.gz (the tarball
  with its guided installer), -Android.apk (or -Android-Unofficial.apk, an
  unofficial build signed with a temporary key, marked "unofficial" in
  releases.json), -Web.zip and -Community-Plugins.zip. Each entry has a
  kind, which site.js shows in the visitor's language (file.<kind>);
* with --app, puts Jellyfesh Web at site/app/: PATH is its built folder
  (platforms/web/dist) or the Jellyfesh-<version>-Web.zip of a release;
* with --release-assets and --sums, takes the download list from a published
  release instead of dist/: FILE is `gh release view TAG --json assets`
  (names and sizes), the sums its SHA256SUMS.txt, and --base-url the
  release's download URL (web.yml, when the site is deployed from main);
* with --releases, takes the download list from a releases.json an earlier
  build wrote (the jellyfesh-site zip that releases before 0.0.7 carried);
* writes admin/config.json for the owner's Pro codes controller (website/admin,
  ADR-0032 §4): the repository, branch and file of the list the apps of this
  build read (JF_PRO_CODES_URL, else GITHUB_REPOSITORY's pro-codes branch),
  the public keys they check it with (JF_LICENCE_PUBLIC_KEYS) and the Pro
  server's address (JF_PRO_SERVER_URL, ADR-0043);
* puts the compose files of the Pro server on a NAS (server/pro/nas/*.yaml,
  ADR-0058) at admin/nas/, where the controller's Server page reads them;
* writes releases.json (version, the files with platform, label, size,
  SHA-256 and URL, and web_app when the site has Jellyfesh Web) for the
  download page, shots.json (the Linux app's screenshots from
  docs/screenshots/linux/ and a few of Jellyfesh Web's from
  docs/screenshots/web/, all of invented music and captioned as sample
  music, each with its size), the
  release notes as releases/latest.html and THIRD_PARTY_NOTICES.html.

The home page's pictures are in website/assets/shots/ (WebP, PAGE_SHOTS),
made from Jellyfesh Web's screenshots, taken against the test servers'
invented library (the page labels them as sample music). After the
screenshots change, make them again (needs Pillow):

    python3 tools/release/build_site.py --page-shots [DIR]

DIR holds screenshots that are not in docs/screenshots/web/ yet (taken the
same way); without it they are kept as they are.

Only files that exist are listed: platforms without a build show "coming
soon" on the page instead of a link.
"""
import hashlib
import html
import json
import os
import re
import shutil
import struct
import sys
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# (pattern, platform, label, kind) in display order; {v} is the version (docs/github.md, "What a
# release holds"). The first file of a platform is the one the home page's tile downloads. The kind
# names its words in website/assets/site.js (file.<kind>), so the list reads in the visitor's language.
FILES = [
    (r"Jellyfesh-{v}-macOS\.dmg", "macos", "Jellyfesh {v} for macOS (.dmg)", "dmg"),
    # The same app as an installer package that asks where to install (ADR-0042).
    (r"Jellyfesh-{v}-macOS\.pkg", "macos", "Jellyfesh {v} installer for macOS (.pkg)", "pkg"),
    (r"Jellyfesh-{v}-Windows-Setup\.exe", "windows", "Jellyfesh {v} Setup for Windows (.exe)", "setup"),
    (r"Jellyfesh-{v}-Linux\.flatpak", "linux", "Jellyfesh {v} for Linux (Flatpak)", "flatpak"),
    # The tarball with install.sh, which asks where to install (ADR-0042).
    (r"Jellyfesh-{v}-Linux-x86_64\.tar\.gz", "linux", "Jellyfesh {v} for Linux (.tar.gz)", "tarball"),
    (r"Jellyfesh-{v}-Android\.apk", "android", "Jellyfesh {v} for Android (.apk)", "apk"),
    # Without Jellyfesh's Android signing key, release.yml signs the APK with a temporary key.
    (r"Jellyfesh-{v}-Android-Unofficial\.apk", "android", "Jellyfesh {v} for Android, unofficial build (.apk)",
     "apkUnofficial"),
    (r"Jellyfesh-{v}-Web\.zip", "web", "Jellyfesh Web {v} to host yourself (.zip)", "web"),
    (r"Jellyfesh-{v}-Community-Plugins\.zip", "community", "Community plugins {v} (.zip)", "community"),
]


def download(platform, label, version, name, url, size, digest, kind=None):
    """A releases.json entry; an unofficial build (signed with a temporary key) says so."""
    entry = {"platform": platform, "label": label.replace("{v}", version), "name": name, "url": url,
             "size": size, "sha256": digest}
    if kind:
        entry["kind"] = kind
    if "-Unofficial." in name:
        entry["unofficial"] = True
    return entry


# The list of Pro codes (ADR-0032 §2), as jf_licence::list's PROJECT_REPOSITORY, BRANCH and FILE.
PRO_CODES_REPOSITORY = "ZodiaCALs/Jellyfesh"
PRO_CODES_BRANCH = "pro-codes"
PRO_CODES_FILE = "pro-codes.json"

# Jellyfesh Web's screenshots on the home page (docs/screenshots/web/, taken against the test
# servers' invented library: the captions say sample music), as (file stem, caption).
WEB_SHOTS = [
    ("home-light-desktop", "Home"),
    # v0.2.0: the lyrics' menu, on a phone too, and signing in to an account.
    ("lyrics-look-dark-desktop", "Lyrics Look beside the lyrics, dark"),
    ("lyrics-look-light-phone", "Lyrics Look on a phone"),
    ("account-sign-in-light-desktop", "Signing in to Jellyfesh Pro"),
    # v0.1.2: the page layouts, the plugin guide and the shortcut keys.
    ("home-top-bar-compact-dark-desktop", "The top bar over a compact Home, dark"),
    ("home-icon-rail-light-desktop", "The places as an icon rail"),
    ("plugin-guide-light-desktop", "Managing Plugins, the guide at the first visit"),
    ("shortcut-keys-dark-desktop", "Shortcut keys in Customize, dark"),
    ("now-playing-misty-light-desktop", "Now Playing with the Misty backdrop"),
    ("now-playing-lyrics-artwork-dark-phone", "Lyrics on a phone"),
    # v0.1.1: the Download sheet and Vinyl.
    ("download-sheet-dark-desktop", "The Download sheet, dark"),
    ("now-playing-vinyl-dark-desktop", "Now Playing with Vinyl, dark"),
]

# The home page's pictures, as (name in website/assets/shots/, Jellyfesh Web screenshot, crop box or
# None). Each becomes <name>-mock-server.webp. The screenshots are all taken by
# platforms/web/tests/e2e/screenshots.spec.ts, against the mock servers.
PAGE_SHOTS = [
    ("now-playing-artwork-dark-desktop", "now-playing-artwork-dark-desktop", None),
    ("now-playing-lyrics-artwork-dark-phone", "now-playing-lyrics-artwork-dark-phone", None),
    ("lyrics-bar-light-desktop", "player-bar-light-desktop", (256, 688, 1272, 800)),
    ("lyrics-bar-dark-desktop", "player-bar-dark-desktop", (256, 688, 1272, 800)),
    *[(f"{page}-{look}-desktop", f"{page}-{look}-desktop", None)
      for page in ("home", "discover", "source-accounts", "search-source", "favourites",
                   "for-you", "csv-import", "ai-sorting", "quality-menu", "download-menu", "album",
                   # v0.1.0: Radio's queue, File Names, the QR code and the unofficial plugins' switch.
                   "radio-queue", "downloads-names", "sign-in-qr", "unofficial-plugins",
                   # v0.1.2: the plugin guide at Add a Source, the top bar over a compact Home, the
                   # shortcut keys, and the mini player's layouts (at twice their pixels).
                   "plugin-guide-source", "home-top-bar-compact", "shortcut-keys",
                   "mini-player-card", "mini-player-cover", "mini-player-bar",
                   # v0.2.0: the lyrics' menu, and the devices of an account.
                   "lyrics-look", "your-account")
      for look in ("light", "dark")],
    ("now-playing-artwork-light-desktop", "now-playing-artwork-light-desktop", None),
    ("now-playing-misty-dark-desktop", "now-playing-misty-dark-desktop", None),
    *[(f"{page}-{look}-phone", f"{page}-{look}-phone", None)
      for page in ("home", "album", "favourites") for look in ("light", "dark")],
]

# Words for the parts of the Linux screenshots' file names.
SHOT_WORDS = {
    "now-playing": "Now Playing", "player-bar": "Player bar", "preferences": "Settings",
    "artwork": "Artwork backdrop", "misty": "Misty backdrop", "narrow": "narrow window",
    "queue": "queue", "zh-cn": "in Chinese", "light": "light", "dark": "dark",
    "album": "An album", "albums": "Albums", "playlist": "A playlist", "search": "Search",
    "appearance": "Appearance", "playback": "Playback", "blurred-cover": "Blurred Cover backdrop",
    "radio-queue": "Radio in the queue", "downloads": "Downloads",
    "download-sheet": "The Download sheet", "vinyl": "Vinyl",
    "top-bar": "The Top Bar", "icon-rail": "The Icon Rail", "compact-home": "Compact Home",
    "mini-player": "The mini player", "shortcut-keys": "Shortcut keys in Customize",
}


def png_size(path):
    """(width, height) of a PNG, from its header; None for anything else."""
    with open(path, "rb") as fh:
        head = fh.read(24)
    if head[:8] != b"\x89PNG\r\n\x1a\n" or head[12:16] != b"IHDR":
        return None
    return struct.unpack(">II", head[16:24])


def shot_caption(stem):
    """A screenshot's file name as words: now-playing-artwork-dark → Now Playing, Artwork backdrop, dark."""
    words = []
    rest = stem
    while rest:
        for key in sorted(SHOT_WORDS, key=len, reverse=True):
            if rest == key or rest.startswith(key + "-"):
                words.append(SHOT_WORDS[key])
                rest = rest[len(key) + 1:]
                break
        else:
            part, _, rest = rest.partition("-")
            words.append(part)
    return ", ".join(words)


def add_shot(shots, site, path, alt, caption):
    """Copies a screenshot to assets/shots/ and lists it with its size."""
    name = os.path.basename(path)
    shutil.copy2(path, os.path.join(site, "assets", "shots", name))
    shot = {"src": f"assets/shots/{name}", "alt": alt, "caption": caption}
    size = png_size(path)
    if size:
        shot["width"], shot["height"] = size
    shots.append(shot)


def page_shots(extra):
    """Makes the home page's pictures (PAGE_SHOTS) from the screenshots; needs Pillow."""
    from PIL import Image  # only here: the site's build itself needs nothing beyond Python
    out = os.path.join(ROOT, "website", "assets", "shots")
    os.makedirs(out, exist_ok=True)
    for name, stem, box in PAGE_SHOTS:
        found = [p for p in (os.path.join(ROOT, "docs", "screenshots", "web", f"{stem}-mock-server.png"),
                             extra and os.path.join(extra, f"{stem}-mock-server.png")) if p and os.path.exists(p)]
        if not found:
            print(f"kept {name}: no {stem}-mock-server.png")
            continue
        with Image.open(found[0]) as picture:
            picture = picture.convert("RGB")
            if box:
                picture = picture.crop(box)
            picture.save(os.path.join(out, f"{name}-mock-server.webp"), "WEBP", quality=82, method=6)
        print(f"{name}-mock-server.webp from {os.path.relpath(found[0], ROOT)}")


def pro_codes_config(environ=os.environ):
    """The controller's admin/config.json: where it publishes the list of Pro codes and the keys
    the apps check it with. The list is where the apps of this build read it: JF_PRO_CODES_URL when
    it is a raw.githubusercontent.com address, else the pro-codes branch of GITHUB_REPOSITORY (or of
    this project), as jf_licence::list::url_for chooses."""
    repository = environ.get("GITHUB_REPOSITORY", "").strip()
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", repository):
        repository = PRO_CODES_REPOSITORY
    branch, path = PRO_CODES_BRANCH, PRO_CODES_FILE
    url = environ.get("JF_PRO_CODES_URL", "").strip()
    if url:
        raw = re.fullmatch(r"https://raw\.githubusercontent\.com/([\w.-]+/[\w.-]+)/([\w.-]+)/([\w./-]+)", url)
        if not raw:
            print(f"warning: JF_PRO_CODES_URL ({url}) is not on raw.githubusercontent.com: "
                  "the controller can't publish there, so it offers this repository's list")
        else:
            repository, branch, path = raw.groups()
    return {"repository": repository, "branch": branch, "path": path,
            "public_keys": environ.get("JF_LICENCE_PUBLIC_KEYS", "").strip(),
            "server_url": pro_server_origin(environ)}


def pro_server_origin(environ=os.environ):
    """The Pro server's origin (ADR-0043) from JF_PRO_SERVER_URL, an https address without a path,
    or "" when it is unset or not one (release.yml refuses such a value)."""
    url = environ.get("JF_PRO_SERVER_URL", "").strip().rstrip("/")
    if url and not re.fullmatch(r"https://[A-Za-z0-9.-]+(:[0-9]+)?", url):
        print(f"warning: JF_PRO_SERVER_URL ({url}) is not an https address without a path: "
              "the controller won't reach the Pro server")
        return ""
    return url


# What the control panel's Content-Security-Policy lets it ask: any address over https. The Pro server's
# is not known when the site is built: the signed list names it, and a NAS's can be any (ADR-0058 §4).
ADMIN_CONNECT = "connect-src 'self' https:;"


def compose_files():
    """The compose files of the Pro server on a NAS, as (path, name): one for each way in."""
    folder = os.path.join(ROOT, "server", "pro", "nas")
    return [(os.path.join(folder, name), name) for name in sorted(os.listdir(folder)) if name.endswith(".yaml")]


def option(name):
    """The value after `name` on the command line, or None."""
    if name in sys.argv:
        return sys.argv[sys.argv.index(name) + 1]
    return None


def add_app(source, site):
    """Puts Jellyfesh Web (a built folder or a release zip) at site/app/."""
    target = os.path.join(site, "app")
    shutil.rmtree(target, ignore_errors=True)
    if os.path.isdir(source):
        shutil.copytree(source, target)
    else:
        with zipfile.ZipFile(source) as archive:
            for member in archive.namelist():
                parts = member.replace("\\", "/").split("/")
                if member.startswith("/") or ".." in parts:
                    sys.exit(f"{source}: unsafe path {member!r}")
            archive.extractall(target)
    if not os.path.exists(os.path.join(target, "index.html")):
        sys.exit(f"{source}: no index.html, not a Jellyfesh Web build")


def release_files(version, assets_path, sums_path, base_url):
    """The download list of a published release, from its assets and SHA256SUMS.txt."""
    with open(assets_path, encoding="utf-8") as fh:
        assets = {a["name"]: a for a in json.load(fh).get("assets", [])}
    sums = {}
    with open(sums_path, encoding="utf-8") as fh:
        for line in fh:
            parts = line.split()
            if len(parts) == 2:
                sums[parts[1].lstrip("*")] = parts[0].lower()
    files = []
    for pattern, platform, label, kind in FILES:
        rx = re.compile("^" + pattern.replace("{v}", re.escape(version)) + "$")
        for name in sorted(assets):
            if rx.match(name):
                files.append(download(platform, label, version, name, f"{base_url}/{name}",
                                      assets[name].get("size", 0), sums.get(name, ""), kind))
    return files


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for block in iter(lambda: fh.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def inline(text):
    text = html.escape(text, quote=False)
    text = re.sub(r"`([^`]+)`", r"<code>\1</code>", text)
    text = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", text)
    text = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", r'<a href="\2">\1</a>', text)
    return text


def markdown(md):
    """The subset our docs use: headings, paragraphs, lists, tables, fences."""
    out, para, items, table, fence = [], [], [], [], None

    def flush():
        nonlocal para, items, table
        if para:
            out.append("<p>" + inline(" ".join(para)) + "</p>")
            para = []
        if items:
            out.append("<ul>" + "".join(f"<li>{inline(i)}</li>" for i in items) + "</ul>")
            items = []
        if table:
            rows = [r for r in table if not re.match(r"^\|\s*-", r)]
            cells = [[c.strip() for c in r.strip().strip("|").split("|")] for r in rows]
            head = "".join(f"<th>{inline(c)}</th>" for c in cells[0])
            body = "".join("<tr>" + "".join(f"<td>{inline(c)}</td>" for c in r) + "</tr>" for r in cells[1:])
            out.append(f'<div class="table"><table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table></div>')
            table = []

    for line in md.splitlines():
        if fence is not None:
            if line.startswith("```"):
                out.append("<pre><code>" + html.escape("\n".join(fence)) + "</code></pre>")
                fence = None
            else:
                fence.append(line)
            continue
        if line.startswith("```"):
            flush()
            fence = []
        elif m := re.match(r"^(#{1,4})\s+(.*)", line):
            flush()
            level = min(len(m.group(1)) + 1, 4)
            out.append(f"<h{level}>{inline(m.group(2))}</h{level}>")
        elif line.startswith("|"):
            if para or items:
                flush()
            table.append(line)
        elif m := re.match(r"^\s*[*-]\s+(.*)", line):
            if para or table:
                flush()
            items.append(m.group(1))
        elif line.startswith("  ") and items:
            items[-1] += " " + line.strip()
        elif not line.strip():
            flush()
        else:
            if table:
                flush()
            para.append(line.strip())
    flush()
    return "\n".join(out)


def page(title, body):
    return f"""<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{html.escape(title)} · Jellyfesh</title>
  <link rel="icon" href="{{root}}assets/icon-ice.svg" type="image/svg+xml">
  <link rel="stylesheet" href="{{root}}assets/site.css">
  <style>.prose table{{border-collapse:collapse;width:100%;font-size:14px}}.prose td,.prose th{{border-bottom:1px solid var(--line);padding:6px 8px;text-align:left;vertical-align:top}}.table{{overflow-x:auto}}.prose pre{{overflow-x:auto;background:var(--field-2);padding:12px;border-radius:10px;font-size:13px}}</style>
</head>
<body>
  <header class="top"><div class="wrap">
    <a class="brand" href="{{root}}index.html"><img src="{{root}}assets/icon-ice.svg" alt=""><span>Jellyfesh</span></a>
    <nav aria-label="Site"><a href="{{root}}index.html">Home</a><a href="{{root}}download.html">Download</a><a href="{{root}}privacy.html">Privacy</a></nav>
  </div></header>
  <main><section><div class="wrap prose">
{body}
  </div></section></main>
</body>
</html>
"""


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    if sys.argv[1] == "--page-shots":
        page_shots(sys.argv[2] if len(sys.argv) > 2 else None)
        return
    version = sys.argv[1].lstrip("v")
    base_url = option("--base-url")
    if base_url:
        base_url = base_url.rstrip("/")
    app = option("--app")
    releases = option("--releases")
    release_assets = option("--release-assets")
    sums = option("--sums")
    if release_assets and not (sums and base_url):
        sys.exit("--release-assets needs --sums and --base-url")
    dist = os.path.join(ROOT, "dist")
    site = os.path.join(dist, "site")
    shutil.rmtree(site, ignore_errors=True)
    shutil.copytree(os.path.join(ROOT, "website"), site)

    files = []
    present = sorted(os.listdir(dist)) if os.path.isdir(dist) and not (releases or release_assets) else []
    if release_assets:
        files = release_files(version, release_assets, sums, base_url)
    if releases:
        with open(releases, encoding="utf-8") as fh:
            earlier = json.load(fh)
        version = earlier.get("version", version)
        files = [f for f in earlier.get("files", []) if re.match(r"^https?://", f.get("url", ""))]
    for pattern, platform, label, kind in FILES:
        rx = re.compile("^" + pattern.replace("{v}", re.escape(version)) + "$")
        for name in present:
            if rx.match(name):
                path = os.path.join(dist, name)
                if base_url:
                    url = f"{base_url}/{name}"
                else:
                    os.makedirs(os.path.join(site, "downloads"), exist_ok=True)
                    shutil.copy2(path, os.path.join(site, "downloads", name))
                    url = f"downloads/{name}"
                files.append(download(platform, label, version, name, url, os.path.getsize(path), sha256(path), kind))
    manifest = {"version": version, "files": files}
    if app:
        add_app(app, site)
        manifest["web_app"] = "app/"
    with open(os.path.join(site, "releases.json"), "w", encoding="utf-8") as fh:
        json.dump(manifest, fh, indent=2)
    config = pro_codes_config()
    with open(os.path.join(site, "admin", "config.json"), "w", encoding="utf-8") as fh:
        json.dump(config, fh, indent=2)
    os.makedirs(os.path.join(site, "admin", "nas"), exist_ok=True)
    for path, name in compose_files():
        shutil.copy2(path, os.path.join(site, "admin", "nas", name))

    for name, _, _ in PAGE_SHOTS:
        if not os.path.exists(os.path.join(site, "assets", "shots", f"{name}-mock-server.webp")):
            print(f"warning: the home page's picture {name} is missing; run build_site.py --page-shots")

    shots = []
    os.makedirs(os.path.join(site, "assets", "shots"), exist_ok=True)
    shot_dir = os.path.join(ROOT, "docs", "screenshots", "linux")
    if os.path.isdir(shot_dir):
        for name in sorted(os.listdir(shot_dir)):
            if name.endswith(".png"):
                caption = shot_caption(os.path.splitext(name)[0])
                add_shot(shots, site, os.path.join(shot_dir, name), f"Jellyfesh on Linux with sample music: {caption}",
                         f"Linux: {caption} (sample music)")
    web_dir = os.path.join(ROOT, "docs", "screenshots", "web")
    for stem, caption in WEB_SHOTS:
        path = os.path.join(web_dir, f"{stem}-mock-server.png")
        if os.path.exists(path):
            add_shot(shots, site, path, f"Jellyfesh Web with sample music: {caption}", f"Web: {caption} (sample music)")
    with open(os.path.join(site, "shots.json"), "w", encoding="utf-8") as fh:
        json.dump(shots, fh, indent=2)

    notes = os.path.join(ROOT, "docs", "releases", f"v{version}.md")
    os.makedirs(os.path.join(site, "releases"), exist_ok=True)
    if os.path.exists(notes):
        body = markdown(open(notes, encoding="utf-8").read())
        html_page = page(f"Release {version}", body).replace("{root}", "../")
        for name in (f"v{version}.html", "latest.html"):
            with open(os.path.join(site, "releases", name), "w", encoding="utf-8") as fh:
                fh.write(html_page)
    notices = os.path.join(ROOT, "THIRD_PARTY_NOTICES.md")
    if os.path.exists(notices):
        body = markdown(open(notices, encoding="utf-8").read())
        with open(os.path.join(site, "THIRD_PARTY_NOTICES.html"), "w", encoding="utf-8") as fh:
            fh.write(page("Third-party notices", body).replace("{root}", ""))
    web = ", Jellyfesh Web at app/" if app else ""
    print(f"site: {site} ({len(files)} downloads, {len(shots)} screenshots{web})")


if __name__ == "__main__":
    main()
