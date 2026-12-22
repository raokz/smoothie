import contextlib
import io
import json
import os
import re
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import support

hook = support.load("browser-hook")
ALL_BROWSERS = list(hook.BROWSERS)
ALL_CHROMIUM = hook.CHROMIUM

PACMAN_HOOK = support.REPO / "root/etc/pacman.d/hooks/smoothie-browsers.hook"


class BrowserHook(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp()).resolve()
        self.addCleanup(shutil.rmtree, self.root)
        self.addCleanup(os.umask, os.umask(0o022))
        for name, value in (("TOP", self.root), ("OWNER", os.getuid())):
            patcher = mock.patch.object(hook, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        self.firefox = self.root / "usr/lib/firefox"
        self.zen = self.root / "opt/zen-browser-bin"
        for browser in (self.firefox, self.zen):
            (browser / "defaults/pref").mkdir(parents=True)
            (browser / "application.ini").write_text("[App]\n")
            (browser / "defaults/pref/channel-prefs.js").write_text("")
        self.gone = self.root / "usr/lib/librewolf"
        browsers = [self.firefox, self.zen, self.gone]
        patcher = mock.patch.object(hook, "BROWSERS", browsers)
        patcher.start()
        self.addCleanup(patcher.stop)
        self.chromium = self.root / "usr/lib/chromium"
        self.initial = self.chromium / "initial_preferences"
        patcher = mock.patch.object(hook, "CHROMIUM", self.chromium)
        patcher.start()
        self.addCleanup(patcher.stop)

    def install_chromium(self):
        self.chromium.mkdir(parents=True)
        (self.chromium / "chromium").write_text("")
        for path, text in hook.changes():
            path.write_text(text)

    def test_an_installed_browser_gets_both_files(self):
        self.assertEqual(len(hook.pending()), 4)
        hook.apply()
        for browser in (self.firefox, self.zen):
            self.assertEqual((browser / "smoothie.cfg").read_text(), hook.CFG_JS)
            self.assertEqual((browser / "defaults/pref/smoothie.js").read_text(), hook.PREFS_JS)
        self.assertEqual(hook.pending(), [])

    def test_a_changed_file_is_written_again(self):
        hook.apply()
        (self.zen / "smoothie.cfg").write_text("// old\n")
        self.assertEqual(hook.pending(), [f"{self.zen / 'smoothie.cfg'} (the browser follows Smoothie's theme)"])
        hook.apply()
        self.assertEqual((self.zen / "smoothie.cfg").read_text(), hook.CFG_JS)

    def test_a_removed_browser_leaves_nothing_of_ours(self):
        (self.gone / "defaults/pref").mkdir(parents=True)
        (self.gone / "smoothie.cfg").write_text(hook.CFG_JS)
        (self.gone / "defaults/pref/smoothie.js").write_text(hook.PREFS_JS)
        self.assertIn(f"remove {self.gone / 'smoothie.cfg'} (its browser is gone)", hook.pending())
        hook.apply()
        self.assertFalse(self.gone.exists())

    def test_a_removed_browser_keeps_what_isnt_ours(self):
        (self.gone / "defaults/pref").mkdir(parents=True)
        (self.gone / "smoothie.cfg").write_text(hook.CFG_JS)
        (self.gone / "profile-leftover").write_text("")
        hook.apply()
        self.assertFalse((self.gone / "smoothie.cfg").exists())
        self.assertFalse((self.gone / "defaults").exists())
        self.assertTrue((self.gone / "profile-leftover").exists())

    def test_the_browser_folder_comes_from_the_prefix_then_usr_then_home(self):
        # a package install has no ~/.local/share/smoothie/browser, so that folder is only the last try
        cfg = hook.CFG_JS
        order = [cfg.index('env.get("SMOOTHIE_PREFIX")'), cfg.index('"/usr"]'),
                 cfg.index('[".local", "share", "smoothie", "browser"]'),
                 cfg.index("folders.find(candidate => candidate.exists())")]
        self.assertEqual(order, sorted(order))
        self.assertIn("/share/smoothie/browser`", cfg)

    def test_the_pacman_hook_watches_every_browser(self):
        targets = re.findall(r"^Target = (.+)$", PACMAN_HOOK.read_text(), re.MULTILINE)
        self.assertEqual(sorted(targets),
                         sorted([f"{str(browser)[1:]}/application.ini" for browser in ALL_BROWSERS]
                                + [f"{str(ALL_CHROMIUM)[1:]}/chromium"]))

    def test_chromium_starts_on_the_gtk_theme(self):
        self.install_chromium()
        self.assertEqual(hook.pending(),
                         [f"{self.initial} (new Chromium profiles follow Smoothie's theme)"])
        hook.apply()
        self.assertEqual(json.loads(self.initial.read_text()),
                         {"extensions": {"theme": {"system_theme": 1}}})
        self.assertEqual(self.initial.stat().st_mode & 0o777, 0o644)
        self.assertEqual(hook.pending(), [])

    def test_no_chromium_no_file(self):
        hook.apply()
        self.assertFalse(self.chromium.exists())

    def test_chromium_keeps_an_initial_preferences_that_isnt_ours(self):
        self.install_chromium()
        for theirs in (b'{"homepage": "https://example.org"}', b"\xff\xfe", b""):
            self.initial.write_bytes(theirs)
            self.assertEqual(hook.pending(), [])
            hook.apply()
            self.assertEqual(self.initial.read_bytes(), theirs)

    def test_a_link_at_chromiums_file_is_not_followed(self):
        self.install_chromium()
        self.initial.symlink_to(self.root / "elsewhere")
        hook.apply()
        self.assertFalse((self.root / "elsewhere").exists())

    def test_ours_makes_way_for_a_master_preferences(self):
        self.install_chromium()
        hook.apply()
        (self.chromium / "master_preferences").write_text("{}")
        hook.apply()
        self.assertFalse(self.initial.exists())
        self.assertEqual(hook.pending(), [])

    def test_a_removed_chromium_leaves_nothing_of_ours(self):
        self.install_chromium()
        hook.apply()
        (self.chromium / "chromium").unlink()
        hook.apply()
        self.assertFalse(self.chromium.exists())

    def test_a_removed_chromium_keeps_a_file_that_isnt_ours(self):
        self.chromium.mkdir(parents=True)
        self.initial.write_text("{}")
        hook.apply()
        self.assertEqual(self.initial.read_text(), "{}")

    def run_it(self, *args):
        out, err = io.StringIO(), io.StringIO()
        with mock.patch.object(hook.sys, "argv", ["browser-hook", *args]), \
                mock.patch.object(hook.os, "geteuid", lambda: 0), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = hook.main()
        return code, out.getvalue(), err.getvalue()

    def assert_only_firefox_refused(self, why):
        self.assertIn(why, self.run_it("check")[2])
        code, _, err = self.run_it()
        self.assertEqual(code, 1)
        self.assertIn(why, err)
        self.assertTrue((self.zen / "smoothie.cfg").is_file())
        self.assertTrue(self.initial.is_file())
        code, out, _ = self.run_it("check")
        self.assertEqual((code, out), (0, ""), "check lists only what apply can clear")

    def test_a_browser_others_can_write_to_is_left_alone_and_the_rest_get_theirs(self):
        self.install_chromium()
        for folder in (self.firefox, self.firefox / "defaults", self.firefox / "defaults/pref"):
            with self.subTest(folder=folder):
                (self.firefox / "smoothie.cfg").unlink(missing_ok=True)
                folder.chmod(0o777)
                self.assert_only_firefox_refused(f"{folder} can be changed by other users")
                self.assertFalse((self.firefox / "smoothie.cfg").exists())
                folder.chmod(0o755)

    def test_a_linked_folder_is_left_alone_wherever_it_leads(self):
        self.install_chromium()
        elsewhere = self.root / "elsewhere"
        shutil.move(self.firefox / "defaults/pref", elsewhere)
        (elsewhere / "smoothie.js").unlink()
        (self.firefox / "defaults/pref").symlink_to(elsewhere)
        self.assert_only_firefox_refused("defaults/pref is a link")
        self.assertFalse((elsewhere / "smoothie.js").exists())

    def test_a_link_at_our_file_is_replaced_not_written_through(self):
        secret = self.root / "secret"
        secret.write_text("precious")
        (self.firefox / "smoothie.cfg").symlink_to(secret)
        self.assertEqual(self.run_it()[0], 0)
        self.assertFalse((self.firefox / "smoothie.cfg").is_symlink())
        self.assertEqual(secret.read_text(), "precious")

    def test_nothing_is_removed_from_a_folder_others_can_write_to(self):
        self.gone.mkdir(parents=True)
        (self.gone / "smoothie.cfg").write_text(hook.CFG_JS)
        self.gone.chmod(0o777)
        self.assertEqual(self.run_it()[0], 1)
        self.assertTrue((self.gone / "smoothie.cfg").exists())

    def test_someones_folder_with_nothing_of_a_browser_in_it_is_no_news(self):
        self.run_it()
        self.gone.mkdir(parents=True)
        self.gone.chmod(0o777)
        self.assertEqual(self.run_it(), (0, "", ""))
        self.assertTrue(self.gone.exists())


if __name__ == "__main__":
    unittest.main()
