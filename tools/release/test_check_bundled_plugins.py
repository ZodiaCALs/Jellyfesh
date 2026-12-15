#!/usr/bin/env python3
"""Tests of check_bundled_plugins.py (ADR-0033 §1), with stand-in packages:

    python3 tools/release/test_check_bundled_plugins.py
"""
import contextlib
import io
import os
import sys
import tarfile
import tempfile
import unittest
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check_bundled_plugins as check  # noqa: E402

NETEASE = "community.unofficial.netease.jfpkg"
QQMUSIC = "community.unofficial.qqmusic.jfpkg"
SUBSONIC = "org.jellyfesh.subsonic.jfpkg"


def files(folder, paths):
    """Empty files at these paths under folder; returns folder."""
    for path in paths:
        full = os.path.join(folder, *path.split("/"))
        os.makedirs(os.path.dirname(full), exist_ok=True)
        open(full, "wb").close()
    return folder


def archive(path, members):
    """A zip archive at path with these members: name -> bytes."""
    with zipfile.ZipFile(path, "w") as z:
        for name, data in members.items():
            z.writestr(name, data)
    return path


def zipped(members):
    """The bytes of a zip archive with these members."""
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as z:
        for name, data in members.items():
            z.writestr(name, data)
    return buffer.getvalue()


def run(*argv):
    """main()'s exit code, and what it printed to stdout and stderr."""
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = check.main(list(argv))
    return code, out.getvalue(), err.getvalue()


class Expected(unittest.TestCase):
    def test_the_repository_has_both_unofficial_plugins(self):
        self.assertEqual(check.expected(), [NETEASE, QQMUSIC])

    def test_a_folder_without_a_manifest_is_no_plugin(self):
        with tempfile.TemporaryDirectory() as d:
            files(d, ["common/Cargo.toml"])
            os.makedirs(os.path.join(d, "radio"))
            with open(os.path.join(d, "radio", "manifest.toml"), "w") as f:
                f.write('name = "x"\nid = "community.unofficial.radio"\n')
            self.assertEqual(check.expected(d), ["community.unofficial.radio.jfpkg"])

    def test_an_unofficial_plugin_must_say_so_in_its_id(self):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "radio"))
            with open(os.path.join(d, "radio", "manifest.toml"), "w") as f:
                f.write('id = "org.example.radio"\n')
            with self.assertRaises(check.Problem):
                check.expected(d)

    def test_the_list_for_stand_in_packages(self):
        code, out, _ = run("--expected")
        self.assertEqual(code, 0)
        self.assertEqual(out.split(), [NETEASE, QQMUSIC])


class Folders(unittest.TestCase):
    def test_a_direct_download_with_both_passes(self):
        with tempfile.TemporaryDirectory() as d:
            files(d, [f"share/org.jellyfesh.Jellyfesh/plugins/{n}" for n in (SUBSONIC, NETEASE, QQMUSIC)])
            code, out, err = run("--direct", d)
            self.assertEqual(code, 0, err)
            self.assertIn(NETEASE, out)

    def test_the_linux_tarball_is_read_without_extracting_it(self):
        with tempfile.TemporaryDirectory() as d:
            top = os.path.join(d, "Jellyfesh-0.1.1-Linux-x86_64")
            files(top, [f"files/share/org.jellyfesh.Jellyfesh/plugins/{n}" for n in (SUBSONIC, NETEASE, QQMUSIC)])
            tarball = os.path.join(d, "Jellyfesh-0.1.1-Linux-x86_64.tar.gz")
            with tarfile.open(tarball, "w:gz") as archive:
                archive.add(top, arcname=os.path.basename(top))
            code, out, err = run("--direct", tarball)
            self.assertEqual(code, 0, err)
            self.assertIn(QQMUSIC, out)
            broken = os.path.join(d, "broken.tar.gz")
            with open(broken, "wb") as f:
                f.write(b"not a tarball")
            code, _, err = run("--direct", broken)
            self.assertEqual(code, 1)
            self.assertIn("not a gzipped tarball", err)

    def test_a_direct_download_without_one_fails_and_names_it(self):
        with tempfile.TemporaryDirectory() as d:
            files(d, [f"Plugins/{SUBSONIC}", f"Plugins/{NETEASE}"])
            code, _, err = run("--direct", d)
            self.assertEqual(code, 1)
            self.assertIn(f"direct download without {QQMUSIC}", err)

    def test_a_store_package_with_one_fails_and_names_it(self):
        with tempfile.TemporaryDirectory() as d:
            files(d, [f"Plugins/{SUBSONIC}", f"Plugins/{QQMUSIC}"])
            code, _, err = run("--store", d)
            self.assertEqual(code, 1)
            self.assertIn(f"store package with {QQMUSIC}", err)

    def test_a_store_package_with_official_plugins_only_passes(self):
        with tempfile.TemporaryDirectory() as d:
            files(d, [f"Plugins/{SUBSONIC}"])
            self.assertEqual(run("--store", d)[0], 0)

    def test_a_store_package_without_plugins_passes_with_a_warning(self):
        with tempfile.TemporaryDirectory() as d:
            code, _, err = run("--store", d)
            self.assertEqual(code, 0)
            self.assertIn("holds no plugins at all", err)

    def test_every_path_is_checked(self):
        with tempfile.TemporaryDirectory() as good, tempfile.TemporaryDirectory() as bad:
            files(good, [NETEASE, QQMUSIC])
            files(bad, [NETEASE])
            code, _, err = run("--direct", good, "--direct", bad, "--store", good)
            self.assertEqual(code, 1)
            self.assertIn(f"{bad} is a direct download without {QQMUSIC}", err)
            self.assertIn(f"{good} is a store package with {NETEASE}, {QQMUSIC}", err)

    def test_a_link_to_a_folder_is_not_followed(self):
        with tempfile.TemporaryDirectory() as d, tempfile.TemporaryDirectory() as elsewhere:
            files(elsewhere, [NETEASE, QQMUSIC])
            os.makedirs(os.path.join(d, "image"))
            try:
                os.symlink(elsewhere, os.path.join(d, "image", "Applications"))
            except OSError:
                self.skipTest("no symbolic links here")
            self.assertEqual(check.packages(d), set())


