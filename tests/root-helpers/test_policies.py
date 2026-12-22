"""Every polkit action Smoothie ships, held to docs/PRIVILEGE-RULES.md: an answer that skips the
password, or keeps it for later, is one of those listed here."""

import unittest
from xml.etree import ElementTree

import support

POLICIES = (*sorted((support.REPO / "root/usr/share/polkit-1/actions").glob("*.policy")),
            support.REPO / "src/smoothie-undo/com.smoothielinux.undo.policy")
# only adds protection, or only reads settings with no secret in them
YES = {"com.smoothielinux.firewall.protect", "com.smoothielinux.wifi-network.status"}
# takes no path or command and can't weaken the machine
KEEP = {"com.smoothielinux.store.install", "com.smoothielinux.store.update", "com.smoothielinux.store.repair",
        "com.smoothielinux.fingerprint.admin-prompts-off"}
ASKS_OR_REFUSES = {"no", "auth_admin"}


class Policies(unittest.TestCase):
    def setUp(self):
        self.defaults = {action.get("id"): {child.tag: child.text for child in action.find("defaults")}
                         for path in POLICIES
                         for action in ElementTree.parse(path).getroot().iter("action")}

    def answering(self, answer):
        return {name for name, defaults in self.defaults.items() if defaults["allow_active"] == answer}

    def test_the_seat_goes_without_a_password_only_where_listed(self):
        self.assertEqual(self.answering("yes"), YES)

    def test_a_password_is_kept_only_where_listed(self):
        self.assertEqual(self.answering("auth_admin_keep"), KEEP)

    def test_every_other_answer_asks_an_admin_each_time_or_refuses(self):
        for name, defaults in self.defaults.items():
            with self.subTest(action=name):
                self.assertEqual(set(defaults), {"allow_any", "allow_inactive", "allow_active"})
                self.assertLessEqual({defaults["allow_any"], defaults["allow_inactive"]}, ASKS_OR_REFUSES)
                if name not in YES | KEEP:
                    self.assertIn(defaults["allow_active"], ASKS_OR_REFUSES)
