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

patch = support.load("vscode-patch")
FILES = {name: getattr(patch, name) for name in ("ROOT", "PROGRAM", "APP", "HTML", "LOADER", "PRODUCT")}
PACMAN_HOOK = support.REPO / "root/etc/pacman.d/hooks/smoothie-vscode.hook"
PAGE = "<html>\n\t<head>\n\t</head>\n</html>\n"


class VSCodePatch(unittest.TestCase):
    def setUp(self):
        self.top = Path(tempfile.mkdtemp()).resolve()
        self.addCleanup(shutil.rmtree, self.top)
        places = {name: self.top / path.relative_to("/") for name, path in FILES.items()}
        for name, value in {**places, "TOP": self.top, "OWNER": os.getuid()}.items():
            patcher = mock.patch.object(patch, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        old = os.umask(0o022)
        self.addCleanup(os.umask, old)
        self.secret = self.top / "secret"
        self.secret.write_text("precious\n")

    def install(self):
        patch.HTML.parent.mkdir(parents=True)
        patch.PROGRAM.write_text("")
        patch.HTML.write_text(PAGE)
        patch.PRODUCT.write_text(json.dumps(
            {"version": "1", "checksums": {patch.PAGE: patch.checksum(PAGE.encode()), "other": "kept"}}))

    def run_it(self, *args, uid=0):
        out, err = io.StringIO(), io.StringIO()
        with mock.patch.object(patch.sys, "argv", ["vscode-patch", *args]), \
                mock.patch.object(patch.os, "geteuid", lambda: uid), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = patch.main()
        return code, out.getvalue(), err.getvalue()

    def files(self):
        return {path: path.read_bytes() for path in self.top.rglob("*")
                if path.is_file() and not path.is_symlink()}

    def assert_refused(self, why):
        before = self.files()
        code, out, err = self.run_it("check", uid=1000)
        self.assertEqual((code, out), (0, ""), "check lists only what apply can clear")
        self.assertIn(why, err)
        code, out, err = self.run_it()
        self.assertEqual((code, out), (1, ""))
        self.assertIn(why, err)
        self.assertEqual(self.files(), before)
        return err

    def test_a_fresh_vs_code_is_patched_once(self):
        self.install()
        code, out, _ = self.run_it("check", uid=1000)
        self.assertEqual((code, len(out.splitlines())), (1, 3))
        self.assertEqual(self.run_it(), (0, "", ""))
        page = patch.HTML.read_text()
        self.assertEqual(page.count(patch.TAG), 1)
        self.assertEqual(patch.LOADER.read_text(), patch.LOADER_JS)
        sums = json.loads(patch.PRODUCT.read_text())["checksums"]
        self.assertEqual(sums, {patch.PAGE: patch.checksum(page.encode()), "other": "kept"})
        for path in (patch.HTML, patch.LOADER, patch.PRODUCT):
            self.assertEqual(path.stat().st_mode & 0o777, 0o644)
        self.assertEqual(self.run_it("check", uid=1000), (0, "", ""))

    def test_a_run_cut_short_is_finished_by_the_next(self):
        for cut in (1, 2):
            with self.subTest(written=cut):
                shutil.rmtree(patch.ROOT, ignore_errors=True)
                self.install()
                for _, path, text in patch.changes()[:cut]:
                    patch.written(path, text, 0o644)
                self.assertEqual(self.run_it()[0], 0)
                self.assertEqual(self.run_it("check"), (0, "", ""))

    def test_no_vs_code_nothing_to_say(self):
        self.assertEqual(self.run_it(), (0, "", ""))
        patch.LOADER.parent.mkdir(parents=True)
        patch.LOADER.write_text("left by an uninstall")
        patch.ROOT.chmod(0o777)
        self.assertEqual(self.run_it(), (0, "", ""))

    def test_only_root_applies(self):
        self.install()
        with self.assertRaises(SystemExit):
            self.run_it(uid=1000)

    def test_a_folder_others_can_write_to_is_refused(self):
        self.install()
        for folder in (patch.ROOT, patch.APP, patch.HTML.parent):
            for mode in (0o775, 0o757):
                with self.subTest(folder=folder, mode=oct(mode)):
                    folder.chmod(mode)
                    self.assertIn(f"sudo rm -rf {patch.ROOT}", self.assert_refused(f"{folder} can be changed"))
                    folder.chmod(0o755)

    def test_another_users_folder_is_refused(self):
        self.install()
        real = os.lstat

        def theirs(path, *args, **kwargs):
            found = real(path, *args, **kwargs)
            if Path(path) != patch.APP:
                return found
            return os.stat_result([*found[:4], os.getuid() + 1, *found[5:]])

        with mock.patch.object(support.shared("smoothie_files").os, "lstat", theirs):
            self.assert_refused(f"{patch.APP} belongs to another user")

    def test_a_folder_vs_code_ships_group_writable_beside_ours_is_fine(self):
        self.install()
        (patch.APP / "node-compile-cache").mkdir()
        (patch.APP / "node-compile-cache").chmod(0o775)
        self.assertEqual(self.run_it()[0], 0)

    def test_a_linked_folder_is_refused_wherever_it_leads(self):
        self.install()
        elsewhere = self.top / "trusted-elsewhere"
        shutil.move(patch.HTML.parent, elsewhere)
        patch.HTML.parent.symlink_to(elsewhere)
        self.assert_refused(f"{patch.HTML.parent} is a link")
        self.assertFalse((elsewhere / "smoothie.js").exists())

    def test_a_link_at_a_file_vs_code_ships_is_refused(self):
        for name in ("HTML", "PRODUCT"):
            with self.subTest(file=name):
                shutil.rmtree(patch.ROOT, ignore_errors=True)
                self.install()
                path = getattr(patch, name)
                path.unlink()
                path.symlink_to(self.secret)
                self.assert_refused(f"{path} is a link")

    def test_a_pipe_at_a_file_vs_code_ships_is_refused_without_waiting(self):
        for name in ("HTML", "PRODUCT"):
            with self.subTest(file=name):
                shutil.rmtree(patch.ROOT, ignore_errors=True)
                self.install()
                path = getattr(patch, name)
                path.unlink()
                os.mkfifo(path)
                self.assert_refused(f"{path} isn't a regular file")

    def test_a_link_at_our_own_file_is_replaced_not_written_through(self):
        self.install()
        patch.LOADER.symlink_to(self.secret)
        self.assertEqual(self.run_it()[0], 0)
        self.assertFalse(patch.LOADER.is_symlink())
        self.assertEqual(patch.LOADER.read_text(), patch.LOADER_JS)
        self.assertEqual(self.secret.read_text(), "precious\n")

    def test_a_custom_css_backup_is_never_copied_in(self):
        self.install()
        patch.HTML.write_text(PAGE.replace("<head>", "<head><!-- VSCODE-CUSTOM-CSS -->"))
        (patch.HTML.parent / "workbench.1.bak-custom-css").write_text("PLANTED</head>")
        self.assertEqual(self.run_it()[0], 0)
        self.assertNotIn("PLANTED", patch.HTML.read_text())
        self.assertIn(patch.TAG, patch.HTML.read_text())
        self.assertEqual(self.run_it("check"), (0, "", ""))

    def test_a_vs_code_laid_out_differently_is_said_not_left_pending(self):
        self.install()
        patch.HTML.write_text("<html></html>")
        self.assert_refused("no </head>")
        patch.HTML.unlink()
        self.assert_refused(f"{patch.HTML} is missing")
        shutil.rmtree(patch.APP / "out")
        self.assertNotIn("rm -rf", self.assert_refused("is missing"))

    def test_a_product_json_that_cant_be_read_is_said(self):
        self.install()
        for text in ("{", "[]"):
            patch.PRODUCT.write_text(text)
            self.assert_refused("product.json")

    def test_the_pacman_hook_watches_the_page_and_the_program(self):
        targets = re.findall(r"^Target = (.+)$", PACMAN_HOOK.read_text(), re.MULTILINE)
        self.assertEqual(sorted(targets), sorted(str(FILES[name])[1:] for name in ("HTML", "PROGRAM")))


if __name__ == "__main__":
    unittest.main()
