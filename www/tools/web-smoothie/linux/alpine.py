import argparse
import concurrent.futures
import io
import re
import sys
import tarfile
import urllib.request
from pathlib import Path

MIRROR = "https://dl-cdn.alpinelinux.org/alpine"
REPOSITORIES = ("main", "community")
PARALLEL_DOWNLOADS = 8


def fetched(url):
    with urllib.request.urlopen(url) as response:
        return response.read()


def package_index(release, arch):
    packages, providers = {}, {}
    for repository in REPOSITORIES:
        archive = fetched(f"{MIRROR}/{release}/{repository}/{arch}/APKINDEX.tar.gz")
        with tarfile.open(fileobj=io.BytesIO(archive)) as index:
            text = index.extractfile("APKINDEX").read().decode()
        for block in text.split("\n\n"):
            fields = dict(line.split(":", 1) for line in block.splitlines() if line[1:2] == ":")
            name = fields.get("P")
            if not name or name in packages:
                continue
            packages[name] = (repository, fields["V"], fields.get("D", "").split())
            providers.setdefault(name, name)
            for provided in fields.get("p", "").split():
                providers.setdefault(bare_name(provided), name)
    return packages, providers


def bare_name(dependency):
    return re.split(r"[=<>~]", dependency)[0]


def wanted_packages(list_file):
    names = [line.strip() for line in Path(list_file).read_text().splitlines() if line.strip()]
    return [n for n in names if not n.startswith("-")], {n[1:] for n in names if n.startswith("-")}


def closure(wanted, left_out, packages, providers, with_dependencies):
    chosen, todo, missing = set(), list(wanted), []
    while todo:
        dependency = todo.pop()
        if dependency.startswith("!"):
            continue
        name = providers.get(bare_name(dependency))
        if not name:
            missing.append(dependency)
            continue
        if name in chosen or name in left_out:
            continue
        chosen.add(name)
        if with_dependencies:
            todo += packages[name][2]
    return sorted(chosen), missing


def download(release, arch, packages, names, folder):
    folder.mkdir(parents=True, exist_ok=True)

    def one(name):
        repository, version, _ = packages[name]
        file = folder / f"{name}-{version}.apk"
        if not file.exists():
            partial = file.with_suffix(".part")
            partial.write_bytes(fetched(f"{MIRROR}/{release}/{repository}/{arch}/{file.name}"))
            partial.rename(file)
        return file

    with concurrent.futures.ThreadPoolExecutor(PARALLEL_DOWNLOADS) as pool:
        return list(pool.map(one, names))


def main():
    parser = argparse.ArgumentParser(description="Download Alpine packages and what they depend on.")
    parser.add_argument("--release", required=True)
    parser.add_argument("--arch", required=True)
    parser.add_argument("--no-dependencies", action="store_true")
    parser.add_argument("list_file")
    parser.add_argument("folder", type=Path)
    options = parser.parse_args()

    packages, providers = package_index(options.release, options.arch)
    wanted, left_out = wanted_packages(options.list_file)
    names, missing = closure(wanted, left_out, packages, providers, not options.no_dependencies)
    if missing:
        print(f"alpine.py: nothing provides {', '.join(sorted(set(missing)))}", file=sys.stderr)
    for file in download(options.release, options.arch, packages, names, options.folder):
        print(file)


main()
