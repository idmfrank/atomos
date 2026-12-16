"""Synthetic, offline owner sessions. Each request uses a new process."""
import fcntl
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import unittest


BIN = Path(os.environ["ATOMOS_PROJECT_BIN"]).resolve(strict=True)


class Projects(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.db = self.root / "alpha" / "memory.db"
        self.scope = self.send("create")["scope"]

    def frame(self, data, ok=True, args=()):
        result = subprocess.run([BIN, *args], cwd=self.root, input=data,
                                capture_output=True, timeout=8)
        if not ok:
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, b"")
            self.assertEqual(result.stderr, b"project request refused or incomplete\n")
            return
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stderr, b"")
        self.assertLessEqual(len(result.stdout), 4096)
        return json.loads(result.stdout)

    def send(self, op, project="alpha", ok=True, **fields):
        if op not in ("open", "create"):
            fields.setdefault("scope", self.scope)
        return self.frame(json.dumps(dict(op=op, project=project, **fields)).encode(), ok)

    def test_revision_and_deletion(self):
        self.assertEqual(self.send("index"), {"generation": 0, "notes": {}})
        data = dict(key="environment", text="staging", generation=0)
        saved = self.send("remember", **data)
        self.assertNotIn("text", saved)
        self.assertEqual(saved["provenance"], "owner_local")
        self.assertGreater(saved["source_id"], 0)
        self.assertGreater(saved["recorded_at"], 0)
        self.assertEqual(self.send("open")["scope"], self.scope)
        self.send("remember", ok=False, **data)
        self.send("remember", key="other", text="stale", generation=0, ok=False)
        self.assertEqual(self.send("recall", key="environment"), dict(saved, text="staging"))
        rev = saved["revision"]
        self.send("remember", key="environment", text="overwrite", generation=rev, ok=False)
        changed = self.send("correct", key="environment", text="production", revision=rev)
        self.assertEqual(changed["supersedes"], rev)
        self.assertNotEqual(changed["source_id"], saved["source_id"])
        self.send("correct", key="environment", text="obsolete", revision=rev, ok=False)
        self.send("forget", key="environment", revision=rev, ok=False)
        self.assertEqual(self.send("recall", key="environment"), dict(changed, text="production"))
        with sqlite3.connect(self.db) as db:
            self.assertEqual(db.execute("SELECT body FROM fact_search").fetchall(), [("production",)])
        current = changed["revision"]
        self.assertEqual(self.send("forget", key="environment", revision=current),
                         {"removed_revisions": 2})
        self.send("recall", key="environment", ok=False)
        self.assertEqual(self.send("index"), {"generation": current, "notes": {}})
        self.send("remember", **data, ok=False)
        with sqlite3.connect(self.db) as db:
            for table in ("assertion", "source", "fact_search"):
                self.assertEqual(db.execute(f"SELECT count(*) FROM {table}").fetchone(), (0,))
        self.send("remember", key="environment", generation=current, text="new")
        self.send("forget", key="environment", revision=current, ok=False)

    def test_separation(self):
        self.send("open", "missing", ok=False)
        self.assertFalse((self.root / "missing").exists())
        self.send("create", ok=False)
        other = self.send("create", "beta")["scope"]
        self.assertNotEqual(other, self.scope)
        self.send("remember", key="goal", generation=0, text="one")
        self.send("remember", "beta", key="goal", generation=0, text="two", scope=other)
        for op, fields in [("index", {}), ("recall", dict(key="goal")),
                           ("correct", dict(key="goal", text="x", revision=1)),
                           ("forget", dict(key="goal", revision=1)),
                           ("remember", dict(key="new", text="x", generation=1))]:
            self.send(op, "beta", ok=False, **fields)
        self.assertEqual(self.send("recall", key="goal")["text"], "one")
        self.assertEqual(self.send("recall", "beta", scope=other, key="goal")["text"], "two")
        shutil.copytree(self.root / "alpha", self.root / "copy")
        self.send("open", "copy", ok=False)
        self.db.parent.rename(self.root / "retired")
        self.assertNotEqual(self.send("create")["scope"], self.scope)
        self.send("index", ok=False)

    def test_input(self):
        for bad in ("", "../escape", "a/b", ".", "ABC", "n" * 33, "9x", "é"):
            self.send("create", bad, ok=False)
            self.send("remember", key=bad, generation=0, text="example", ok=False)
        for text in ("  ", "one\ntwo", "x" * 1025):
            self.send("remember", generation=0, key="goal", text=text, ok=False)
        for frame in (b"[]", b"{}", b'{"op":"open","project":"alpha","project":"alpha"}',
                      b'{"op":"open","project":"alpha"}{}', b" " * 4097):
            self.frame(frame, False)
        self.frame(b'{"op":"open","project":"alpha"}', False, ["extra"])
        self.send("open", destination="other", ok=False)
        self.send("dispatch", ok=False)
        text = '{"op":"forget","key":"goal"}'
        self.send("remember", generation=0, key="goal", text=text)
        self.assertEqual(self.send("recall", key="goal")["text"], text)
        self.assertEqual(self.send("index"), {"generation": 1, "notes": {"goal": 1}})

    def test_private_storage(self):
        self.root.chmod(0o755)
        self.send("open", ok=False)
        self.root.chmod(0o700)
        self.db.parent.chmod(0o750)
        self.send("open", ok=False)
        self.db.parent.chmod(0o700)
        self.db.chmod(0o644)
        self.send("open", ok=False)
        self.db.chmod(0o600)
        os.link(self.db, self.root / "link")
        self.send("open", ok=False)
        (self.root / "link").unlink()
        for suffix in ("-journal", "-wal", "-shm"):
            link = self.db.with_name(self.db.name + suffix)
            link.symlink_to(self.db)
            self.send("open", ok=False)
            link.unlink()
        self.db.parent.rename(self.root / "real")
        self.db.parent.symlink_to(self.root / "real")
        self.send("open", ok=False)
        self.send("create", ok=False)

    def test_admission_and_limits(self):
        fd = os.open(self.root, os.O_RDONLY)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX)
            self.send("create", "busy", ok=False)
        finally:
            os.close(fd)
        self.assertFalse((self.root / "busy").exists())
        for i in range(32):
            self.send("remember", key=f"key{i}", generation=i, text="a" * 1024)
        self.assertEqual(len(self.send("index")["notes"]), 32)
        self.send("remember", key="full", generation=32, text="x", ok=False)
        self.send("correct", key="key0", revision=1, text="replacement")
        self.send("forget", key="key1", revision=2)
        self.send("remember", key="added", generation=33, text="y")
        for i in range(31):
            (self.root / f"reserved{i}").mkdir()
        self.send("create", "overflow", ok=False)


if __name__ == "__main__":
    unittest.main()
