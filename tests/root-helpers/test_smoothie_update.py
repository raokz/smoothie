import json
import os
import shutil
import subprocess
import unittest

import support
from fakes_store_vpn import BASH, STUB, TempRoot

SCRIPT = support.REPO / "smoothie/.local/share/smoothie/bin/smoothie-update"
TOOLS = ("awk", "cat", "cut", "dirname", "grep", "head", "mkdir", "mktemp", "paste", "readlink", "rm",
         "sed", "tail", "tee", "test", "tr", "wc")
SUDO = """#!{bash}
[ "$1" = -n ] && shift
case $1 in true | -v) exit 0 ;; esac
exec "$@"
"""
QUERY = "pacman -Qq smoothie-keyring smoothie-mirrorlist smoothie-snapshot"
REPOS = ["pacman", "-Sy", "--needed", "--noconfirm", "--", "smoothie-keyring", "smoothie-snapshot"]


class UpdateRig:
    def __init__(self, yay=False):
        self.root = TempRoot()
        base = self.root.path
        self.stubs = base / "stubs"
        self.tools = base / "tools"
        self.undo = base / "undo"
        self.boot = base / "boot"
        self.prefix = base / "prefix"
        refresh = self.prefix / "lib/smoothie/libexec"
        for d in (self.stubs, self.tools, self.undo, self.boot, refresh, base / "home"):
            d.mkdir(parents=True)
        for name in TOOLS:
            (self.tools / name).symlink_to(shutil.which(name, path="/usr/bin:/bin"))
        stubs = [self.stubs / "pacman", self.stubs / "pacman-conf", self.undo / "smoothie-undo", refresh / "smoothie-refresh"]
        if yay:
            stubs.append(self.stubs / "yay")
        for stub in stubs:
            stub.write_text(STUB)
            stub.chmod(0o755)
        sudo = self.stubs / "sudo"
        sudo.write_text(SUDO.format(bash=BASH))
        sudo.chmod(0o755)
        sleep = self.stubs / "sleep"
        sleep.write_text(f"#!{BASH}\nexit 1\n")
        sleep.chmod(0o755)
        self.script = base / "smoothie-update"
        text = (SCRIPT.read_text().replace("/usr/lib/smoothie-undo/smoothie-undo", str(self.undo / "smoothie-undo"))
                .replace("/var/lib/smoothie-boot", str(self.boot))
                .replace("/var/lib/pacman/db.lck", str(base / "db.lck")))
        for path in ("/usr/lib/smoothie-undo", "/var/lib/"):
            if path in text:
                raise AssertionError(f"smoothie-update: {path} left after relocating")
        self.script.write_text(text)
        self.log = base / "stub.log"
        self.responses_file = base / "responses.json"
        self.responses = {}

    def close(self):
        self.root.close()

    def reply(self, argv: str, out: str = "", code: int = 0):
        self.responses[argv] = {"out": out, "code": code}

    def run(self):
        self.responses_file.write_text(json.dumps(self.responses))
        base = self.root.path
        env = {"PATH": f"{self.stubs}:{self.tools}", "HOME": str(base / "home"),
               "XDG_CACHE_HOME": str(base / "cache"), "SMOOTHIE_PREFIX": str(self.prefix),
               "STUB_LOG": str(self.log), "STUB_RESPONSES": str(self.responses_file), "LC_ALL": "C"}
        return subprocess.run([BASH, str(self.script)], env=env, cwd=base, stdin=subprocess.DEVNULL,
                              capture_output=True, text=True, timeout=30)

    def calls(self) -> list[list[str]]:
        if not self.log.exists():
            return []
        calls = [json.loads(line)["argv"] for line in self.log.read_text().splitlines()]
        return [argv for argv in calls
                if argv[:2] not in (["pacman", "-Q"], ["pacman", "-Qq"]) and argv[0] != "pacman-conf"]


class SmoothieUpdate(unittest.TestCase):
    def rig(self, **kwargs) -> UpdateRig:
        rig = UpdateRig(**kwargs)
        self.addCleanup(rig.close)
        return rig

    def test_smoothie_repo_packages_come_first_then_a_forced_sync_upgrade(self):
        rig = self.rig()
        rig.reply(QUERY, "smoothie-keyring\nsmoothie-snapshot\n")
        result = rig.run()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(rig.calls(), [
            ["smoothie-undo", "unlock", "--noconfirm"],
            REPOS,
            ["pacman", "-Syyu", "--noconfirm"],
            ["smoothie-refresh"]])

    def test_a_held_repo_package_stays_out_of_the_first_transaction(self):
        rig = self.rig()
        rig.reply(QUERY, "smoothie-keyring\nsmoothie-snapshot\n")
        rig.reply("pacman-conf IgnorePkg", "smoothie-snapshot\nalice\n")
        result = rig.run()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(rig.calls(), [
            ["smoothie-undo", "unlock", "--noconfirm"],
            ["pacman", "-Sy", "--needed", "--noconfirm", "--", "smoothie-keyring"],
            ["pacman", "-Syyu", "--noconfirm"],
            ["smoothie-refresh"]])

    def test_with_every_repo_package_held_the_sync_is_still_forced(self):
        rig = self.rig()
        rig.reply(QUERY, "smoothie-snapshot\n")
        rig.reply("pacman-conf IgnorePkg", "smoothie-snapshot\n")
        result = rig.run()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(rig.calls(), [
            ["smoothie-undo", "unlock", "--noconfirm"],
            ["pacman", "-Syyu", "--noconfirm"],
            ["smoothie-refresh"]])

    def test_held_packages_are_released_against_the_new_day(self):
        rig = self.rig()
        rig.reply(QUERY, "smoothie-keyring\nsmoothie-snapshot\n")
        (rig.boot / "held").write_text("alice\t2-1\n")
        result = rig.run()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(rig.calls(), [
            ["smoothie-undo", "unlock", "--noconfirm"],
            ["pacman", "-Sy", "--noconfirm"],
            ["smoothie-undo", "held-release"],
            REPOS,
            ["pacman", "-Syy", "--noconfirm"],
            ["smoothie-undo", "held-release"],
            ["pacman", "-Syyu", "--noconfirm"],
            ["smoothie-refresh"]])

    def test_without_smoothie_repo_packages_a_plain_upgrade_runs(self):
        rig = self.rig()
        result = rig.run()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(rig.calls(), [
            ["smoothie-undo", "unlock", "--noconfirm"],
            ["pacman", "-Syu", "--noconfirm"],
            ["smoothie-refresh"]])

    def test_yay_upgrades_with_a_forced_sync_after_the_repo_packages(self):
        rig = self.rig(yay=True)
        rig.reply(QUERY, "smoothie-snapshot\n")
        result = rig.run()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        calls = rig.calls()
        self.assertEqual(calls[1], ["pacman", "-Sy", "--needed", "--noconfirm", "--", "smoothie-snapshot"])
        self.assertEqual(calls[2][:3], ["yay", "-Syyu", "--noconfirm"])

    def test_a_failed_repo_transaction_stops_before_the_upgrade(self):
        rig = self.rig()
        rig.reply(QUERY, "smoothie-keyring\nsmoothie-snapshot\n")
        rig.reply(" ".join(REPOS), "error: failed to synchronize all databases\n", 1)
        result = rig.run()
        self.assertEqual(result.returncode, 1)
        self.assertEqual(rig.calls(), [["smoothie-undo", "unlock", "--noconfirm"], REPOS])
        self.assertIn("Updating Smoothie's repositories failed", result.stdout)


if __name__ == "__main__":
    unittest.main()
