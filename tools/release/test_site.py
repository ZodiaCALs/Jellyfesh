#!/usr/bin/env python3
"""Checks the website's sources (website/), without building it:

    python3 tools/release/test_site.py      # exits 1 and names each problem

* every string a page uses (data-i18n, data-i18n-alt) is in all four of
  site.js's languages, with the same {placeholders} as the English;
* every file a page links under assets/ exists, and the home page's
  pictures are the ones build_site.py's PAGE_SHOTS makes;
* every screenshot on the home page is sample content (Jellyfesh Web against
  the mock servers: its name ends in -mock-server), and the page says so;
* every picture states its size, so nothing moves when it loads, and every
  one below the hero loads lazily;
* every film in assets/video/ is on the films page, with its poster, the size
  its download states and nothing loaded before it is played; the home page
  shows the newest, and links to a film (films.html#v0.1.0, from the README
  and the release notes too) lead to one;
* the owner's control panel (admin/, ADR-0032 §4) is linked from no page,
  asks search engines to leave it out, runs only the site's own scripts and
  talks only over https, and build_site.py gives it the list the apps of the
  build read and the compose files of the Pro server on a NAS (ADR-0058);
* no page and no string calls Jellyfesh a public beta, in any language: v0.1.0
  is a full release (the legal drafts, which legal_pages.py turns into
  website/legal/, are checked with legal/).
"""
import json
import os
import re
import sys
from html.parser import HTMLParser

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
WEBSITE = os.path.join(ROOT, "website")
LANGS = ["en", "zh-Hans", "zh-Hant", "ja"]
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from build_site import ADMIN_CONNECT, PAGE_SHOTS, compose_files, pro_codes_config  # noqa: E402


def strings():
    """site.js's STRINGS as {language: {key: text}}."""
    source = open(os.path.join(WEBSITE, "assets", "site.js"), encoding="utf-8").read()
    tables = {}
    for match in re.finditer(r'^  "?([\w-]+)"?: \{\n(.*?)^  \},$', source, re.S | re.M):
        tables[match.group(1)] = {k: json.loads(v) for k, v in
                                  re.findall(r'"([\w.]+)": ("(?:[^"\\]|\\.)*")', match.group(2))}
    return tables


class Page(HTMLParser):
    """The keys, links, pictures and films of one page."""

    def __init__(self):
        super().__init__()
        self.keys, self.links, self.images = set(), [], []
        self.ids, self.films, self.sizes = set(), [], {}

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if a.get("id"):
            self.ids.add(a["id"])
        if tag == "video":
            self.films.append(a)
        if tag == "source" and a.get("src"):
            self.films[-1]["src"] = a["src"]
        if a.get("data-size"):
            self.sizes[a["href"]] = a["data-size"]
        for name in ("data-i18n", "data-i18n-alt"):
            if a.get(name):
                self.keys.add(a[name])
        for name in ("src", "href", "poster"):
            if a.get(name):
                self.links.append(a[name])
        if a.get("srcset"):
            self.links += [part.split()[0] for part in a["srcset"].split(",")]
        if tag == "img":
            self.images.append(a)


def pages():
    out = {}
    for name in sorted(os.listdir(WEBSITE)):
        if name.endswith(".html"):
            page = Page()
            page.feed(open(os.path.join(WEBSITE, name), encoding="utf-8").read())
            out[name] = page
    return out


def test_every_string_in_every_language(problems):
    tables = strings()
    if sorted(tables) != sorted(LANGS):
        problems.append(f"site.js has languages {sorted(tables)}, expected {LANGS}")
        return
    for name, page in pages().items():
        for key in sorted(page.keys):
            for lang in LANGS:
                if not tables[lang].get(key, "").strip():
                    problems.append(f"{name}: {key} has no {lang} text")
    for key, text in tables["en"].items():
        want = sorted(re.findall(r"\{(\w+)\}", text))
        for lang in LANGS[1:]:
            if key in tables[lang] and sorted(re.findall(r"\{(\w+)\}", tables[lang][key])) != want:
                problems.append(f"{key}: {lang} has other placeholders than the English")


