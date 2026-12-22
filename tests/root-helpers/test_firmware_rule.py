"""root/etc/polkit-1/rules.d/50-smoothie-firmware.rules, run by Node against a stand-in for polkit:
every fwupd action asks an admin's password each time, for every caller, but three reads, and the
rule answers before fwupd's own (which lets wheel flash firmware with no password). The real
polkitd's answers are checked on a VM: tests/fwupd-polkit/matrix."""

import json
import shutil
import subprocess
import unittest
from pathlib import Path
from xml.etree import ElementTree

import support

RULE = support.REPO / "root/etc/polkit-1/rules.d/50-smoothie-firmware.rules"
INSTALLED_ACTIONS = Path("/usr/share/polkit-1/actions/org.freedesktop.fwupd.policy")
# fwupd 2.1.10's actions, for a machine without fwupd
FWUPD_2_1_10 = """clean-remote clear-results device-activate device-emulate device-unlock downgrade-hotplug
    downgrade-hotplug-trusted downgrade-internal downgrade-internal-trusted emulation-load
    emulation-save emulation-tag enable-remote fix-host-security-attr get-bios-settings get-remotes
    modify-config modify-device modify-remote quit refresh-remote reset-config self-sign
    set-approved-firmware set-bios-settings undo-host-security-attr update-hotplug
    update-hotplug-trusted update-internal update-internal-trusted verify verify-update""".split()
READS = {"get-remotes", "refresh-remote", "verify"}
# what fwupd 2.1.10's org.freedesktop.fwupd.rules answers, the rule ours has to come before
FWUPD_RULE = """polkit.addRule(function(action, subject) {
    if (action.id == "org.freedesktop.fwupd.update-internal" &&
        subject.active == true && subject.local == true && subject.isInGroup("wheel")) {
        return polkit.Result.YES;
    }
});"""
CALLERS = {
    "wheel at the seat": {"user": "alice", "groups": ["alice", "wheel"], "active": True, "local": True},
    "not an admin": {"user": "bob", "groups": ["bob"], "active": True, "local": True},
    "no session": {"user": "alice", "groups": ["alice", "wheel"], "active": False, "local": False},
    "fwupd's refresh user": {"user": "fwupd", "groups": ["fwupd"], "active": False, "local": False},
}
RUNNER = r"""
const fs = require("fs");
const [rules, questions] = JSON.parse(fs.readFileSync(0, "utf8"));
const Result = {NO: "no", YES: "yes", AUTH_SELF: "auth_self", AUTH_SELF_KEEP: "auth_self_keep",
                AUTH_ADMIN: "auth_admin", AUTH_ADMIN_KEEP: "auth_admin_keep", NOT_HANDLED: null};
const added = [];
const polkit = {Result, addRule: (f) => added.push(f), addAdminRule: () => {}, log: () => {}};
for (const source of rules) new Function("polkit", source)(polkit);
console.log(JSON.stringify(questions.map(([id, who]) => {
  const action = {id, lookup: () => undefined};
  const subject = Object.assign({isInGroup: (g) => who.groups.includes(g)}, who);
  for (const rule of added) {
    const answer = rule(action, subject);
    if (answer !== undefined && answer !== null) return answer;
  }
  return "defaults";
})));
"""


def fwupd_actions() -> list[str]:
    if not INSTALLED_ACTIONS.exists():
        return FWUPD_2_1_10
    root = ElementTree.parse(INSTALLED_ACTIONS).getroot()
    return [action.get("id").removeprefix("org.freedesktop.fwupd.") for action in root.iter("action")]


@unittest.skipUnless(shutil.which("node"), "needs node to run polkit's JavaScript")
class FirmwareRule(unittest.TestCase):
    def answers(self, rules: list[str], questions: list[tuple[str, dict]]) -> list[str]:
        ran = subprocess.run(["node", "-e", RUNNER], input=json.dumps([rules, questions]),
                             capture_output=True, text=True, check=True, timeout=30)
        return json.loads(ran.stdout)

    def test_every_fwupd_action_asks_an_admin_each_time_for_every_caller_but_the_reads(self):
        rules = [RULE.read_text(), FWUPD_RULE]
        questions = [(f"org.freedesktop.fwupd.{name}", who) for name in fwupd_actions() for who in CALLERS.values()]
        labels = [(name, label) for name in fwupd_actions() for label in CALLERS]
        for (name, label), answer in zip(labels, self.answers(rules, questions), strict=True):
            with self.subTest(action=name, caller=label):
                self.assertEqual(answer, "defaults" if name in READS else "auth_admin")

    def test_an_action_a_later_fwupd_adds_asks_too(self):
        who = CALLERS["wheel at the seat"]
        self.assertEqual(self.answers([RULE.read_text()], [("org.freedesktop.fwupd.flash-anything", who)]),
                         ["auth_admin"])

    def test_other_programs_actions_are_left_alone(self):
        who = CALLERS["wheel at the seat"]
        ids = ["org.freedesktop.fwupdx.update", "org.freedesktop.udisks2.filesystem-mount",
               "com.smoothielinux.store.install"]
        self.assertEqual(self.answers([RULE.read_text()], [(i, who) for i in ids]), ["defaults"] * 3)

    def test_the_reads_kept_out_are_ones_fwupd_ships(self):
        self.assertLessEqual(READS, set(fwupd_actions()))


class RuleOrder(unittest.TestCase):
    def test_polkit_reads_it_before_fwupds_rules_wherever_either_lies(self):
        theirs = ["org.freedesktop.fwupd.rules", "fwupd-refresh.rules"]
        installed = Path("/usr/share/polkit-1/rules.d")
        if installed.is_dir():
            theirs += [p.name for p in installed.iterdir() if "fwupd" in p.name and p.name != RULE.name]
        for name in theirs:
            with self.subTest(rule=name):
                self.assertLess(RULE.name, name)


if __name__ == "__main__":
    unittest.main()
