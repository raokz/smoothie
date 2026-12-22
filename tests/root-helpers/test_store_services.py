import types
import unittest

from fakes_store_vpn import Completed
from test_store_helper import LIB, TOOL, BuiltCase, World, build_arg, job

ALICE_UID = 1000
NORD_CONF = "nordvpn-bin.conf"


class ServiceWorld(World):
    """World, with each package's files, enabled units and the group calls the helper makes."""

    def __init__(self, rig, files, installed=None):
        super().__init__(rig, installed)
        self.files = files
        self.enabled = set()
        self.unit_codes = {}
        self.tripwire_code = 0

    def run(self, argv, **kwargs):
        argv = list(argv)
        if argv[0] == "systemctl" and argv[1] in ("enable", "disable", "is-enabled"):
            self.runs.append(argv)
            return self.systemctl(argv[1], argv[-1])
        if argv[0] in (self.helper.TRIPWIRE, "gpasswd"):
            self.runs.append(argv)
            return Completed("", self.tripwire_code if argv[0] == self.helper.TRIPWIRE else 0)
        if argv[:3] == ["pacman", "-Qql", "--"]:
            self.runs.append(argv)
            return Completed("".join(f"{f}\n" for name in argv[3:] if name in self.installed
                                     for f in self.files.get(name, [])))
        return super().run(argv, **kwargs)

    def systemctl(self, verb, unit):
        if verb == "is-enabled":
            return Completed("", 0 if unit in self.enabled else 1)
        code = self.unit_codes.get(unit, 0)
        if code == 0:
            (self.enabled.add if verb == "enable" else self.enabled.discard)(unit)
        return Completed("", code, "no such unit" if code else "")

    def calls(self, program):
        return [argv[1:] for argv in self.runs if argv[0] == program]


class ServiceCase(BuiltCase):
    def service_world(self, files, installed=None, members=()):
        rig, _ = self.world()
        helper = rig.helper
        world = ServiceWorld(rig, files, installed)
        helper.subprocess = world
        base = rig.root.path
        helper.UNITS = base / "units"
        ours, theirs = base / "lib-sysusers", base / "etc-sysusers"
        ours.mkdir()
        theirs.mkdir()
        helper.SYSUSERS = (ours, theirs)
        (ours / "basic.conf").write_text("g wheel - -\ng input - -\ng kvm - -\n")
        (ours / NORD_CONF).write_text("# nordvpn\ng nordvpn - -\ng wheel - -\ng docker - -\n")
        (theirs / "other.conf").write_text("u shared - -\n")
        (ours / "shared-app.conf").write_text("g shared - -\n")
        helper.os.environ["PKEXEC_UID"] = str(ALICE_UID)
        helper.pwd = types.SimpleNamespace(
            getpwuid=lambda uid: types.SimpleNamespace(pw_name="alice") if uid == ALICE_UID
            else (_ for _ in ()).throw(KeyError(uid)))
        helper.grp = types.SimpleNamespace(
            getgrnam=lambda group: types.SimpleNamespace(gr_mem=list(members)))
        return rig, world

    def nord_files(self, rig):
        units, sysusers = rig.helper.UNITS, rig.helper.SYSUSERS[0]
        return {"nordvpn-bin": [f"{units}/nordvpnd.service", f"{units}/nordvpnd.socket",
                                f"{units}/nordvpn@.service", f"{sysusers}/{NORD_CONF}",
                                f"{sysusers}/shared-app.conf", "/usr/bin/nordvpn"],
                "openssh": [f"{units}/sshd.service"]}