def test_links_and_pictures(problems):
    made = {f"assets/shots/{name}-mock-server.webp" for name, _, _ in PAGE_SHOTS}
    for name, page in pages().items():
        for link in page.links:
            if not link.startswith("assets/"):
                continue  # pages, the app and files the build writes (releases/, downloads)
            if not os.path.exists(os.path.join(WEBSITE, link)):
                problems.append(f"{name}: {link} does not exist")
            if link.startswith("assets/shots/") and link not in made:
                problems.append(f"{name}: {link} is not one of build_site.py's PAGE_SHOTS")
        for link in page.links:
            if link.startswith("#") and link[1:] not in page.ids:
                problems.append(f"{name}: a link goes to {link}, which is not on the page")
    home = pages()["index.html"]
    used = {link for link in home.links if link.startswith("assets/shots/")}
    for link in sorted(made - used):
        problems.append(f"index.html: PAGE_SHOTS makes {link}, which the page doesn't use")


def test_screenshots_are_labelled_samples(problems):
    home = pages()["index.html"]
    for link in home.links:
        if link.startswith("assets/shots/") and not link.endswith("-mock-server.webp"):
            problems.append(f"index.html: {link} is not named as sample content (-mock-server)")
    if "hero.sample" not in home.keys or "fx.note" not in home.keys:
        problems.append("index.html: the sample-music captions (hero.sample, fx.note) are missing")


def test_pictures_keep_their_place(problems):
    for name, page in pages().items():
        for img in page.images:
            src = img.get("src", "")
            if not (img.get("width") and img.get("height")):
                problems.append(f"{name}: <img src={src}> has no width and height")
            shot = src.startswith("assets/shots/")
            hero = img.get("fetchpriority") == "high" or "now-playing-lyrics-artwork-dark-phone" in src
            if name == "index.html" and shot and not hero and img.get("loading") != "lazy":
                problems.append(f"{name}: <img src={src}> below the hero should load lazily")


def test_films(problems):
    found = pages()
    films = found["films.html"]
    shown = [film["src"] for film in films.films]
    for name in sorted(os.listdir(os.path.join(WEBSITE, "assets", "video"))):
        path = f"assets/video/{name}"
        if name.endswith(".mp4") and path not in shown:
            problems.append(f"films.html: {path} is on the website, but not on its films page")
        if os.path.getsize(os.path.join(WEBSITE, path)) > 50 * 1024 ** 2:
            problems.append(f"{path}: over 50 MB, more than GitHub recommends for a file")
    if found["index.html"].films[0]["src"] != shown[0]:
        problems.append(f"index.html: its film is not the newest on films.html ({shown[0]})")
    for name, page in found.items():
        for film in page.films:
            if film.get("preload") != "none":
                problems.append(f'{name}: {film["src"]} would load before it is played (preload="none")')
            if not (film.get("poster") and film.get("width") and film.get("height") and "controls" in film):
                problems.append(f'{name}: {film["src"]} needs a poster, its width and height, and controls')
        for path, stated in page.sizes.items():
            file = os.path.join(WEBSITE, path)
            size = f"{os.path.getsize(file) / 1024 ** 2:.0f} MB" if os.path.exists(file) else stated
            if size != stated:
                problems.append(f"{name}: {path} is {size}, not {stated}")
        for link in page.links:
            if link.startswith("films.html#") and link.partition("#")[2] not in films.ids:
                problems.append(f"{name}: {link} is not on the films page")
    for name in ("README.md", os.path.join("docs", "releases", "v0.0.7.md")):
        text = open(os.path.join(ROOT, name), encoding="utf-8").read()
        for anchor in re.findall(r"/films\.html#([\w.-]+)", text):
            if anchor not in films.ids:
                problems.append(f"{name}: films.html#{anchor} is not on the films page")
        for path in re.findall(r'(?:src|href)="(website/[^"]+)"', text):
            if not os.path.exists(os.path.join(ROOT, path)):
                problems.append(f"{name}: {path} does not exist")