class Archives(unittest.TestCase):
    def test_an_apk_holds_its_assets(self):
        with tempfile.TemporaryDirectory() as d:
            apk = archive(os.path.join(d, "app.apk"), {
                "classes.dex": b"",
                f"assets/plugins/{SUBSONIC}": b"",
                f"assets/plugins/{NETEASE}": b"",
                f"assets/plugins/{QQMUSIC}": b"",
            })
            self.assertEqual(run("--direct", apk)[0], 0)

    def test_an_app_bundle_with_an_unofficial_plugin_fails(self):
        with tempfile.TemporaryDirectory() as d:
            aab = archive(os.path.join(d, "app.aab"), {
                f"base/assets/plugins/{SUBSONIC}": b"",
                f"base/assets/plugins/{NETEASE}": b"",
            })
            code, _, err = run("--store", aab)
            self.assertEqual(code, 1)
            self.assertIn(NETEASE, err)

    def test_the_packages_inside_a_bundle_are_read(self):
        with tempfile.TemporaryDirectory() as d:
            bundle = archive(os.path.join(d, "Jellyfesh.msixbundle"), {
                "AppxMetadata/AppxBundleManifest.xml": b"<Bundle/>",
                "Jellyfesh_1.0.0.0_x64.msix": zipped({f"Plugins/{SUBSONIC}": b""}),
                "Jellyfesh_1.0.0.0_arm64.msix": zipped({f"Plugins/{SUBSONIC}": b"", f"Plugins/{QQMUSIC}": b""}),
            })
            self.assertEqual(check.packages(bundle), {SUBSONIC, QQMUSIC})
            code, _, err = run("--store", bundle)
            self.assertEqual(code, 1)
            self.assertIn(QQMUSIC, err)

    def test_windows_paths_in_an_archive(self):
        with tempfile.TemporaryDirectory() as d:
            web = archive(os.path.join(d, "Web.zip"), {f"plugins\\{NETEASE}": b"", f"plugins/{QQMUSIC}": b""})
            self.assertEqual(check.packages(web), {NETEASE, QQMUSIC})

    def test_a_broken_archive_is_a_problem(self):
        with tempfile.TemporaryDirectory() as d:
            apk = os.path.join(d, "app.apk")
            with open(apk, "wb") as f:
                f.write(b"not a zip")
            code, _, err = run("--direct", apk)
            self.assertEqual(code, 1)
            self.assertIn("not a zip archive", err)


class Other(unittest.TestCase):
    def test_an_unknown_file_or_a_missing_path_is_a_problem(self):
        with tempfile.TemporaryDirectory() as d:
            setup = os.path.join(d, "Setup.exe")
            open(setup, "wb").close()
            self.assertIn("is not a folder", run("--direct", setup)[2])
            self.assertIn("does not exist", run("--store", os.path.join(d, "gone"))[2])

    @unittest.skipIf(sys.platform == "darwin", "disk images are read on macOS")
    def test_a_disk_image_needs_macos(self):
        with tempfile.TemporaryDirectory() as d:
            dmg = os.path.join(d, "Jellyfesh.dmg")
            open(dmg, "wb").close()
            code, _, err = run("--direct", dmg)
            self.assertEqual(code, 1)
            self.assertIn("needs macOS (hdiutil)", err)

    def test_nothing_to_check_is_a_usage_error(self):
        with self.assertRaises(SystemExit) as stop, contextlib.redirect_stderr(io.StringIO()):
            check.main([])
        self.assertEqual(stop.exception.code, 2)


if __name__ == "__main__":
    unittest.main()
