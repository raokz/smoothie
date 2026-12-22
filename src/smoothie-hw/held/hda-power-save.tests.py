import subprocess
import tempfile
import unittest
from pathlib import Path

import support

SCRIPT = support.REPO / "src/smoothie-hw/files/hda-power-save/lib/smoothie/root/hda-power-save"


class HdaPowerSave(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.param = self.root / "sys/module/snd_hda_intel/parameters/power_save"
        self.param.parent.mkdir(parents=True)
        self.param.write_text("10\n")
        (self.root / "run").mkdir()
        self.saved = self.root / "run/smoothie-hw-hda-power-save"
        text = SCRIPT.read_text()
        self.assertEqual(text.count("/sys/"), 2)
        self.assertEqual(text.count("/run/"), 1)
        self.script = text.replace("/sys/", f"{self.root}/sys/").replace("/run/", f"{self.root}/run/")

    def supply(self, name, **files):
        folder = self.root / "sys/class/power_supply" / name
        folder.mkdir(parents=True, exist_ok=True)
        for key, value in files.items():
            (folder / key).write_text(value + "\n")

    def run_script(self):
        out = subprocess.run(["/bin/sh", "-c", self.script, "hda-power-save"], capture_output=True,
                             text=True, timeout=10, env={"PATH": "/usr/bin"})
        self.assertEqual(out.returncode, 0, out.stderr)
        return self.param.read_text().strip()

    def test_the_charger_turns_power_saving_off_and_battery_brings_the_timeout_back(self):
        self.supply("AC", type="Mains", online="1")
        self.supply("BAT1", type="Battery", status="Charging")
        self.assertEqual(self.run_script(), "0")
        self.assertEqual(self.saved.read_text().strip(), "10")
        self.supply("AC", online="0")
        self.supply("BAT1", status="Discharging")
        self.assertEqual(self.run_script(), "10")
        self.assertFalse(self.saved.exists())

    def test_running_twice_on_the_charger_keeps_the_first_timeout(self):
        self.supply("AC", type="Mains", online="1")
        self.run_script()
        self.assertEqual(self.run_script(), "0")
        self.assertEqual(self.saved.read_text().strip(), "10")

    def test_a_battery_draining_on_a_plugged_charger_counts_as_battery(self):
        self.supply("AC", type="Mains", online="1")
        self.run_script()
        self.supply("BAT1", type="Battery", status="Discharging")
        self.assertEqual(self.run_script(), "10")

    def test_battery_with_nothing_saved_leaves_the_setting_alone(self):
        self.supply("AC", type="Mains", online="0")
        self.param.write_text("3\n")
        self.assertEqual(self.run_script(), "3")

    def test_a_saved_value_that_is_not_a_number_comes_back_as_ten(self):
        self.saved.write_text("1; reboot\n")
        self.supply("AC", type="Mains", online="0")
        self.param.write_text("0\n")
        self.assertEqual(self.run_script(), "10")

    def test_a_desktop_without_supplies_stays_on_the_charger_setting(self):
        self.assertEqual(self.run_script(), "0")


if __name__ == "__main__":
    unittest.main()