class ParseServices(BuiltCase):
    def test_install_starting_takes_names_then_units_then_groups_then_system_first(self):
        helper = self.rig().helper
        call = helper.parse(["install-starting", "alice", "bob", "--start", "alice.service",
                             "alice-dbus.socket", "--join", "alice", "--system-first"])
        self.assertEqual((call.verb, call.names, call.start, call.join, call.system_first),
                         ("install-starting", ["alice", "bob"], ["alice.service", "alice-dbus.socket"],
                          ["alice"], True))
        call = helper.parse(["install-starting", "alice", "--join", "alice"])
        self.assertEqual((call.names, call.start, call.join, call.system_first), (["alice"], [], ["alice"], False))

    def test_install_starting_refuses_a_call_that_starts_nothing_or_names_no_package(self):
        helper = self.rig().helper
        for args in (["alice"], ["--start", "a.service"], ["alice", "--start"], ["alice", "--join"],
                     ["alice", "--system-first"]):
            self.assertIsNone(helper.parse(["install-starting", *args]), args)

    def test_every_bad_unit_or_group_is_refused(self):
        helper = self.rig().helper
        units = ["../a.service", "/etc/a.service", "a/b.service", "-a.service", "--now", "a.conf",
                 "a.mount", "a@.service", "a@b.service", "a.service\n", " a.service", "a .service",
                 "", "a" * 202 + ".service", "a.service;b", "--root=/tmp"]
        groups = ["Wheel", "a b", "-g", "", "a" * 33, "a:b", "a,b", "a\n", "../a", "ålice"]
        for unit in units:
            self.assertIsNone(helper.parse(["install-starting", "alice", "--start", unit]), unit)
            self.assertIsNone(helper.parse(["install-built", build_arg("alice", LIB, "alice"),
                                            "--target", "alice", "--start", unit]), unit)
        for group in groups:
            self.assertIsNone(helper.parse(["install-starting", "alice", "--join", group]), group)

    def test_flags_come_once_each_in_their_order(self):
        helper = self.rig().helper
        for args in (["alice", "--join", "g", "--start", "a.service"],
                     ["alice", "--start", "a.service", "--start", "b.service"],
                     ["alice", "--start", "a.service", "a.service"],
                     ["alice", "--join", "g", "g"],
                     ["alice", "--system-first", "--start", "a.service"],
                     ["alice", "--start", "a.service", "--system-first", "--join", "g"]):
            self.assertIsNone(helper.parse(["install-starting", *args]), args)

    def test_install_built_takes_units_and_groups_after_its_targets(self):
        helper = self.rig().helper
        tool = build_arg("bob", TOOL, "bob")
        call = helper.parse(["install-built", tool, "--target", "bob", "--start", "bob.service",
                             "--join", "bob", "--system-first"])
        self.assertEqual((call.targets, call.start, call.join, call.system_first),
                         (["bob"], ["bob.service"], ["bob"], True))
        self.assertIsNone(helper.parse(["install-built", tool, "--start", "bob.service", "--target", "bob"]))

    def test_the_kept_password_verbs_never_take_units_or_groups(self):
        helper = self.rig().helper
        for verb in ("install", "update", "remove", "replace"):
            self.assertIsNone(helper.parse([verb, "alice", "--start", "alice.service"]), verb)
            self.assertIsNone(helper.parse([verb, "alice", "--join", "alice"]), verb)

    def test_main_keeps_only_a_numeric_pkexec_uid(self):
        for given, kept in (("1000", "1000"), ("1000 ", None), ("abc", None), ("", None), ("١٠٠٠", None)):
            rig = self.rig()
            rig.helper.os.environ.clear()
            rig.helper.os.environ.update(PKEXEC_UID=given, LD_PRELOAD="/tmp/evil.so")
            rig.helper.in_scope = lambda: False
            rig.helper.main(["update"])
            expected = {"PATH": "/usr/bin", "LC_ALL": "C", **({"PKEXEC_UID": kept} if kept else {})}
            self.assertEqual(rig.helper.os.environ, expected, given)


