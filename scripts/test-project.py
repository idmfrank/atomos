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

    def test_frame_limit(self):
        request = b'{"op":"open","project":"alpha"}'.ljust(4096)
        self.assertEqual(self.frame(request)["scope"], self.scope)
        self.frame(request + b" ", ok=False)

    def send(self, op, project="alpha", ok=True, **fields):
        if op not in ("open", "create"):
            fields.setdefault("scope", self.scope)
        return self.frame(json.dumps(dict(op=op, project=project, **fields)).encode(), ok)

    def record(self, op, *, ok=True, project="alpha", **fields):
        return self.send("records", project, ok=ok, action=dict(op=op, **fields))

    def items(self, view):
        return self.record("list", view=view)["items"]

    def sample_selection(self):
        self.record("decide", generation=0, key="plan", decision="Check staging",
                    reason="Catch regressions", source="Review A")
        self.record("add_work", generation=1, key="inspect", description="Read the report",
                    source="Review B")
        return dict(decisions=[1], work=[2], next=2)

    def test_offline_copy_keeps_root_binding_and_original_records(self):
        # Only disposable stores, with every process stopped between calls.
        selection = self.sample_selection()
        self.record("save_handoff", generation=2, selection=selection)
        before = self.record("handoff")
        original = self.db.read_bytes()
        with tempfile.TemporaryDirectory() as tmp:
            copy = Path(tmp) / "alpha"
            shutil.copytree(self.db.parent, copy)
            result = subprocess.run([BIN], cwd=tmp, input=b'{"op":"open","project":"alpha"}',
                                    capture_output=True, timeout=8)
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, b"")
            self.assertEqual((copy / "memory.db").read_bytes(), original)
            # Simulate a stopped restore under the *same* disposable root.
            self.db.parent.rename(self.root / "previous")
            shutil.copytree(copy, self.db.parent)
            self.assertEqual(self.send("open")["scope"], self.scope)
            self.assertEqual(self.record("handoff"), before)
            self.assertEqual(self.items("open"), {"inspect": 2})
            self.assertEqual(self.db.read_bytes(), original)
            self.assertEqual((self.root / "previous/memory.db").read_bytes(), original)

    def test_handoff_fresh_session_and_scope(self):
        self.assertEqual(self.record("handoff"), {"status": "unset"})
        selection = self.sample_selection()
        self.send("remember", generation=2, key="private", text="excluded")
        self.record("add_work", generation=3, key="another", description="excluded", source="C")
        saved = self.record("save_handoff", generation=4, selection=selection)
        self.assertEqual(saved["revision"], 5)
        self.assertNotIn("record", saved)
        self.assertEqual(self.send("open")["scope"], self.scope)
        before = self.db.read_bytes()
        result = self.record("handoff")
        self.assertEqual(result, dict(status="current", sources_verified=False,
                                     revision=5, next=2, omitted=0,
                                     decisions=[self.record("get", kind="decision", key="plan")],
                                     open=[self.record("get", kind="work", key="inspect")]))
        self.assertEqual(self.record("handoff"), result)
        self.assertEqual(self.db.read_bytes(), before)
        other = self.send("create", "beta")["scope"]
        self.record("handoff", project="beta", ok=False)
        self.record("clear_handoff", project="beta", revision=5, ok=False)
        self.record("save_handoff", project="beta", generation=4, selection=selection, ok=False)
        self.assertEqual(self.send("records", "beta", scope=other, action={"op": "handoff"}),
                         {"status": "unset"})
        self.assertEqual(self.record("handoff"), result)
        with sqlite3.connect(self.db) as db:
            payload = db.execute("SELECT text_value FROM assertion WHERE id=5").fetchone()[0]
            self.assertEqual(json.loads(payload), selection)

    def test_handoff_stale_change_and_forgetting(self):
        selection = self.sample_selection()
        self.record("save_handoff", generation=2, selection=selection)
        self.record("revise_decision", key="plan", revision=1, decision="New plan",
                    reason="New reason", source="New source")
        stale = self.record("handoff")
        self.assertEqual(stale["status"], "stale")
        self.assertEqual(stale["decisions"], [])
        self.assertIsNone(stale["next"])
        self.assertEqual(stale["omitted"], 1)
        self.assertEqual(stale["open"][0]["key"], "inspect")
        self.record("save_handoff", generation=4, revision=3, selection=selection, ok=False)
        self.record("save_handoff", generation=4, revision=3,
                    selection=dict(selection, decisions=[4]))
        self.assertEqual(self.record("handoff")["decisions"][0]["record"]["decision"], "New plan")
        self.record("forget", kind="decision", key="plan", revision=4)
        self.record("decide", key="plan", generation=5, decision="Replacement",
                    reason="Reason", source="Source")
        self.record("forget", kind="work", key="inspect", revision=2)
        self.assertEqual(self.record("handoff"), dict(status="stale", revision=5,
                         sources_verified=False, decisions=[], open=[], next=None, omitted=2))
        self.record("clear_handoff", revision=3, ok=False)
        self.assertEqual(self.record("clear_handoff", revision=5), {"removed_revisions": 2})
        self.assertEqual(self.record("handoff"), {"status": "unset"})
        self.record("save_handoff", generation=2, selection=selection, ok=False)
        self.assertEqual(self.items("decisions"), {"plan": 6})

    def test_handoff_requires_explicit_current_open_work(self):
        selection = self.sample_selection()
        for bad in (dict(work=[], decisions=[]), dict(selection, next=None),
                    dict(selection, next=1), dict(selection, work=[2, 2]),
                    dict(selection, decisions=[2]), dict(selection, decisions=[0]),
                    dict(selection, decisions=[8]), dict(selection, send=True),
                    dict(decisions=[1, 2, 3, 4, 5, 6, 7], work=[])):
            self.record("save_handoff", generation=2, selection=bad, ok=False)
        self.record("handoff", destination="outside", ok=False)
        self.record("save_handoff", generation=1, selection=selection, ok=False)
        self.assertEqual(self.send("index")["generation"], 2)
        self.record("save_handoff", generation=2, selection=selection)
        self.record("save_handoff", generation=3, selection=selection, ok=False)
        self.record("close", key="inspect", revision=2, reason="Done", source="Review C")
        self.assertEqual(self.record("handoff")["open"], [])
        self.assertIsNone(self.record("handoff")["next"])
        self.record("save_handoff", generation=4, revision=3,
                    selection=dict(selection, work=[4], next=4), ok=False)
        self.record("reopen", key="inspect", revision=4, reason="Check again", source="D")
        self.assertEqual(self.record("handoff")["open"], [])
        self.record("save_handoff", generation=5, revision=3, selection=dict(decisions=[1], work=[]))
        self.assertEqual(self.record("handoff")["status"], "current")
        self.assertIsNone(self.record("handoff")["next"])

    def test_handoff_encoded_size_limit(self):
        for i in range(6):
            self.record("decide", generation=i, key=f"k{i}", decision='"' * 160,
                        reason='"' * 96, source='"' * 80)
        self.record("save_handoff", generation=6, selection=dict(decisions=[1], work=[]))
        before = self.record("handoff")
        self.record("save_handoff", generation=7, revision=7,
                    selection=dict(decisions=list(range(1, 7)), work=[]), ok=False)
        self.assertEqual(self.record("handoff"), before)
        self.assertEqual(self.send("index")["generation"], 7)

    def test_distinct_records_and_decisions(self):
        self.send("remember", generation=0, key="release", text="note")
        self.assertEqual(self.record("list", view="decisions"), {"items": {}, "generation": 1})
        decision = dict(decision="Stage first", reason="Check recovery", source="review A")
        saved = self.record("decide", key="release", generation=1, **decision)
        self.assertEqual(saved["revision"], 2)
        self.assertNotIn("record", saved)
        self.assertEqual(self.items("decisions"), {"release": 2})
        self.record("decide", key="release", generation=2, ok=False, **decision)
        work = dict(key="release", description="Review output", source="review A")
        self.record("add_work", generation=1, ok=False, **work)
        self.record("add_work", generation=2, **work)
        self.assertEqual(self.items("open"), {"release": 3})
        self.assertEqual(self.send("index"), {"notes": {"release": 1}, "generation": 3})
        self.assertEqual(self.send("recall", key="release")["text"], "note")
        read = dict(kind="decision", key="release")
        self.assertEqual(self.record("get", **read), dict(saved, record=dict(decision, kind="decision")))
        new = dict(decision="Wait", reason="Missing check", source="review B")
        revised = self.record("revise_decision", key="release", revision=2, **new)
        self.assertEqual(revised["supersedes"], 2)
        self.assertNotEqual(revised["source_id"], saved["source_id"])
        self.assertEqual(self.record("get", **read)["record"], dict(new, kind="decision"))
        self.record("revise_decision", key="release", revision=2, ok=False, **decision)
        self.record("forget", revision=2, ok=False, **read)
        self.send("forget", key="release", revision=4, ok=False)
        self.assertEqual(self.record("forget", revision=4, **read), {"removed_revisions": 2})
        self.record("get", ok=False, **read)
        self.assertEqual(self.items("decisions"), {})
        self.record("decide", generation=1, key="release", ok=False, **decision)
        self.assertEqual(self.items("open"), {"release": 3})
        self.assertEqual(self.send("recall", key="release")["text"], "note")

    def test_explicit_transitions(self):
        work = dict(key="check", description="Check the export", source="review")
        get = dict(kind="work", key="check")
        change = dict(key="check", reason="Reviewed", source="receipt")
        self.record("add_work", generation=0, **work)
        self.record("reopen", revision=1, ok=False, **change)
        self.record("edit_work", revision=1, **dict(work, description="Check again"))
        self.record("close", revision=1, ok=False, **change)
        self.assertEqual(self.items("open"), {"check": 2})
        self.assertEqual(self.items("closed"), {})
        self.record("close", revision=2, **change)
        self.record("close", revision=3, ok=False, **change)
        self.record("edit_work", revision=3, **work)
        self.assertEqual(self.items("open"), {})
        self.assertEqual(self.items("closed"), {"check": 4})
        closed = self.record("get", **get)["record"]
        self.assertEqual(closed["state"], "closed")
        self.assertEqual(closed["source"], "review")
        self.assertEqual(closed["change"], {"reason": "Reviewed", "source": "receipt"})
        self.record("reopen", revision=3, ok=False, **change)
        self.record("reopen", revision=4, key="check", reason="New export", source="review B")
        opened = self.record("get", **get)["record"]
        self.assertEqual(opened["state"], "open")
        self.assertEqual(opened["change"], {"reason": "New export", "source": "review B"})
        self.assertEqual(self.items("open"), {"check": 5})
        self.assertEqual(self.items("closed"), {})
        self.assertEqual(self.record("forget", revision=5, **get), {"removed_revisions": 5})
        self.record("add_work", generation=0, ok=False, **work)
        self.assertEqual(self.items("open"), {})
        with sqlite3.connect(self.db) as db:
            for table in ("assertion", "source", "fact_search"):
                self.assertEqual(db.execute(f"SELECT count(*) FROM {table}").fetchone(), (0,))

    def test_record_validation_and_scope(self):
        self.send("create", "beta")
        for op, args in [("list", dict(view="open")), ("get", dict(key="x", kind="work")),
                         ("add_work", dict(key="x", generation=0, description="a", source="b"))]:
            self.record(op, project="beta", ok=False, **args)
        valid = dict(key="choice", generation=0, decision="A", reason="B", source="C")
        for bad in [dict(source=" "), dict(reason="a\nb"), dict(key="../x"),
                    dict(decision="x" * 161), dict(reason="y" * 97), dict(source="z" * 81),
                    dict(approve=True), dict(revision=1)]:
            self.record("decide", ok=False, **dict(valid, **bad))
        self.record("decide", generation=0, key="x", decision="A", reason="B", ok=False)
        self.record("list", view="all", ok=False)
        self.record("add_work", key="x", generation=0, source="a", description="b",
                    state="closed", ok=False)
        self.assertEqual(self.send("index")["generation"], 0)
        self.record("decide", **valid)
        self.record("close", key="choice", revision=1, reason="x", source="y", ok=False)
        self.assertEqual(self.items("decisions"), {"choice": 1})

    def test_record_limits(self):
        for i in range(32):
            self.record("add_work", key=f"w{i}", generation=i, description="x", source="review")
        self.record("close", key="w0", revision=1, reason="reviewed", source="review")
        self.assertEqual(len(self.items("open")), 31)
        self.assertEqual(self.items("closed"), {"w0": 33})
        self.record("add_work", key="extra", generation=33, description="x", source="a", ok=False)
        self.record("decide", key="w0", generation=33, decision="A", reason="B", source="C")
        self.assertEqual(self.items("decisions"), {"w0": 34})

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
