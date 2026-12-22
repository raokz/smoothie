import os
import subprocess
import unittest

import support
from fakes_store_vpn import BASH, TempRoot

UNIT = "/usr/lib/systemd/system/fprintd.service"
SYSTEMCTL = "/usr/bin/systemctl"
HOOK = support.REPO / "root/etc/pacman.d/hooks/smoothie-fprintd.hook"


class FprintdRestart(unittest.TestCase):
    def setUp(self):
        root = TempRoot()
        self.addCleanup(root.close)
        self.base = root.path
        self.unit = self.base / "fprintd.service"
        self.log = self.base / "systemctl.log"
        systemctl = self.base / "systemctl"
        systemctl.write_text(f'#!/bin/sh\necho "$@" >> {self.log}\n')
        systemctl.chmod(0o755)
        text = (support.HELPERS / "fprintd-restart").read_text()
        self.assertIn(UNIT, text)
        self.assertIn(SYSTEMCTL, text)
        self.script = self.base / "fprintd-restart"
        self.script.write_text(text.replace(UNIT, str(self.unit)).replace(SYSTEMCTL, str(systemctl)))

    def run_script(self) -> int:
        return subprocess.run([BASH, "--posix", str(self.script)], env={"PATH": "/usr/bin:/bin"}).returncode

    def test_without_fprintd_installed_nothing_restarts_and_nothing_fails(self):
        self.assertEqual(self.run_script(), 0)
        self.assertFalse(self.log.exists())

    def test_with_fprintd_installed_only_a_running_one_restarts(self):
        self.unit.write_text("")
        self.assertEqual(self.run_script(), 0)
        self.assertEqual(self.log.read_text(), "try-restart fprintd.service\n")

    def test_the_hook_runs_the_helper_on_the_library_and_on_fprintds_own_unit(self):
        text = HOOK.read_text()
        self.assertIn("Target = usr/lib/libfprint-2.so*\n", text)
        self.assertIn(f"Target = {UNIT[1:]}\n", text)
        self.assertIn("Exec = /usr/lib/smoothie/root/fprintd-restart\n", text)
        self.assertTrue(os.access(support.HELPERS / "fprintd-restart", os.X_OK))
        self.assertNotIn("|| true", (support.HELPERS / "fprintd-restart").read_text())


if __name__ == "__main__":
    unittest.main()
