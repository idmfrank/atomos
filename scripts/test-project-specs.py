"""Stopped, synthetic projects only. REFERENCE is the frozen earlier release."""
from contextlib import ExitStack
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess as sp
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from managed_scratch import scratch

BIN = Path(os.environ["ATOMOS_PROJECT_BIN"]).resolve(strict=True)
REFERENCE = Path(os.environ["ATOMOS_PROJECT_REFERENCE"]).resolve(strict=True)


class Projects(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        self.tmp = stack.enter_context(scratch())
        self.launch, self.root, self.backup = (self.tmp / x for x in ("launch", "projects", "backup"))
        for path in self.launch, self.root, self.backup:
            path.mkdir(mode=0o700)
        self.project = self.root / "alpha"
        self.db = self.project / "memory.db"
        self.scope = self.old("create")["scope"]
        self.selection = self.launch / "selection.json"
        self.select(self.root, self.scope)
        self.active = self.tmp / "active"
        self.active.symlink_to(BIN)

    def select(self, root, scope):
        self.selection.write_text(json.dumps(dict(project="alpha", scope=scope, root=str(root))))
        self.selection.chmod(0o600)

    def invoke(self, *args, data=None, ok=True, binary=None, cwd=None):
        frame = json.dumps(data).encode() if data is not None else b""
        result = sp.run([binary or self.active, *args], cwd=cwd or self.launch, input=frame,
                        capture_output=True, timeout=10)
        if not ok:
            self.assertEqual((result.returncode, result.stdout, result.stderr),
                             (1, b"", b"project request refused or incomplete\n"))
            return
        self.assertEqual((result.returncode, result.stderr), (0, b""))
        self.assertLessEqual(len(result.stdout), 4096)
        return json.loads(result.stdout)

    def old(self, op, **kwargs):
        if op not in ("create", "open"):
            kwargs["scope"] = self.scope
        return self.invoke(binary=REFERENCE, cwd=self.root, data=dict(op=op, project="alpha", **kwargs))

    def ask(self, op, ok=True, **kwargs):
        return self.invoke("--selected", ok=ok, data=dict(project="alpha", scope=self.scope,
                                                        action=dict(op=op, **kwargs)))

    def export(self):
        result = self.invoke("--backup", self.backup)
        self.assertEqual(result["sha256"], hashlib.sha256((self.backup / "project.amg").read_bytes()).hexdigest())
        return result["sha256"]

    def test_release_switch_and_restore(self):
        self.old("remember", generation=0, key="goal", text="check the report")
        self.old("records", action=dict(op="add_work", key="inspect", generation=1,
                                       description="read the report", source="review"))
        self.old("records", action=dict(op="save_handoff", generation=2,
                                       selection=dict(decisions=[], work=[2], next=2)))
        handoff = self.old("records", action=dict(op="handoff"))
        status = dict(project="alpha", generation=3)
        self.assertEqual(self.ask("status"), status)
        self.active.unlink()
        self.active.symlink_to(REFERENCE)
        self.assertEqual(self.invoke(cwd=self.root, data=dict(op="open", project="alpha"))["scope"], self.scope)
        self.ask("status", ok=False)
        self.active.unlink()
        self.active.symlink_to(BIN)
        self.assertEqual(self.ask("status"), status)
        sha = self.export()
        self.invoke("--backup", self.backup, ok=False)
        self.invoke("--restore", self.backup, sha, ok=False)
        self.project.rename(self.tmp / "stopped")
        self.ask("status", ok=False)
        self.assertEqual(self.invoke("--restore", self.backup, sha), dict(restored=True, generation=3))
        self.assertEqual(self.old("records", action=dict(op="handoff")), handoff)
        self.assertEqual(self.old("recall", key="goal")["text"], "check the report")
        self.assertEqual(self.ask("status"), status)

    def test_interrupted_or_wrong_backup(self):
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        stage = self.backup / "restore-stage"
        stage.mkdir(mode=0o700)
        (stage / "memory.db").write_bytes(b"interrupted")
        self.invoke("--restore", self.backup, sha, ok=False)
        self.assertFalse(self.project.exists())
        self.assertEqual((stage / "memory.db").read_bytes(), b"interrupted")
        stage.rename(self.tmp / "interrupted")
        self.invoke("--restore", self.backup, "0"*64, ok=False)
        file = self.backup / "project.amg"
        file.write_bytes(file.read_bytes()[:-8])
        self.invoke("--restore", self.backup, sha, ok=False)
        self.invoke("--restore", self.backup, hashlib.sha256(file.read_bytes()).hexdigest(), ok=False)
        self.assertFalse(self.project.exists())

    def test_selection_and_wrong_root(self):
        sha = self.export()
        before = self.db.read_bytes()
        other = self.tmp / "other"
        other.mkdir(mode=0o700)
        self.select(other, self.scope)
        self.invoke("--restore", self.backup, sha, ok=False)
        self.assertFalse((other / "alpha").exists())
        shutil.copytree(self.project, other / "alpha")
        self.ask("status", ok=False)
        self.select(self.root, "a"*64)
        self.ask("status", ok=False)
        self.select(self.root, self.scope)
        self.selection.chmod(0o644)
        self.ask("status", ok=False)
        self.selection.chmod(0o600)
        fd = os.open(self.root, os.O_DIRECTORY)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX)
            self.ask("status", ok=False)
        finally:
            os.close(fd)
        self.assertEqual(self.db.read_bytes(), before)

    def draft(self, **values):
        doc = dict(key="reading-group", objective="Include remote participants",
                   constraint="Keep contact details private", requirement="add a remote option",
                   when="a member cannot attend", then="the agenda lists a remote option")
        return dict(doc, **values)

    def save(self, generation, revision=None, ok=True, source="Owner note", **values):
        return self.ask("save", generation=generation, revision=revision, draft=self.draft(**values),
                        ok=ok, source=source)

    def test_revisions_and_binary_rollback(self):
        self.assertEqual(self.ask("list"), dict(generation=0, items={}))
        self.assertEqual(self.save(0)["revision"], 1)
        self.active.unlink()
        self.active.symlink_to(REFERENCE)
        self.assertEqual(self.invoke(cwd=self.root, data=dict(op="index", project="alpha",
                                                             scope=self.scope)), dict(generation=1, notes={}))
        self.old("remember", key="reading-group", text="separate", generation=1)
        self.active.unlink()
        self.active.symlink_to(BIN)
        self.save(1, 1, ok=False)
        self.save(2, ok=False)
        self.ask("forget", generation=1, revision=1, key="reading-group", ok=False)
        self.assertEqual(self.save(2, 1, then="new observation")["supersedes"], 1)
        self.save(3, 1, ok=False)
        self.ask("forget", generation=3, revision=1, key="reading-group", ok=False)
        item = self.ask("get", key="reading-group")
        self.assertEqual(item["document"], dict(version=1, source="Owner note",
                                                draft=self.draft(then="new observation")))
        self.assertEqual(self.ask("list"), dict(generation=3, items={"reading-group": 3}))
        self.assertEqual(self.old("recall", key="reading-group")["text"], "separate")
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        self.invoke("--restore", self.backup, sha)
        self.assertEqual(self.ask("get", key="reading-group"), item)
        with sqlite3.connect(self.db) as db:
            self.assertEqual(db.execute("SELECT rowid FROM fact_search WHERE fact_search MATCH 'observation'").fetchall(), [(3,)])
            self.assertEqual(db.execute("SELECT count(*) FROM assertion").fetchone(), (3,))

    def test_forget_survives_recovery(self):
        self.save(0, source="sensitive")
        self.save(1, 1, source="sensitive")
        self.assertEqual(self.ask("forget", key="reading-group", generation=2, revision=2),
                         dict(removed_revisions=2))
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        self.invoke("--restore", self.backup, sha)
        with sqlite3.connect(self.db) as db:
            for table in ("source", "assertion", "fact_search"):
                self.assertEqual(db.execute(f"SELECT count(*) FROM {table}").fetchone(), (0,))
        self.ask("get", key="reading-group", ok=False)
        self.save(0, ok=False)
        self.save(2, 2, ok=False)
        self.assertEqual(self.save(2)["revision"], 3)
        self.ask("forget", key="reading-group", generation=3, revision=2, ok=False)

    def test_interrupted_edit(self):
        self.save(0)
        before = self.ask("get", key="reading-group")
        # Force a SQLite abort after the supersede and new source statements.
        with sqlite3.connect(self.db) as db:
            db.execute("CREATE TRIGGER refuse BEFORE INSERT ON assertion BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.save(1, 1, ok=False, objective="replacement")
        self.assertEqual(self.ask("get", key="reading-group"), before)
        with sqlite3.connect(self.db) as db:
            self.assertEqual(db.execute("SELECT count(*) FROM source").fetchone(), (1,))
            self.assertEqual(db.execute("SELECT rowid FROM fact_search").fetchall(), [(1,)])
            db.execute("DROP TRIGGER refuse")
        self.assertEqual(self.save(1, 1)["revision"], 2)

    def test_concurrent_edits(self):
        self.save(0)
        children = []
        with ExitStack() as stack:
            for label in ("one", "two"):
                proc = stack.enter_context(sp.Popen([self.active, "--selected"], cwd=self.launch,
                                                     stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE))
                proc.stdin.write(json.dumps(dict(project="alpha", scope=self.scope,
                    action=dict(op="save", generation=1, revision=1, source=label,
                                draft=self.draft(objective=label)))).encode())
                children.append(proc)
            for proc in children:
                proc.stdin.close()
            codes = [proc.wait(timeout=7) for proc in children]
            self.assertEqual(sorted(codes), [0, 1])
            winner = ("one", "two")[codes.index(0)]
            doc = self.ask("get", key="reading-group")["document"]
            self.assertEqual((doc["draft"]["objective"], doc["source"]), (winner, winner))

    def test_private_bounded_content(self):
        for bad in [dict(key="bad--key"), dict(then="x"*161), dict(source="x"*81),
                    dict(source=" "), dict(approved=True), dict(requirement="run\ncommand")]:
            self.save(0, ok=False, **bad)
        large = {k: "x"*160 for k in self.draft() if k != "key"}
        self.save(0, source='"'*80, ok=False, **large)
        self.ask("save", generation=0, draft=list(self.draft().values()), source="note", ok=False)
        self.ask("save", generation=0, draft=self.draft(), source="note", permission=True, ok=False)
        for project, scope in [("other", self.scope), ("alpha", "0"*64)]:
            self.invoke("--selected", ok=False, data=dict(project=project, scope=scope,
                action=dict(op="save", generation=0, draft=self.draft(), source="note")))
        self.assertEqual(self.ask("list"), dict(generation=0, items={}))
        self.save(0, **large)
        self.assertEqual(self.ask("get", key="reading-group")["document"]["draft"], self.draft(**large))

    def test_lost_reply_and_foreign_selection(self):
        request = dict(project="alpha", scope=self.scope, action=dict(op="save", generation=0,
                                                                      source="note", draft=self.draft()))
        self.invoke("--selected", data=list(request.values()), ok=False)
        self.invoke("--selected", data=request)
        self.invoke("--selected", data=request, ok=False)
        self.assertEqual(self.ask("list"), dict(generation=1, items={"reading-group": 1}))
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        # Even a different store with the same name and root must fail the original pin.
        replacement = self.old("create")["scope"]
        self.assertNotEqual(replacement, self.scope)
        self.ask("status", ok=False)
        self.project.rename(self.tmp / "replacement")
        self.select(self.root, replacement)
        self.invoke("--restore", self.backup, sha, ok=False)
        self.assertFalse(self.project.exists())

    def test_capacity(self):
        for i in range(32):
            self.save(i, key="k" + str(i).zfill(31))
        self.save(32, key="extra", ok=False)
        self.assertEqual(len(self.ask("list")["items"]), 32)
        self.save(32, 1, key="k" + str(0).zfill(31))
        self.ask("forget", key="k" + str(1).zfill(31), generation=33, revision=2)
        self.assertEqual(self.save(33, key="extra")["revision"], 34)


if __name__ == "__main__":
    unittest.main()
