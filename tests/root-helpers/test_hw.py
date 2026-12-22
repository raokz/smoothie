import os
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path

import support

FIXES = support.REPO / "src/smoothie-hw/fixes"
FILES = support.REPO / "src/smoothie-hw/files"


class Machine:
    def __init__(self, root: Path):
        self.root = root
        for d in ("sys/bus/pci/devices", "sys/bus/usb/devices", "sys/class/dmi/id",
                  "sys/class/power_supply", "proc/sys/kernel", "sys/module"):
            (root / d).mkdir(parents=True, exist_ok=True)
        self.kernel("7.3.6-zen1-1-zen")
        self._pci = 0

    def write(self, path: str, text: str):
        f = self.root / path
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text + "\n")

    def kernel(self, release: str):
        self.write("proc/sys/kernel/osrelease", release)

    def pci(self, vendor: str, device: str, cls: str = "0x028000", driver: str | None = None):
        dev = self.root / f"sys/bus/pci/devices/0000:00:{self._pci:02x}.0"
        self._pci += 1
        dev.mkdir(parents=True)
        (dev / "vendor").write_text(f"0x{vendor}\n")
        (dev / "device").write_text(f"0x{device}\n")
        (dev / "class").write_text(f"{cls}\n")
        if driver:
            drv = self.root / f"sys/bus/pci/drivers/{driver}"
            drv.mkdir(parents=True, exist_ok=True)
            (dev / "driver").symlink_to(drv)
            (drv / dev.name).symlink_to(dev)

    def usb(self, vendor: str, product: str):
        dev = self.root / f"sys/bus/usb/devices/1-{len(os.listdir(self.root / 'sys/bus/usb/devices')) + 1}"
        dev.mkdir()
        (dev / "idVendor").write_text(f"{vendor}\n")
        (dev / "idProduct").write_text(f"{product}\n")

    def platform_driver(self, name: str, device: str | None = "SAM0430:00"):
        drv = self.root / f"sys/bus/platform/drivers/{name}"
        drv.mkdir(parents=True)
        (drv / "module").symlink_to(self.root / "sys/module")
        if device:
            target = self.root / f"sys/devices/platform/{device}"
            target.mkdir(parents=True)
            (drv / device).symlink_to(target)

    def dmi(self, **fields):
        for key, value in fields.items():
            self.write(f"sys/class/dmi/id/{key}", value)

    def cpu(self, vendor: str, family: int, model: int):
        self.write("proc/cpuinfo", f"processor\t: 0\nvendor_id\t: {vendor}\ncpu family\t: {family}\n"
                                   f"model\t\t: {model}\n\nprocessor\t: 1\nvendor_id\t: Other\n")

    def battery(self):
        self.write("sys/class/power_supply/BAT1/type", "Battery")


