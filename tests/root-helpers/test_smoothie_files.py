import fcntl
import os
import socket
import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock

import support

smoothie_files = support.shared("smoothie_files")


class Written(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        self.path = self.folder / "state.json"

    def test_the_data_is_put_whole_with_its_mode_and_nothing_else_is_left(self):
        smoothie_files.written(self.path, "één\n", 0o640)
        self.assertEqual(self.path.read_text(encoding="utf-8"), "één\n")
        self.assertEqual(self.path.stat().st_mode & 0o777, 0o640)
        smoothie_files.written(str(self.path), b"two\n", 0o600)
        self.assertEqual(self.path.read_bytes(), b"two\n")
        self.assertEqual(self.path.stat().st_mode & 0o777, 0o600)
        self.assertEqual(sorted(os.listdir(self.folder)), ["state.json"])

    def test_temp_files_a_crash_left_or_links_planted_beside_it_are_never_used(self):
        target = self.folder / "elsewhere"
        target.write_text("secret\n")
        for name in (f".state.json.{os.getpid()}", ".state.json.new", ".state.json.smoothie-new", "state.tmp"):
            (self.folder / name).symlink_to(target)
        (self.folder / ".state.json.abcd1234.tmp").write_text("left by a crash\n")
        smoothie_files.written(self.path, "new\n", 0o644)
        self.assertEqual(self.path.read_text(), "new\n")
        self.assertEqual(target.read_text(), "secret\n")
        self.assertFalse(self.path.is_symlink())

    def test_a_link_at_the_path_itself_is_replaced_not_written_through(self):
        target = self.folder / "elsewhere"
        target.write_text("secret\n")
        self.path.symlink_to(target)
        smoothie_files.written(self.path, "new\n", 0o644)
        self.assertFalse(self.path.is_symlink())
        self.assertEqual(target.read_text(), "secret\n")

    def test_a_write_that_fails_leaves_the_old_file_and_no_temp_file(self):
        smoothie_files.written(self.path, "old\n", 0o644)
        with mock.patch.object(smoothie_files.os, "replace", side_effect=OSError(28, "No space left on device")), \
                self.assertRaises(OSError):
            smoothie_files.written(self.path, "new\n", 0o644)
        self.assertEqual(self.path.read_text(), "old\n")
        self.assertEqual(sorted(os.listdir(self.folder)), ["state.json"])

    def test_the_file_and_its_folder_are_synced(self):
        synced = []
        real = os.fsync
        with mock.patch.object(smoothie_files.os, "fsync", lambda fd: synced.append(os.readlink(f"/proc/self/fd/{fd}"))
                               or real(fd)):
            smoothie_files.written(self.path, "x\n", 0o644)
        self.assertEqual(len(synced), 2)
        self.assertTrue(Path(synced[0]).name.startswith(".state.json."))
        self.assertEqual(Path(synced[1]), self.folder)

    def test_an_owner_is_given_to_the_temp_file_before_it_is_renamed(self):
        owned = []
        with mock.patch.object(smoothie_files.os, "chown", lambda path, uid, gid: owned.append(
                (Path(path).parent, Path(path).name != "state.json", uid, gid))):
            smoothie_files.written(self.path, "x\n", 0o640, (0, 190))
        self.assertEqual(owned, [(self.folder, True, 0, 190)])


class Locked(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name)

    def test_the_folder_is_made_with_its_mode_and_held_while_the_block_runs(self):
        folder = self.top / "state"
        with smoothie_files.locked(folder, 0o700):
            self.assertEqual(folder.stat().st_mode & 0o777, 0o700)
            fd = os.open(folder, os.O_RDONLY | os.O_DIRECTORY)
            self.addCleanup(os.close, fd)
            with self.assertRaises(BlockingIOError):
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        fcntl.flock(fd, fcntl.LOCK_UN)

    def test_a_second_holder_waits_for_the_first(self):
        folder = self.top / "state"
        order = []
        def second():
            with smoothie_files.locked(folder):
                order.append("second")

        with smoothie_files.locked(folder):
            other = threading.Thread(target=second)
            other.start()
            other.join(0.2)
            order.append("first done")
        other.join(5)
        self.assertEqual(order, ["first done", "second"])

    def test_a_link_in_place_of_the_folder_is_refused(self):
        (self.top / "real").mkdir()
        (self.top / "state").symlink_to(self.top / "real")
        with self.assertRaises(OSError):
            with smoothie_files.locked(self.top / "state"):
                pass


class Trusted(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name).resolve()
        self.folder = self.top / "a/b"
        self.folder.mkdir(parents=True)
        for step in (self.top / "a", self.folder):
            step.chmod(0o755)

    def refused(self, why, folder=None, uid=None):
        with self.assertRaisesRegex(smoothie_files.Untrusted, why):
            smoothie_files.trusted(folder or self.folder, self.top, os.getuid() if uid is None else uid)

    def test_folders_only_their_owner_can_change_pass(self):
        smoothie_files.trusted(self.folder, self.top, os.getuid())
        smoothie_files.trusted("/usr/lib")

    def test_any_folder_on_the_way_down_can_refuse_it(self):
        for step in (self.top, self.top / "a", self.folder):
            for mode in (0o775, 0o757, 0o1777):
                with self.subTest(step=step, mode=oct(mode)):
                    step.chmod(mode)
                    self.refused(f"{step} can be changed by other users")
                    step.chmod(0o755)
        self.refused("belongs to another user", uid=os.getuid() + 1)

    def test_a_link_is_refused_even_into_a_trusted_folder(self):
        (self.top / "link").symlink_to(self.top / "a")
        self.refused("link is a link", self.top / "link")
        self.refused("link is a link", self.top / "link/b")

    def test_a_file_a_missing_folder_and_a_path_that_isnt_plain(self):
        (self.top / "file").write_text("")
        self.refused("isn't a folder", self.top / "file")
        with self.assertRaises(FileNotFoundError):
            smoothie_files.trusted(self.top / "none", self.top, os.getuid())
        for path in ("a/b", self.top / "a/../a", "/elsewhere"):
            with self.assertRaises(ValueError):
                smoothie_files.trusted(path, self.top, os.getuid())


class Read(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "file"

    def refused(self, why, uid=None):
        with self.assertRaisesRegex(smoothie_files.Untrusted, why):
            smoothie_files.read(self.path, os.getuid() if uid is None else uid)

    def test_a_regular_file_of_the_owners_is_read(self):
        self.path.write_bytes(b"\xffdata")
        self.assertEqual(smoothie_files.read(self.path, os.getuid()), b"\xffdata")
        self.refused("belongs to another user", os.getuid() + 1)

    def test_what_isnt_a_regular_file_is_refused(self):
        self.path.symlink_to("/etc/passwd")
        self.refused("is a link")
        self.path.unlink()
        os.mkfifo(self.path)
        self.refused("isn't a regular file")
        self.path.unlink()
        with socket.socket(socket.AF_UNIX) as listening:
            listening.bind(str(self.path))
            self.refused("isn't a regular file")
        self.path.unlink()
        self.path.mkdir()
        self.refused("isn't a regular file")

    def test_a_missing_file_says_so(self):
        with self.assertRaises(FileNotFoundError):
            smoothie_files.read(self.path, os.getuid())


if __name__ == "__main__":
    unittest.main()