def test_controller_stays_out_of_sight(problems):
    for name, page in pages().items():
        for link in page.links:
            if link.split("/")[0] == "admin":
                problems.append(f"{name}: links to the Pro codes controller ({link})")
    admin = Page()
    source = open(os.path.join(WEBSITE, "admin", "index.html"), encoding="utf-8").read()
    admin.feed(source)
    if '<meta name="robots" content="noindex, nofollow">' not in source:
        problems.append("admin/index.html: search engines aren't asked to leave it out (robots noindex, nofollow)")
    policy = re.search(r'http-equiv="Content-Security-Policy" content="([^"]+)"', source)
    if not policy or ADMIN_CONNECT not in policy.group(1) or "'unsafe" in policy.group(1):
        problems.append("admin/index.html: its Content-Security-Policy must let it ask addresses over https only, "
                        "and run only the site's own scripts and styles")
    for link in admin.links:
        if not link.startswith("https://") and not os.path.exists(os.path.normpath(os.path.join(WEBSITE, "admin", link))):
            problems.append(f"admin/index.html: {link} does not exist")
    keys = "3:" + "ab" * 32
    want = [
        ({}, ("ZodiaCALs/Jellyfesh", "pro-codes", "pro-codes.json", "")),
        ({"GITHUB_REPOSITORY": "someone/fork", "JF_LICENCE_PUBLIC_KEYS": keys},
         ("someone/fork", "pro-codes", "pro-codes.json", keys)),
        ({"GITHUB_REPOSITORY": "someone/fork",
          "JF_PRO_CODES_URL": "https://raw.githubusercontent.com/other/codes/main/list/pro.json"},
         ("other/codes", "main", "list/pro.json", "")),
    ]
    for environ, (repository, branch, path, public_keys) in want:
        got = pro_codes_config(environ)
        if got != {"repository": repository, "branch": branch, "path": path, "public_keys": public_keys,
                   "server_url": ""}:
            problems.append(f"build_site.pro_codes_config({environ}) gave {got}")
    # The Pro server (ADR-0043): its origin in the config, and nothing else.
    server = "https://jellyfesh-pro.example.workers.dev"
    for environ, origin in [({"JF_PRO_SERVER_URL": server + "/"}, server), ({"JF_PRO_SERVER_URL": server + "/v1"}, ""),
                            ({"JF_PRO_SERVER_URL": "http://insecure.example"}, ""), ({}, "")]:
        if pro_codes_config(environ)["server_url"] != origin:
            problems.append(f"build_site.pro_codes_config({environ}) gave server_url {pro_codes_config(environ)['server_url']!r}")
    # The compose files the Server page reads (ADR-0058 §4): each that it names is there, and names the
    # image and the guide by this project, which the page puts its own repository's in place of.
    nas = open(os.path.join(WEBSITE, "admin", "nas.js"), encoding="utf-8").read()
    named = re.findall(r"file: '([\w.-]+)'", nas)
    files = {name: open(path, encoding="utf-8").read() for path, name in compose_files()}
    if len(named) != 3 or sorted(named) != sorted(files):
        problems.append(f"admin/nas.js names {named}, and server/pro/nas/ has {sorted(files)}")
    for name, text in files.items():
        for part in ("image: ghcr.io/zodiacals/jellyfesh-pro-server",
                     "https://github.com/ZodiaCALs/jellyfesh/blob/main/docs/pro-server.md"):
            if part not in text:
                problems.append(f"server/pro/nas/{name}: has no {part}, which the control panel looks for")
    for name, secret in re.findall(r"file: '([\w.-]+)', secret: '([^']+)'", nas):
        if secret not in files.get(name, ""):
            problems.append(f"server/pro/nas/{name}: has no {secret}, which the control panel says to replace")


def test_no_public_beta(problems):
    words = re.compile(r"public beta|公开测试|公開測試|パブリックベータ", re.I)
    for name in sorted(os.listdir(WEBSITE)):
        if name.endswith(".html") and words.search(open(os.path.join(WEBSITE, name), encoding="utf-8").read()):
            problems.append(f"{name}: calls Jellyfesh a public beta")
    for lang, table in strings().items():
        for key, text in sorted(table.items()):
            if words.search(text):
                problems.append(f"site.js: {key} calls Jellyfesh a public beta in {lang}")


def main():
    problems = []
    for test in (test_every_string_in_every_language, test_links_and_pictures,
                 test_screenshots_are_labelled_samples, test_pictures_keep_their_place,
                 test_films, test_controller_stays_out_of_sight, test_no_public_beta):
        test(problems)
    for problem in problems:
        print(problem)
    print(f"{len(problems)} problem(s)" if problems else "website: all checks passed")
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