class Hw(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.fixes = self.tmp / "fixes"
        self.fixes.mkdir()
        self.machine = Machine(self.tmp / "machine")

    def fix(self, fix_id: str, body: str):
        (self.fixes / f"{fix_id}.toml").write_text(
            'name = "A fix"\nwhy = "Because."\n' + textwrap.dedent(body))

    def hw(self, *args, fixes=None):
        out = subprocess.run(
            ["python3", "-I", str(support.HELPERS / "hw"), "--fixes", str(fixes or self.fixes),
             "--sysroot", str(self.machine.root), *args],
            capture_output=True, text=True, timeout=20, env={"PATH": "/usr/bin"})
        return out

    def matches(self):
        out = self.hw("matches")
        self.assertEqual(out.returncode, 0, out.stderr)
        return out.stdout.split()

    def test_a_bound_driver_matches_and_a_loaded_but_unbound_one_does_not(self):
        self.fix("bound", '[[when]]\ndriver = "samsung-galaxybook"\n')
        self.fix("other", '[[when]]\ndriver = "asus-nb-wmi"\n')
        self.machine.platform_driver("asus-nb-wmi", device=None)
        self.assertEqual(self.matches(), [])
        self.machine.platform_driver("samsung-galaxybook")
        self.assertEqual(self.matches(), ["bound"])

    def test_pci_ids_ranges_and_any_device_of_a_vendor(self):
        self.fix("exact", '[[when]]\npci = ["14e4:43a0"]\n')
        self.fix("range", '[[when]]\npci = ["10de:1e00-ffff"]\n')
        self.fix("vendor", '[[when]]\npci = ["8086:*"]\n')
        self.machine.pci("10de", "1c8d", "0x030200")
        self.assertEqual(self.matches(), [])
        self.machine.pci("10de", "2520", "0x030000")
        self.machine.pci("14e4", "43a0")
        self.assertEqual(self.matches(), ["exact", "range"])

    def test_pci_driver_needs_the_same_device_to_have_one_of_the_drivers(self):
        self.fix("wl", '[[when]]\npci_driver = { ids = ["14e4:4365"], drivers = ["", "wl"] }\n')
        self.machine.pci("14e4", "4365", driver="brcmfmac")
        self.machine.pci("14e4", "4331")
        self.assertEqual(self.matches(), [])
        self.machine.pci("14e4", "4365")
        self.assertEqual(self.matches(), ["wl"])

    def test_pci_driver_counts_a_device_its_own_driver_took(self):
        self.fix("wl", '[[when]]\npci_driver = { ids = ["14e4:4365"], drivers = ["wl"] }\n')
        self.machine.pci("14e4", "4365", driver="wl")
        self.assertEqual(self.matches(), ["wl"])

    def test_a_device_battery_such_as_a_mouse_makes_no_laptop(self):
        self.fix("laptop", "[[when]]\nlaptop = true\n")
        self.machine.dmi(chassis_type="3")
        self.machine.write("sys/class/power_supply/hid-mouse-battery/type", "Battery")
        self.machine.write("sys/class/power_supply/hid-mouse-battery/scope", "Device")
        self.assertEqual(self.matches(), [])

    def test_bios_version_is_a_dmi_field(self):
        self.fix("bios", '[[when]]\ndmi = { bios_version = ["*01.01.07*"] }\n')
        self.machine.dmi(bios_version="X89 Ver. 01.01.08")
        self.assertEqual(self.matches(), [])
        self.machine.dmi(bios_version="X89 Ver. 01.01.07")
        self.assertEqual(self.matches(), ["bios"])

    def test_usb_ids(self):
        self.fix("qmk", '[[when]]\nusb = ["32ac:0012"]\n')
        self.machine.usb("32ac", "0013")
        self.assertEqual(self.matches(), [])
        self.machine.usb("32ac", "0012")
        self.assertEqual(self.matches(), ["qmk"])

    def test_dmi_patterns_ignore_case_and_every_field_given_must_fit(self):
        self.fix("xps", '[[when]]\ndmi = { sys_vendor = ["Dell*"], product_name = ["XPS 14*", "XPS 16*"] }\n')
        self.machine.dmi(sys_vendor="DELL Inc.", product_name="XPS 13 9350")
        self.assertEqual(self.matches(), [])
        self.machine.dmi(product_name="xps 16 9640")
        self.assertEqual(self.matches(), ["xps"])

    def test_cpu_vendor_family_and_model_from_the_first_processor(self):
        self.fix("lpmd", '[[when]]\ncpu = { vendor = "intel", family = 6, models = [170, 189] }\n')
        self.machine.cpu("GenuineIntel", 6, 141)
        self.assertEqual(self.matches(), [])
        self.machine.cpu("AuthenticAMD", 6, 170)
        self.assertEqual(self.matches(), [])
        self.machine.cpu("GenuineIntel", 6, 189)
        self.assertEqual(self.matches(), ["lpmd"])

    def test_laptop_from_the_chassis_or_a_battery(self):
        self.fix("laptop", "[[when]]\nlaptop = true\n")
        self.fix("desktop", "[[when]]\nlaptop = false\n")
        self.machine.dmi(chassis_type="3")
        self.assertEqual(self.matches(), ["desktop"])
        self.machine.battery()
        self.assertEqual(self.matches(), ["laptop"])
        self.machine.dmi(chassis_type="10")
        self.assertEqual(self.matches(), ["laptop"])

    def test_display_chips_counts_graphics_chips_only(self):
        self.fix("hybrid", '[[when]]\npci = ["10de:*"]\ndisplay_chips = 2\n')
        self.machine.pci("10de", "2520", "0x030200")
        self.machine.pci("8086", "a0f0", "0x028000")
        self.assertEqual(self.matches(), [])
        self.machine.pci("8086", "a7a0", "0x030000")
        self.assertEqual(self.matches(), ["hybrid"])

    def test_all_keys_of_one_when_must_fit_and_any_when_will_do(self):
        self.fix("asus", '[[when]]\ndmi = { sys_vendor = ["ASUS*"] }\nlaptop = true\n'
                         '[[when]]\ndriver = "asus-nb-wmi"\n')
        self.machine.dmi(sys_vendor="ASUSTeK COMPUTER INC.", chassis_type="3")
        self.assertEqual(self.matches(), [])
        self.machine.platform_driver("asus-nb-wmi", device="asus-nb-wmi")
        self.assertEqual(self.matches(), ["asus"])
        self.assertIn("when 2 of 2", self.hw("why", "asus").stdout)

    def test_unless_takes_a_fitting_machine_out(self):
        self.fix("thermald", '[[when]]\ncpu = { vendor = "intel" }\n'
                             '[[unless]]\ndriver = "thinkpad_acpi"\n')
        self.machine.cpu("GenuineIntel", 6, 170)
        self.assertEqual(self.matches(), ["thermald"])
        self.machine.platform_driver("thinkpad_acpi", device="thinkpad_acpi")
        self.assertEqual(self.matches(), [])

    def test_until_kernel_ends_a_fix_from_that_kernel_on(self):
        self.fix("old", 'until_kernel = "7.3"\n[[when]]\nlaptop = false\n')
        self.machine.kernel("7.2.15-zen1-1-zen")
        self.assertEqual(self.matches(), ["old"])
        self.machine.kernel("7.3.0-arch1-1")
        self.assertEqual(self.matches(), [])

    def test_until_kernel_goes_by_the_oldest_kernel_installed_not_the_running_one(self):
        self.fix("old", 'until_kernel = "7.3"\n[[when]]\nlaptop = false\n')
        self.machine.kernel("7.2.15-zen1-1-zen")
        self.machine.write("usr/lib/modules/7.3.1-zen1-1-zen/vmlinuz", "")
        self.assertEqual(self.matches(), [])
        self.machine.write("usr/lib/modules/6.12.60-1-lts/vmlinuz", "")
        self.assertEqual(self.matches(), ["old"])

    def test_plan_installs_what_a_fit_lacks_and_removes_fixes_that_no_longer_fit(self):
        self.fix("a", 'packages = ["asusctl"]\n[[when]]\nlaptop = false\n')
        self.fix("b", "[[when]]\nlaptop = true\n")
        for name in ("asusctl-6.1-1", "smoothie-hw-b-2026.12.11-1", "smoothie-hw-gone-2026.12.11-1"):
            (self.machine.root / "var/lib/pacman/local" / name).mkdir(parents=True)
        self.assertEqual(self.hw("plan").stdout.splitlines(),
                         ["install smoothie-hw-a", "remove smoothie-hw-b", "remove smoothie-hw-gone"])

    def test_plan_keeps_a_fix_matched_by_a_usb_device_while_it_is_unplugged(self):
        self.fix("dongle", '[[when]]\nusb = ["0bda:8771"]\n')
        self.fix("old-dongle", 'until_kernel = "6.0"\n[[when]]\nusb = ["0bda:8772"]\n')
        for name in ("smoothie-hw-dongle-2026.12.11-1", "smoothie-hw-old-dongle-2026.12.11-1"):
            (self.machine.root / "var/lib/pacman/local" / name).mkdir(parents=True)
        self.assertEqual(self.hw("plan").stdout.splitlines(), ["remove smoothie-hw-old-dongle"])
        self.assertEqual(self.hw("pluggable").stdout.split(), ["dongle"])

    def test_deps_lists_one_fix_packages(self):
        self.fix("a", 'packages = ["asusctl", "thermald"]\n[[when]]\nlaptop = false\n')
        self.assertEqual(self.hw("deps", "a").stdout.split(), ["asusctl", "thermald"])
        self.assertEqual(self.hw("deps", "nope").returncode, 1)

    def test_installed_takes_pacman_target_paths_and_refuses_anything_else(self):
        self.fix("a", "[[when]]\nlaptop = false\n")
        ok = subprocess.run(["python3", "-I", str(support.HELPERS / "hw"), "--fixes", str(self.fixes),
                             "upgraded"], input="usr/lib/smoothie/hw/fixes/a\n", capture_output=True,
                            text=True, timeout=20, env={"PATH": "/usr/bin"})
        self.assertEqual(ok.returncode, 0, ok.stderr)
        for named in (["../a"], ["A"], ["nope"]):
            with self.subTest(named=named):
                self.assertEqual(self.hw("upgraded", *named).returncode, 1)

    def test_removing_needs_no_fix_file_and_refuses_anything_but_fix_ids(self):
        gone = subprocess.run(["python3", "-I", str(support.HELPERS / "hw"), "--fixes", str(self.fixes),
                               "removing"], input="usr/lib/smoothie/hw/fixes/left-the-repo\n",
                              capture_output=True, text=True, timeout=20, env={"PATH": "/usr/bin"})
        self.assertEqual(gone.returncode, 0, gone.stderr)
        for named in (["../a"], ["A"]):
            with self.subTest(named=named):
                self.assertEqual(self.hw("removing", *named).returncode, 1)

    def test_kernel_parameters_are_plain_words_in_the_fixs_own_file(self):
        for conf in FILES.glob("*/lib/smoothie/hw/cmdline.d/*"):
            fix_id = conf.relative_to(FILES).parts[0]
            with self.subTest(fix=fix_id):
                self.assertEqual(conf.name, f"{fix_id}.conf")
                words = [w for line in conf.read_text().splitlines() if not line.startswith("#")
                         for w in line.split()]
                self.assertTrue(words)
                for word in words:
                    self.assertRegex(word, r"^[A-Za-z0-9_.,:=/-]+$")
        self.assertEqual(list(FILES.glob("*/lib/smoothie/hw/grub.d")), [])

    def test_packages_lists_each_fix_package_then_its_own_once(self):
        self.fix("a", 'packages = ["asusctl", "thermald"]\n[[when]]\nlaptop = false\n')
        self.fix("b", 'packages = ["thermald"]\n[[when]]\nlaptop = false\n')
        self.assertEqual(self.hw("packages").stdout.split(),
                         ["smoothie-hw-a", "asusctl", "thermald", "smoothie-hw-b"])

    def test_why_fails_for_a_fix_that_does_not_fit(self):
        self.fix("nope", '[[when]]\ndriver = "nothing"\n')
        self.assertEqual(self.hw("why", "nope").returncode, 1)

    def test_a_fix_file_that_does_not_read_fails_the_whole_run(self):
        self.fix("good", "[[when]]\nlaptop = false\n")
        for body in ('[[when]]\npci = ["nvidia"]\n', "[[when]]\ncolour = 1\n", "[[when]]\n",
                     'colour = "red"\n[[when]]\nlaptop = false\n', 'packages = ["a b"]\n[[when]]\nlaptop = false\n',
                     'after_install = ["/bin/sh", "-c", "x"]\n[[when]]\nlaptop = false\n',
                     'after_install = ["../x"]\n[[when]]\nlaptop = false\n',
                     'until_kernel = "soon"\n[[when]]\nlaptop = false\n', "name = [\n"):
            with self.subTest(body=body):
                self.fix("bad", body)
                out = self.hw("matches")
                self.assertEqual(out.returncode, 1)
                self.assertEqual(out.stdout, "")
                self.assertIn("bad.toml", out.stderr)

    def test_an_id_with_capitals_or_dots_is_refused(self):
        (self.fixes / "Bad.Id.toml").write_text('name = "x"\nwhy = "y"\n[[when]]\nlaptop = false\n')
        self.assertEqual(self.hw("matches").returncode, 1)

    def test_every_fix_in_the_repo_reads_and_has_its_files(self):
        out = self.hw("matches", fixes=FIXES)
        self.assertEqual(out.returncode, 0, out.stderr)
        for toml in FIXES.glob("*.toml"):
            with self.subTest(fix=toml.stem):
                self.assertTrue((FILES / toml.stem).is_dir() or "packages" in toml.read_text(),
                                f"{toml.stem}: no files/{toml.stem} and no packages")

    def test_the_galaxy_book_fix_fits_only_where_its_driver_is_bound(self):
        self.assertEqual(self.hw("matches", fixes=FIXES).stdout, "")
        self.machine.platform_driver("samsung-galaxybook")
        self.assertIn("galaxybook", self.hw("matches", fixes=FIXES).stdout.split())

    def found(self):
        out = self.hw("matches", fixes=FIXES)
        self.assertEqual(out.returncode, 0, out.stderr)
        return out.stdout.split()

    def test_nvidia_hybrid_fits_a_laptop_with_an_nvidia_chip_beside_another(self):
        self.machine.pci("8086", "a7a0", "0x030000", driver="i915")
        self.machine.pci("10de", "2520", "0x030200", driver="nouveau")
        self.assertNotIn("nvidia-hybrid", self.found())
        self.machine.battery()
        self.assertIn("nvidia-hybrid", self.found())

    def test_nvidia_hybrid_needs_a_second_graphics_chip(self):
        self.machine.battery()
        self.machine.pci("10de", "2520", "0x030000", driver="nvidia")
        self.machine.pci("10de", "228e", "0x040300", driver="snd_hda_intel")
        self.assertNotIn("nvidia-hybrid", self.found())

    def test_nvidia_turing_power_fits_turing_only(self):
        self.machine.battery()
        self.machine.pci("8086", "9bc4", "0x030000", driver="i915")
        self.machine.pci("10de", "2520", "0x030200")
        self.assertNotIn("nvidia-turing-power", self.found())
        self.machine.pci("10de", "1f99", "0x030200")
        self.assertIn("nvidia-turing-power", self.found())

    def test_nvidia_turing_power_skips_the_ga100_ids_between_the_turing_ranges(self):
        self.machine.battery()
        self.machine.pci("8086", "9bc4", "0x030000", driver="i915")
        self.machine.pci("10de", "20b0", "0x030200")
        self.assertNotIn("nvidia-turing-power", self.found())
        self.machine.pci("10de", "2191", "0x030000")
        self.assertIn("nvidia-turing-power", self.found())

    def test_broadcom_wl_fits_a_chip_no_driver_took(self):
        self.machine.pci("14e4", "432a")
        self.assertIn("broadcom-wl", self.found())

    def test_broadcom_wl_fits_a_chip_a_kernel_bridge_holds(self):
        self.machine.pci("14e4", "4360", driver="bcma-pci-bridge")
        self.assertIn("broadcom-wl", self.found())
        self.machine = Machine(self.tmp / "other")
        self.machine.pci("14e4", "4312", driver="b43-pci-bridge")
        self.assertIn("broadcom-wl", self.found())

    def test_broadcom_wl_still_fits_once_wl_drives_the_chip(self):
        self.machine.pci("14e4", "43a0", driver="wl")
        self.assertIn("broadcom-wl", self.found())

    def test_broadcom_wl_skips_chips_brcmsmac_drives(self):
        for device in ("4727", "4353", "4357", "0576"):
            self.machine.pci("14e4", device, driver="bcma-pci-bridge")
        self.assertNotIn("broadcom-wl", self.found())

    def test_broadcom_wl_skips_a_chip_brcmfmac_drives(self):
        self.machine.pci("14e4", "43a3", driver="brcmfmac")
        self.machine.pci("14e4", "4365", driver="brcmfmac")
        self.assertNotIn("broadcom-wl", self.found())

    def test_bluetooth_autosuspend_fits_the_listed_chips_only(self):
        self.machine.usb("8087", "0037")
        self.machine.usb("0bda", "8153")
        self.assertNotIn("bluetooth-autosuspend", self.found())
        self.machine.usb("8087", "0029")
        self.assertIn("bluetooth-autosuspend", self.found())

    def test_bluetooth_autosuspend_fits_an_mt7921_and_an_rtl8761b(self):
        self.machine.usb("13d3", "3563")
        self.assertIn("bluetooth-autosuspend", self.found())
        self.machine = Machine(self.tmp / "other")
        self.machine.usb("0bda", "8771")
        self.assertIn("bluetooth-autosuspend", self.found())

    def test_the_framework_16_keyboard_fix_fits_its_modules_only(self):
        self.machine.usb("32ac", "001c")
        self.assertNotIn("framework-16-keyboard", self.found())
        self.machine.usb("32ac", "0014")
        self.assertIn("framework-16-keyboard", self.found())

    def test_the_wifi7_fix_fits_the_xps_14_and_16_with_be211_only(self):
        self.machine.dmi(sys_vendor="Dell Inc.", product_name="XPS 13 DX13260", product_sku="0E53")
        self.machine.pci("8086", "e440")
        self.assertNotIn("intel-wifi7-eht", self.found())
        self.machine.dmi(product_name="XPS 14 DA14260", product_sku="0DB9")
        self.assertIn("intel-wifi7-eht", self.found())

    def test_the_wifi7_fix_needs_the_card_too(self):
        self.machine.dmi(sys_vendor="Dell Inc.", product_sku="0DBA")
        self.machine.pci("8086", "a840")
        self.assertNotIn("intel-wifi7-eht", self.found())
        self.machine.pci("8086", "272b")
        self.assertIn("intel-wifi7-eht", self.found())

    def test_the_wifi7_fix_fits_the_expertbook_b9406(self):
        self.machine.dmi(sys_vendor="ASUSTeK COMPUTER INC.", product_name="ASUS ExpertBook B9403CVA_B9403CVA")
        self.machine.pci("8086", "e440")
        self.assertNotIn("intel-wifi7-eht", self.found())
        self.machine.dmi(product_name="ASUS ExpertBook B9406CAA_B9406CAA")
        self.assertIn("intel-wifi7-eht", self.found())

    def test_the_b9406_fixes_fit_it_on_panther_lake_only(self):
        self.machine.dmi(sys_vendor="ASUSTeK COMPUTER INC.", product_name="ASUS ExpertBook B9406CAA_B9406CAA")
        self.machine.cpu("GenuineIntel", 6, 189)
        self.assertNotIn("asus-expertbook-b9406-panel", self.found())
        self.machine.cpu("GenuineIntel", 6, 204)
        found = self.found()
        self.assertIn("asus-expertbook-b9406-panel", found)
        self.assertIn("asus-expertbook-b9406-touchpad", found)
        self.assertIn("asus-xe-dpcd-backlight", found)

    def test_the_dpcd_backlight_fix_fits_the_ux5406aa_but_not_the_b9406_fix(self):
        self.machine.cpu("GenuineIntel", 6, 204)
        self.machine.dmi(sys_vendor="ASUSTeK COMPUTER INC.", product_name="ASUS Zenbook 14 UX5406SA_UX5406SA")
        self.assertNotIn("asus-xe-dpcd-backlight", self.found())
        self.machine.dmi(product_name="ASUS Zenbook 14 UX5406AA_UX5406AA")
        found = self.found()
        self.assertIn("asus-xe-dpcd-backlight", found)
        self.assertNotIn("asus-expertbook-b9406", found)

    def test_the_fa506ncg_backlight_fix_fits_that_board_only(self):
        self.machine.dmi(sys_vendor="ASUSTeK COMPUTER INC.", product_name="ASUS TUF Gaming A15 FA507XV_FA507XV",
                         board_name="FA507XV")
        self.assertNotIn("asus-fa506ncg-backlight", self.found())
        self.machine.dmi(board_name="FA506NCG")
        self.assertIn("asus-fa506ncg-backlight", self.found())

    def test_the_zbook_ultra_g3a_fixes_fit_the_16_inch_only(self):
        self.machine.cpu("AuthenticAMD", 26, 112)
        self.machine.dmi(sys_vendor="HP", product_name="HP ZBook Ultra G1a 14 inch Mobile Workstation PC",
                         bios_version="X89 Ver. 01.01.07")
        self.assertNotIn("hp-zbook-ultra-g3a-panel", self.found())
        self.machine.dmi(product_name="HP ZBook Ultra G3a 16 inch Mobile Workstation PC")
        self.assertIn("hp-zbook-ultra-g3a-panel", self.found())
        self.assertIn("hp-zbook-ultra-g3a-resume", self.found())

    def test_the_zbook_resume_fix_ends_with_the_bios_that_needs_it(self):
        self.machine.cpu("AuthenticAMD", 26, 112)
        self.machine.dmi(sys_vendor="HP", product_name="HP ZBook Ultra G3a 16 inch Mobile Workstation PC",
                         bios_version="X89 Ver. 01.01.08")
        self.assertIn("hp-zbook-ultra-g3a-panel", self.found())
        self.assertNotIn("hp-zbook-ultra-g3a-resume", self.found())


if __name__ == "__main__":
    unittest.main()
