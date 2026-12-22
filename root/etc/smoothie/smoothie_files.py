"""What the root helpers in /usr/lib/smoothie/root share for their state: a file written whole, and one
change at a time.

A helper imports this from its own folder, as it does smoothie_socket (see there). It is never run on
its own.

written(path, data, mode, owner): DATA (bytes, or text as UTF-8) at PATH, all of it or none. The
temp file is made by mkstemp beside it, a new name each time and created exclusively, so neither a
link planted there nor a temp file a crash left behind is ever written through or collided with.
It is given MODE (and OWNER, a (uid, gid), when one is named), synced, renamed over PATH, and the
folder is synced so the rename outlasts a power cut. A write that fails removes its temp file.

locked(folder, mode): an flock on FOLDER itself (made with MODE when missing; a link there is
refused) held while the block runs: one change at a time across every process that takes it.

trusted(folder, top, uid): raises Untrusted unless every folder from TOP down to FOLDER is a real
folder (no link, wherever it leads) that UID owns and no one else may write to. After that only
UID can change what the path means. For a helper that writes into another package's folder, which
someone may have given to a user.

read(path, uid): the bytes of a regular file of UID's, for a file in a trusted folder that may
date from before it was one. A link, a pipe or another user's file raises Untrusted.
"""

import contextlib
import errno
import fcntl
import os
import stat
import tempfile
from pathlib import Path


class Untrusted(Exception):
    """A path someone other than its owner could have set up; the text says which and why."""


def written(path, data: bytes | str, mode: int, owner: tuple[int, int] | None = None) -> None:
    folder, name = os.path.split(os.fspath(path))
    if isinstance(data, str):
        data = data.encode("utf-8", "surrogateescape")
    fd, temp = tempfile.mkstemp(dir=folder or ".", prefix=f".{name}.", suffix=".tmp")
    try:
        with open(fd, "wb") as out:
            out.write(data)
            out.flush()
            os.fchmod(out.fileno(), mode)
            os.fsync(out.fileno())
        if owner is not None:
            os.chown(temp, *owner)
        os.replace(temp, path)
    except BaseException:
        with contextlib.suppress(OSError):
            os.unlink(temp)
        raise
    synced(folder or ".")


def synced(folder: str) -> None:
    fd = os.open(folder, os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


@contextlib.contextmanager
def locked(folder, mode: int = 0o755):
    os.makedirs(folder, mode=mode, exist_ok=True)
    fd = os.open(folder, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX)
        yield
    finally:
        os.close(fd)


def trusted(folder, top="/", uid: int = 0) -> None:
    folder, top = Path(folder), Path(top)
    if ".." in folder.parts or not folder.is_relative_to(top):
        raise ValueError(f"{folder} isn't a plain path under {top}")
    for step in (*reversed(folder.parents), folder):
        if not step.is_relative_to(top):
            continue
        found = os.lstat(step)
        if stat.S_ISLNK(found.st_mode):
            raise Untrusted(f"{step} is a link")
        if not stat.S_ISDIR(found.st_mode):
            raise Untrusted(f"{step} isn't a folder")
        if found.st_uid != uid:
            raise Untrusted(f"{step} belongs to another user")
        if found.st_mode & 0o022:
            raise Untrusted(f"{step} can be changed by other users")


def read(path, uid: int = 0) -> bytes:
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC)
    except OSError as error:
        if error.errno == errno.ELOOP:
            raise Untrusted(f"{path} is a link") from error
        if error.errno == errno.ENXIO:
            raise Untrusted(f"{path} isn't a regular file") from error
        raise
    try:
        found = os.fstat(fd)
        if not stat.S_ISREG(found.st_mode):
            raise Untrusted(f"{path} isn't a regular file")
        if found.st_uid != uid:
            raise Untrusted(f"{path} belongs to another user")
        with open(fd, "rb", closefd=False) as file:
            return file.read()
    finally:
        os.close(fd)
