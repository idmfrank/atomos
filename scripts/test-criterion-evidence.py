"""Disposable owner projects paired with the actual sample worker."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import sqlite3
import unittest

HERE = Path(__file__).resolve().parent
ProjectFixture = runpy.run_path(str(HERE / "test-project-specs.py"))["ProjectFixture"]
WorkspaceCase = runpy.run_path(str(HERE / "test-workspace.py"))["WorkspaceCase"]


class Evidence(ProjectFixture):
    def setUp(self):
        super().setUp()
        self.worker = WorkspaceCase()
        self.addCleanup(self.worker.doCleanups)
        self.worker.setUp()
        self.pin = self.launch / "evidence.json"
        self.pin.write_text(json.dumps(dict(project_scope=self.scope, workspace_scope=self.worker.scope,
                                            root=str(self.worker.work))))
        self.pin.chmod(0o600)
        self.count = dict(key="count", when="the sample export is checked",
                          then="the sample export contains 12 records", requirement="Check the export")
        self.save(0, **self.count)
        self.worker.request("submit")
        self.status = self.worker.completed()

    def evidence(self, op, revision, ok=True, **fields):
        action = dict(op=op, revision=revision, workspace=self.worker.scope, task_key=self.worker.key)
        return self.invoke("--evidence", ok=ok,
                           data=dict(project="alpha", scope=self.scope, action=dict(action, **fields)))

    def link(self, generation=1, revision=1, key="count", **fields):
        return self.evidence("link_evidence", revision, generation=generation, key=key, **fields)

    def verify(self, revision=2, **fields):
        return self.evidence("check_evidence", revision, **fields)

    def test_verified_failure_and_detection(self):
        self.save(1, **dict(self.count, key="flag", then="the sample export is flagged as failed"))
        self.work(2)
        self.ask("link_work", generation=3, work=dict(scope=self.scope, key="invite", revision=3),
                 specification=dict(scope=self.scope, key="count", revision=1))
        self.decide(self.review("count"))
        before = self.review("count")["review"]
        self.assertEqual(self.link(5), dict(revision=6, draft=1, verification="verified", outcome="unmet"))
        self.assertEqual(self.link(6, 2, "flag"), dict(revision=7, draft=2, verification="verified", outcome="met"))
        self.assertEqual(self.verify(6)["outcome"], "unmet")
        self.assertEqual(self.verify(7)["outcome"], "met")
        self.assertEqual(self.review("count")["review"], before)
        self.assertEqual(self.old("records", action=dict(op="list", view="open"))["items"], {"invite": 3})
        self.assertEqual(self.ask("work_links")["current"], [dict(revision=4, work=3, specification=1)])
        self.assertEqual(self.worker.request("status"), self.status)
        self.assertEqual(self.worker.request("result")["report"]["status"], "Failed")

    def test_missing_substituted_and_unsupported(self):
        self.save(1, key="other")
        self.save(2, **dict(self.count, key="near", then=self.count["then"]+"."))
        self.save(3, **dict(self.count, key="wrong", when="some other report is checked"))
        before = self.db.read_bytes()
        for fields in (dict(task_key="2"*32), dict(workspace="0"*64), dict(outcome="met"),
                       dict(revision=3), dict(task_key="x"), dict(root=str(self.worker.work))):
            self.link(4, ok=False, **fields)
        self.link(3, ok=False)
        for rev, key in [(2, "other"), (3, "near"), (4, "wrong")]:
            self.link(4, rev, key, ok=False)
        self.assertEqual(self.db.read_bytes(), before)
        self.link(4)
        self.link(5, ok=False)
        self.verify(5, task_key="2"*32, ok=False)
        self.verify(5, workspace="0"*64, ok=False)
        self.assertEqual(self.worker.invoke("--request", self.worker.frame("status", key="2"*32)),
                         {"state": "missing"})
        self.assertEqual(self.worker.request("status"), self.status)

    def test_private_pin_and_unavailable_worker(self):
        pin = json.loads(self.pin.read_text())
        for field in ("project_scope", "workspace_scope"):
            self.pin.write_text(json.dumps(dict(pin, **{field: "0"*64})))
            self.link(ok=False)
        self.pin.write_text(json.dumps(pin))
        self.pin.chmod(0o644)
        self.link(ok=False)
        self.pin.chmod(0o600)
        self.link()
        snapshot = self.db.read_bytes()
        self.worker.stop(self.worker.server)
        self.assertEqual(self.verify(), dict(revision=2, verification="unknown", outcome=None))
        self.assertEqual(self.ask("evidence_links"), dict(generation=2, saved=[dict(revision=2, draft=1)], stale=[]))
        self.assertEqual(self.db.read_bytes(), snapshot)
        self.assertEqual(self.worker.start(), self.worker.scope)
        self.assertEqual(self.verify()["outcome"], "unmet")
        self.assertEqual(self.worker.request("status"), self.status)

    def test_edited_forgotten_and_recreated(self):
        self.link()
        self.save(2, 1, **dict(self.count, source="Revised source"))
        self.link(3, ok=False)
        self.assertEqual(self.verify(), dict(revision=2, verification="stale", outcome=None))
        self.link(3, 3)
        self.ask("forget", generation=4, key="count", revision=3)
        self.save(4, **self.count)
        self.assertEqual(self.ask("evidence_links"), dict(generation=5, saved=[], stale=[2, 4]))
        self.assertEqual(self.verify(4)["verification"], "stale")
        self.worker.stop(self.worker.server)
        self.ask("unlink_evidence", generation=4, revision=2, ok=False)
        self.ask("unlink_evidence", generation=5, revision=1, ok=False)
        self.ask("unlink_evidence", generation=5, revision=2)
        self.ask("unlink_evidence", generation=5, revision=2, ok=False)
        self.assertEqual(self.ask("evidence_links")["stale"], [4])
        self.assertEqual(self.ask("list")["items"], {"count": 5})

    def test_corrupt_receipt_cannot_be_replaced_by_cached_result(self):
        self.link()
        self.worker.stop(self.worker.server)
        with sqlite3.connect(self.worker.work / "tasks/tasks.db") as db:
            db.execute("UPDATE local_receipt SET output='{}'")
        self.assertEqual(self.worker.start(), self.worker.scope)
        self.assertEqual(self.verify(), dict(revision=2, verification="unknown", outcome=None))
        self.assertEqual(self.worker.request("status"), self.status)
        self.ask("unlink_evidence", generation=2, revision=2)
        self.link(2, ok=False)

    def test_changed_binding_with_same_visible_result(self):
        self.link()
        original = self.worker.request("report_proof")
        self.worker.stop(self.worker.server)
        with sqlite3.connect(self.worker.work / "tasks/tasks.db") as db:
            db.execute("UPDATE local_receipt SET output=output || ' '")
        self.assertEqual(self.worker.start(), self.worker.scope)
        changed = self.worker.request("report_proof")
        self.assertNotEqual(original["binding"], changed["binding"])
        self.assertEqual(changed["received"], original["received"])
        self.assertEqual(self.verify(), dict(revision=2, verification="unknown", outcome=None))
        self.assertEqual(self.worker.request("status"), self.status)

    def test_full_index_and_withdrawal(self):
        self.link()
        for i in range(1, 32):
            key = f"export-{i}"
            self.save(2*i, **dict(self.count, key=key))
            self.link(2*i+1, 2*i+1, key)
        self.worker.key = "2"*32
        self.worker.request("submit")
        self.worker.completed()
        self.link(64, ok=False)
        self.assertEqual(len(self.ask("evidence_links")["saved"]), 32)
        self.ask("unlink_evidence", generation=64, revision=2)
        self.assertEqual(self.link(64)["revision"], 65)
        self.ask("unlink_evidence", generation=65, revision=2, ok=False)
        self.assertEqual(len(self.ask("evidence_links")["saved"]), 32)
        self.assertEqual(self.worker.request("status")["dispatches"], 1)

    def test_interrupted_link_and_earlier_reader(self):
        with sqlite3.connect(self.db) as db:
            db.execute("CREATE TRIGGER refuse BEFORE INSERT ON assertion BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.link(ok=False)
        self.assertEqual(self.ask("evidence_links"), dict(generation=1, saved=[], stale=[]))
        with sqlite3.connect(self.db) as db:
            db.execute("DROP TRIGGER refuse")
        self.link()
        data = dict(project="alpha", scope=self.scope, action=dict(op="list"))
        self.assertEqual(self.invoke("--selected", binary=Path(os.environ["ATOMOS_DRAFT_REFERENCE"]),
                                     data=data)["items"], {"count": 1})
        self.assertEqual(self.worker.request("status"), self.status)

    def test_restore_and_digests(self):
        self.link()
        with sqlite3.connect(self.db) as db:
            draft, link = [row[0] for row in db.execute("SELECT text_value FROM assertion ORDER BY id")]
        stored = json.loads(link)
        self.assertEqual(stored["criterion"], hashlib.sha256(
            f"criterion-v1:{self.scope}:1:{draft}".encode()).hexdigest())
        self.assertEqual(stored["proof"]["source"], hashlib.sha256(
            f"sample-v1:{self.worker.scope}:{self.worker.key}".encode()).hexdigest())
        for private in (self.worker.key, self.worker.scope, self.scope, str(self.worker.work), "Check the export"):
            self.assertNotIn(private, link)
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        self.invoke("--restore", self.backup, sha)
        self.assertEqual(self.verify()["outcome"], "unmet")
        with sqlite3.connect(self.db) as db:
            db.execute("UPDATE assertion SET text_value=? WHERE id=2",
                       (link.replace(stored["proof"]["binding"], "0"*64),))
        self.verify(ok=False)
        self.backup.rename(self.tmp / "old-backup")
        self.backup.mkdir(mode=0o700)
        self.invoke("--backup", self.backup, ok=False)


if __name__ == "__main__":
    unittest.main(defaultTest="Evidence")
