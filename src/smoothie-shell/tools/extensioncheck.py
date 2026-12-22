import re
import sys
from pathlib import Path

SHELL = Path(__file__).resolve().parent.parent
EXTENSIONS = SHELL.parent / "extensions"
UI_FILES = ("*.qml", "*.js", "*.mjs")
ALLOWED_MODULES = {"QtQuick", "Smoothie.Kit"}
IMPORT = re.compile(r"^\s*\.?import\s+(\S+)", re.MULTILINE)
QUOTED = re.compile(r"\"((?:[^\"\\\n]|\\.)*)\"|'((?:[^'\\\n]|\\.)*)'|`((?:[^`\\]|\\.)*)`")
URL_SCHEME = re.compile(r"^([a-z][a-z0-9+.-]*://|(data|image|qrc|file):)", re.IGNORECASE)
REACHES_OUT = (
    "XMLHttpRequest",
    "Qt.openUrlExternally",
    "Qt.createQmlObject",
    "Qt.createComponent",
    "Qt.include",
    "WebSocket",
    "Qt.quit",
    "Qt.exit",
)


def leaves_its_folder(path_text):
    return path_text.startswith("/") or ".." in Path(path_text).parts


def import_problems(text):
    for target in IMPORT.findall(text):
        if not target.startswith(("\"", "'")) and target not in ALLOWED_MODULES:
            yield f"imports {target}; only {', '.join(sorted(ALLOWED_MODULES))} are allowed"


def string_problems(text):
    for match in QUOTED.finditer(text):
        quoted = next(group for group in match.groups() if group is not None)
        if URL_SCHEME.match(quoted):
            yield f"names {quoted!r}: an extension loads nothing by URL"
        elif "/" in quoted and leaves_its_folder(quoted):
            yield f"names {quoted!r}, outside its own folder"


def problems(text):
    yield from import_problems(text)
    yield from string_problems(text)
    yield from (f"uses {name}" for name in REACHES_OUT if name in text)


def ui_files(folder):
    for pattern in UI_FILES:
        yield from sorted(folder.rglob(pattern))


def folder_problems(folder):
    for path in sorted(folder.rglob("qmldir")):
        yield f"{path}: a qmldir can load a plugin; an extension has none"
    for path in ui_files(folder):
        yield from (f"{path}: {problem}" for problem in problems(path.read_text()))


def main(folders):
    found = [line for folder in folders for line in folder_problems(folder)]
    for line in found:
        print(line)
    return 1 if found else 0


if __name__ == "__main__":
    asked = [Path(folder) for folder in sys.argv[1:]]
    sys.exit(main(asked or sorted(p for p in EXTENSIONS.glob("*") if p.is_dir())))
