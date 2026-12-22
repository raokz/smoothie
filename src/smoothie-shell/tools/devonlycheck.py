import subprocess
import sys
from pathlib import Path

SHELL = Path(__file__).resolve().parent.parent
REPO = SHELL.parent.parent
DEV_ONLY = ("tools/rig", "SMOOTHIE_UI_RIG=on", "SMOOTHIE_UI_QML_DIR")
INSTALLED_BUILD = "-DSMOOTHIE_UI_RIG=off"
SOURCE = "src/"
PACKED = "src/smoothie-iso/"


def reaches_a_machine(name):
    return (not name.startswith(SOURCE) or name.startswith(PACKED)) and not name.endswith(".md")


def main():
    found = []
    if INSTALLED_BUILD not in (SHELL / "Makefile").read_text():
        found.append(f"src/smoothie-shell/Makefile: the installed smoothie-ui must be configured with {INSTALLED_BUILD}")
    listed = subprocess.run(["git", "-C", str(REPO), "ls-files", "-z"], check=True, capture_output=True).stdout
    for name in filter(reaches_a_machine, listed.decode().split("\0")):
        path = REPO / name
        if not path.is_file() or path.is_symlink():
            continue
        text = path.read_bytes().decode(errors="replace")
        found += [f"{name}: names {word}, which is for development only" for word in DEV_ONLY if word in text]
    for line in found:
        print(line)
    sys.exit(1 if found else 0)


main()
