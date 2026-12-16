"""Synthetic lifecycle checks for disposable development directories."""
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import managed_scratch as jobs


class Lifecycle(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)
        self.root = self.base / "jobs"

    def test_cleanup_only_owned_job(self):
        protected = self.base / "evidence"
        protected.write_text("keep")
        with jobs.scratch(self.root) as job:
            (job / "link").symlink_to(protected)
            (job / "tmp").write_text("scratch")
            self.assertEqual(jobs.inventory(self.root)["active"], 1)
        self.assertFalse(job.exists())
        self.assertEqual(protected.read_text(), "keep")
        with self.assertRaises(ValueError):
            with jobs.scratch(self.root) as failed:
                raise ValueError
        self.assertFalse(failed.exists())

    def test_stale_unknown_and_locked_are_retained(self):
        with jobs.scratch(self.root) as active:
            stale = self.root / "job-deadbeefdeadbeef"
            stale.mkdir(mode=0o700)
            (self.root / "job-aaaaaaaaaaaaaaaa").symlink_to(stale)
            (self.root / "other").mkdir()
            for path in [stale, active]:
                os.utime(path, (1, 1))
            self.assertEqual(jobs.inventory(self.root),
                             dict(active=1, stale=1, leftover=0, unknown=2))
        self.assertTrue(stale.is_dir())
        self.assertTrue((self.root / "other").is_dir())

    def test_replacement_and_mount_refused(self):
        with self.assertRaises(RuntimeError):
            with jobs.scratch(self.root) as job:
                job.rename(self.base / "moved")
                job.mkdir()
        self.assertTrue(job.exists())
        with patch.object(jobs, "has_mount", return_value=True):
            with self.assertRaises(RuntimeError):
                with jobs.scratch(self.root) as mounted:
                    pass
        self.assertTrue(mounted.exists())

    def test_foreign_root_and_capacity(self):
        self.root.symlink_to(self.base)
        with self.assertRaises(OSError):
            with jobs.scratch(self.root):
                self.fail()
        self.root.unlink()
        self.root.mkdir(mode=0o700)
        for i in range(jobs.MAX_JOBS):
            (self.root / str(i)).touch()
        with self.assertRaises(RuntimeError):
            with jobs.scratch(self.root):
                self.fail()


if __name__ == "__main__":
    unittest.main()