class StartServices(ServiceCase):
    def test_starts_only_the_units_of_what_it_installed_once_the_install_succeeded(self):
        rig, world = self.service_world({}, installed={"openssh": "explicit"})
        world.files = self.nord_files(rig)
        args = ["nordvpn-bin", "--start", "nordvpnd.socket", "sshd.service", "missing.service"]
        self.assertEqual(job(rig, "install-starting", args), 0)
        self.assertEqual(world.calls("systemctl")[-1:], [["enable", "--now", "--", "nordvpnd.socket"]])
        self.assertNotIn(["enable", "--now", "--", "sshd.service"], world.calls("systemctl"))
        self.assertEqual(rig.said[-1]["done"]["started"], ["nordvpnd.socket"])
        self.assertEqual(rig.said[-1]["done"]["not_started"], ["sshd.service", "missing.service"])
        self.assertTrue(any("sshd.service isn't a unit" in said.get("log", "") for said in rig.said))

    def test_a_failed_install_starts_nothing(self):
        rig, world = self.service_world({})
        world.files = self.nord_files(rig)
        world.codes["-S"] = 1
        self.assertEqual(job(rig, "install-starting", ["nordvpn-bin", "--start", "nordvpnd.service",
                                                       "--join", "nordvpn"]), 1)
        self.assertFalse(any(c[0] == "enable" for c in world.calls("systemctl")))
        self.assertEqual(world.calls(rig.helper.TRIPWIRE), [])
        self.assertIn("failed", rig.said[-1])

    def test_a_unit_that_wont_start_is_said_and_the_install_still_done(self):
        rig, world = self.service_world({})
        world.files = self.nord_files(rig)
        world.unit_codes["nordvpnd.service"] = 1
        self.assertEqual(job(rig, "install-starting", ["nordvpn-bin", "--start", "nordvpnd.service"]), 0)
        self.assertEqual(rig.said[-1]["done"]["started"], [])
        self.assertEqual(rig.said[-1]["done"]["not_started"], ["nordvpnd.service"])

    def test_joins_the_person_only_to_groups_only_the_installed_package_declares(self):
        rig, world = self.service_world({})
        world.files = self.nord_files(rig)
        args = ["nordvpn-bin", "--join", "nordvpn", "wheel", "docker", "input", "shared", "audio"]
        self.assertEqual(job(rig, "install-starting", args), 0)
        self.assertEqual(world.calls(rig.helper.TRIPWIRE), [["add", "alice", "nordvpn"]])
        self.assertEqual(rig.said[-1]["done"]["joined"], ["nordvpn"])
        self.assertNotIn("started", rig.said[-1]["done"])

    def test_without_a_person_no_one_joins(self):
        for uid in (None, "0", "999", "60000", "1001"):
            rig, world = self.service_world({})
            world.files = self.nord_files(rig)
            rig.helper.os.environ.pop("PKEXEC_UID")
            if uid is not None:
                rig.helper.os.environ["PKEXEC_UID"] = uid
            self.assertEqual(job(rig, "install-starting", ["nordvpn-bin", "--join", "nordvpn"]), 0)
            self.assertEqual(world.calls(rig.helper.TRIPWIRE), [], uid)
            self.assertEqual(rig.said[-1]["done"]["joined"], [], uid)

    def test_a_tripwire_that_refuses_leaves_the_group_out_of_joined(self):
        rig, world = self.service_world({})
        world.files = self.nord_files(rig)
        world.tripwire_code = 1
        self.assertEqual(job(rig, "install-starting", ["nordvpn-bin", "--join", "nordvpn"]), 0)
        self.assertEqual(rig.said[-1]["done"]["joined"], [])

    def test_install_built_starts_a_unit_of_a_dependency_the_job_installed(self):
        rig, world = self.service_world({})
        units = rig.helper.UNITS
        world.files = {"bob-daemon": [f"{units}/bob.service"]}
        world.depends = {"bob": {"bob-daemon"}}
        world.builds = {0: {"bob-1-1-any.pkg.tar.zst": "bob", "bob-daemon-1-1-any.pkg.tar.zst": "bob-daemon"}}
        args = [build_arg("bob", TOOL, "bob", "bob-daemon"), "--target", "bob", "--start", "bob.service"]
        self.assertEqual(job(rig, "install-built", args), 0)
        self.assertEqual(world.calls("systemctl")[-1], ["enable", "--now", "--", "bob.service"])
        self.assertEqual(rig.said[-1]["done"]["started"], ["bob.service"])

    def test_an_install_without_units_says_nothing_of_them(self):
        rig, world = self.service_world({})
        self.assertEqual(job(rig, "install", ["alice"]), 0)
        self.assertEqual(rig.said[-1], {"done": {"unchanged": False}})
        self.assertEqual(world.calls("systemctl"), [["stop", "--quiet", "smoothie-store-download.service"]])


class RemoveServices(ServiceCase):
    def test_remove_stops_its_own_enabled_units_first_and_leaves_its_groups_after(self):
        rig, world = self.service_world({}, installed={"nordvpn-bin": "explicit", "openssh": "explicit"},
                                        members=("alice", "bob"))
        world.files = self.nord_files(rig)
        world.enabled = {"nordvpnd.service", "sshd.service"}
        self.assertEqual(job(rig, "remove", ["nordvpn-bin"]), 0)
        self.assertEqual(world.enabled, {"sshd.service"})
        self.assertIn(["disable", "--now", "--", "nordvpnd.service"], world.calls("systemctl"))
        self.assertEqual(world.calls("gpasswd"), [["-d", "alice", "--", "nordvpn"]])
        self.assertNotIn("nordvpn-bin", world.installed)

    def test_a_remove_that_fails_starts_again_what_it_stopped(self):
        rig, world = self.service_world({}, installed={"nordvpn-bin": "explicit"}, members=("alice",))
        world.files = self.nord_files(rig)
        world.enabled = {"nordvpnd.service"}
        world.codes["-Rs"] = 1
        self.assertEqual(job(rig, "remove", ["nordvpn-bin"]), 1)
        self.assertEqual(world.enabled, {"nordvpnd.service"})
        self.assertEqual(world.calls("gpasswd"), [])

    def test_a_person_not_in_the_group_is_left_alone(self):
        rig, world = self.service_world({}, installed={"nordvpn-bin": "explicit"}, members=("bob",))
        world.files = self.nord_files(rig)
        self.assertEqual(job(rig, "remove", ["nordvpn-bin"]), 0)
        self.assertEqual(world.calls("gpasswd"), [])
        self.assertFalse(any(c[0] in ("disable", "enable") for c in world.calls("systemctl")))


if __name__ == "__main__":
    unittest.main()
