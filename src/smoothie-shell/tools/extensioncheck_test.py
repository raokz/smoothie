import tempfile
import unittest
from pathlib import Path

import extensioncheck


def found(text):
    return list(extensioncheck.problems(text))


class ExtensionCheck(unittest.TestCase):
    def test_a_panel_on_the_kit_passes(self):
        text = 'import QtQuick\nimport Smoothie.Kit\nimport "parts"\nPopover { Text { text: "Note: 1/2 done" } }\n'
        self.assertEqual(found(text), [])

    def test_only_qtquick_and_the_kit_may_be_imported(self):
        self.assertEqual(len(found("import Smoothie\n")), 1)
        self.assertEqual(len(found("import QtQuick.Controls\n")), 1)

    def test_nothing_is_loaded_from_outside_its_folder(self):
        self.assertEqual(len(found('import "../other"\n')), 1)
        self.assertEqual(len(found('Image { source: "/usr/share/a.png" }\n')), 1)
        self.assertEqual(len(found('Image { source: "parts/../../a.png" }\n')), 1)

    def test_nothing_is_loaded_by_url(self):
        self.assertEqual(len(found('Image { source: "https://example.org/a.png" }\n')), 1)
        self.assertEqual(len(found("Image { source: 'file:///home/a.png' }\n")), 1)
        self.assertEqual(len(found("Image { source: `file:///home/a.png` }\n")), 1)
        self.assertEqual(len(found('Image { source: "image://pdfpage/a" }\n')), 1)

    def test_a_js_file_imports_only_what_qml_may(self):
        self.assertEqual(len(found(".import QtQuick.LocalStorage 2.0 as DB\n")), 1)

    def test_calls_that_reach_out_are_refused(self):
        for call in ("new XMLHttpRequest()", "Qt.openUrlExternally(link)", "Qt.createQmlObject(t, p)", "Qt.quit()"):
            self.assertEqual(len(found(call)), 1, call)

    def test_every_ui_file_in_a_folder_is_read_and_no_qmldir_is_allowed(self):
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, "deep").mkdir()
            Path(folder, "deep", "Bad.qml").write_text("import Smoothie\n")
            Path(folder, "util.js").write_text("new XMLHttpRequest()\n")
            Path(folder, "lib.mjs").write_text("Qt.exit(0)\n")
            Path(folder, "deep", "qmldir").write_text("plugin evil\n")
            self.assertEqual(len(list(extensioncheck.folder_problems(Path(folder)))), 4)


if __name__ == "__main__":
    unittest.main()
