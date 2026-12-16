"""Exercise the production sample workspace with separate clients and synthetic data."""
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import stat
import subprocess
import tempfile
import time
import unittest


class WorkspaceCase(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        self.work = root / "project"
        self.work.mkdir(mode=0o700)
        self.cli = root / "atomos-workspace"
        for name in ("atomos-tools", "atomos-workspace"):
            shutil.copyfile(Path(os.environ["ATOMOS_WORKSPACE_BIN_DIR"]) / name, root / name)
            (root / name).chmod(0o700)
        self.invoke("--init-sample")
        self.invoke("--init-sample", success=False)
        self.scope = self.start()
        self.key = "1" * 32

    def invoke(self, mode, data=b"", success=True):
        proc = subprocess.run([self.cli, mode], cwd=self.work, input=data,
                              capture_output=True, timeout=18)
        self.assertEqual(proc.returncode == 0, success, proc.stderr)
        self.assertNotIn(os.fsencode(self.work), proc.stdout + proc.stderr)
        if success and proc.stdout:
            return json.loads(proc.stdout)

    def start(self):
        self.server = subprocess.Popen([self.cli, "--serve"], cwd=self.work,
                                       stdin=subprocess.DEVNULL)
        self.addCleanup(self.stop, self.server)
        end = time.monotonic() + 5
        while time.monotonic() < end:
            self.assertIsNone(self.server.poll())
            result = subprocess.run([self.cli, "--scope"], cwd=self.work,
                                    capture_output=True, timeout=4)
            if result.returncode == 0:
                self.assertEqual(stat.S_IMODE((self.work / "worker.sock").stat().st_mode), 0o600)
                return json.loads(result.stdout)["scope"]
            time.sleep(0.02)
        self.fail("worker did not become ready")

    @staticmethod
    def stop(proc):
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=5)

    def frame(self, op, **changes):
        fields = dict(op=op, scope=self.scope, key=self.key)
        fields.update(changes)
        return json.dumps(fields).encode()

    def request(self, op):
        return self.invoke("--request", self.frame(op))

    def completed(self):
        end = time.monotonic() + 5
        while time.monotonic() < end:
            status = self.request("status")
            if status["state"] == "completed":
                return status
            time.sleep(0.02)
        self.fail("no verified completion")

    def test_frame_limit(self):
        request = self.frame("status").ljust(1024)
        self.assertEqual(self.invoke("--request", request), {"state": "missing"})
        self.invoke("--request", request + b" ", success=False)

    def test_lost_reply_reconnect_and_restart(self):
        self.assertEqual(self.request("status"), {"state": "missing"})
        # Disconnect without reading any acknowledgement.
        with socket.socket(socket.AF_UNIX) as stream:
            stream.connect(str(self.work / "worker.sock"))
            stream.sendall(self.frame("submit"))
            stream.shutdown(socket.SHUT_WR)
        summary = dict(state="completed", id=1, dispatches=1, route="local", model_calls=0)
        self.assertEqual(self.completed(), summary)
        self.assertEqual(self.request("submit"), summary)
        # The result must survive loss of the source file and a clean restart.
        (self.work / "files/sample-report.txt").unlink()
        self.stop(self.server)
        self.assertEqual(self.server.returncode, 0)
        self.assertEqual(self.start(), self.scope)
        self.assertEqual(self.request("result"), dict(summary, report={
            "status": "Failed", "evidence": "Expected 12 records, received 9."}))
        self.assertEqual(self.request("status"), summary)
        self.key = "2" * 32
        self.assertEqual(self.request("result"), {"state": "missing"})

    def test_procedure_restart_and_explicit_reuse(self):
        spec = dict(name="check_sample_report", version=1, report="sample_report")
        run = self.frame("run", procedure=spec)
        self.assertEqual(self.invoke("--request", run)["id"], 1)
        summary = dict(state="completed", id=1, dispatches=1, route="local",
                       model_calls=0, procedure=spec)
        self.assertEqual(self.completed(), summary)
        self.assertEqual(self.memory("recall"), {"state": "empty", "generation": 0})
        fact = self.memory("remember", key=self.key, generation=0)
        edit = self.memory("correct", revision=fact["revision"], assessment="resolved")
        self.invoke("--request", self.frame("submit"), success=False)
        self.key = "2" * 32
        self.invoke("--request", self.frame("run", procedure=spec))
        self.assertEqual(self.completed(), dict(summary, id=2))
        other = self.memory("preview_result", key=self.key, include_assessment=True)
        self.assertNotIn("owner_assessment", other["preview"])
        report = dict(status="Failed", evidence="Expected 12 records, received 9.")
        self.assertEqual(self.request("result"), dict(summary, id=2, report=report))
        self.stop(self.server)
        (self.work / "files/sample-report.txt").unlink()
        self.assertEqual(self.start(), self.scope)
        self.key = "1" * 32
        self.assertEqual(self.invoke("--request", run), summary)
        self.assertEqual(self.request("result"), dict(summary, report=report))
        self.assertEqual(self.request("cancel"), summary)
        self.assertEqual(self.memory("recall"), edit)
        self.assertEqual(self.request("status"), summary)

    def test_procedure_refuses_substitution(self):
        spec = dict(name="check_sample_report", version=1, report="sample_report")
        run = self.frame("run", procedure=spec)
        for bad in (dict(spec, version=0), dict(spec, version=2), dict(spec, version="1"),
                    dict(spec, report="other"), dict(spec, report=1), dict(spec, name="run"),
                    dict(spec, max_dispatches=2), dict(spec, policy="other"), {},
                    list(spec.values()), None):
            self.invoke("--request", self.frame("run", procedure=bad), success=False)
        for bad in (self.frame("run"), self.frame("submit", procedure=spec),
                    self.frame("run", procedure=spec, scope="other"),
                    self.frame("run", procedure=spec, owner="other"),
                    self.frame("run", procedure=spec, tool="write"),
                    run.replace(b'"version": 1', b'"version": 2, "version": 1')):
            self.invoke("--request", bad, success=False)
        self.assertEqual(self.request("status"), {"state": "missing"})
        self.assertEqual(self.request("submit")["id"], 1)
        self.invoke("--request", run, success=False)
        self.assertNotIn("procedure", self.completed())

    def plan(self, **changes):
        spec = dict(name="check_sample_report", version=1, report="sample_report")
        fields = dict(generation=1, procedure=spec, first_at=int(time.time()) + 3,
                      interval_seconds=60, runs=1)
        return dict(fields, **changes)

    def test_schedule_off_by_default_and_cancel(self):
        self.assertEqual(self.memory("schedule_status"), {"state": "off"})
        plan = self.plan(first_at=int(time.time()) + 60)
        for bad in (dict(plan, runs=0), dict(plan, runs=25), dict(plan, first_at=1),
                    dict(plan, interval_seconds=59), dict(plan, generation=2),
                    dict(plan, procedure=dict(plan["procedure"], version=2)),
                    dict(plan, procedure=dict(plan["procedure"], report="other")),
                    dict(plan, tool="other"), dict(plan, runs=True)):
            self.memory("schedule", False, schedule=bad)
        self.memory("schedule", False, scope="other", schedule=plan)
        self.assertEqual(self.memory("schedule_status"), {"state": "off"})
        first = self.memory("schedule", schedule=plan)
        self.assertEqual(first["state"], "active")
        self.assertEqual(self.memory("schedule", schedule=plan), first)
        self.memory("schedule", False, schedule=dict(plan, runs=2))
        self.memory("schedule", False, schedule=dict(plan, generation=2))
        self.memory("cancel_schedule", False, scope="other", generation=1)
        self.memory("cancel_schedule", False, generation=2)
        cancelled = self.memory("cancel_schedule", generation=1)
        self.assertEqual(cancelled["state"], "cancelled")
        self.stop(self.server)
        self.assertEqual(self.start(), self.scope)
        self.assertEqual(self.memory("schedule", schedule=plan), cancelled)
        self.assertEqual(self.memory("scheduled_result", generation=1, occurrence=1),
                         {"state": "missing"})
        second = self.memory("schedule", schedule=dict(plan, generation=2))
        self.memory("cancel_schedule", False, generation=1)
        self.assertEqual(self.memory("schedule_status"), second)
        self.assertEqual(self.memory("schedule_status", generation=1), cancelled)
        self.memory("cancel_schedule", generation=2)

    def test_schedule_runs_without_client_and_survives_restart(self):
        plan = self.plan()
        self.memory("schedule", schedule=plan)
        # No client or trigger is present when the check is due.
        time.sleep(max(0, plan["first_at"] + 1 - time.time()))
        with sqlite3.connect((self.work / "tasks/tasks.db").as_uri() + "?mode=ro",
                             uri=True) as conn:
            self.assertEqual(conn.execute("SELECT count(*) FROM task").fetchone(), (1,))
        conn.close()
        end = time.monotonic() + 5
        while time.monotonic() < end:
            status = self.memory("schedule_status")
            if status["state"] == "completed":
                break
            time.sleep(0.05)
        self.assertEqual(status["state"], "completed")
        self.assertEqual(status["accepted"], 1)
        self.assertEqual(status["last_task"], 1)
        self.stop(self.server)
        (self.work / "files/sample-report.txt").unlink()
        self.assertEqual(self.start(), self.scope)
        self.assertEqual(self.memory("schedule", schedule=plan), status)
        self.memory("scheduled_result", False, scope="other", generation=1, occurrence=1)
        self.memory("preview_exception", False, generation=1)
        self.memory("preview_occurrence", False, generation=1, occurrence=2)
        self.memory("preview_occurrence", False, generation=1, occurrence=1, scope="other")
        preview = self.memory("preview_occurrence", generation=1, occurrence=1)
        self.assertIn("9 of 12", preview["preview"]["finding"])
        self.assertNotIn(self.scope, json.dumps(preview))
        self.assertFalse(preview["sent"])
        result = self.memory("scheduled_result", generation=1, occurrence=1)
        self.assertEqual(result, dict(id=1, dispatches=1, model_calls=0, route="local",
                                      state="completed", procedure=plan["procedure"],
                                      report=dict(status="Failed", evidence="Expected 12 records, received 9.")))
        self.assertEqual(self.memory("recall"), {"state": "empty", "generation": 0})
        self.assertEqual(self.request("status"), {"state": "missing"})
        self.assertEqual(self.memory("scheduled_result", generation=1, occurrence=2),
                         {"state": "missing"})

    def test_review_one_result_without_dispatch_or_disclosure(self):
        self.memory("preview_result", False, key=self.key)
        self.request("submit")
        self.completed()
        self.assertEqual(self.request("result")["dispatches"], 1)
        for fields in (dict(scope="stale"), dict(send=True), dict(approved=True),
                       dict(destination="outside"), dict(prompt="private"),
                       dict(generation=1), dict(include_assessment=1)):
            self.memory("preview_result", False, key=self.key, **fields)
        for op in ("send", "approve_preview", "share"):
            self.memory(op, False, key=self.key)
        frame = self.frame("preview_result")
        self.invoke("--request", b'{"key":"other",' + frame[1:], success=False)
        expected = dict(state="review_required", sent=False, model_calls=0, preview={
            "finding": "The verified sample export failed. It contained 9 of 12 expected records.",
            "uncertainty": "The saved report does not establish the cause or the current state.",
            "question": "What evidence would help explain the three missing records?"})
        self.assertEqual(self.request("preview_result"), expected)
        fact = self.memory("remember", key=self.key, generation=0)
        edit = self.memory("correct", revision=fact["revision"], assessment="resolved")
        self.stop(self.server)
        (self.work / "files/sample-report.txt").unlink()
        self.assertEqual(self.start(), self.scope)
        self.assertEqual(self.request("preview_result"), expected)
        enriched = self.memory("preview_result", key=self.key, include_assessment=True)
        self.assertEqual(enriched, dict(expected, preview=dict(expected["preview"],
                                                               owner_assessment="resolved")))
        self.assertLessEqual(len(json.dumps(enriched).encode()), 512)
        self.assertEqual(self.memory("recall"), edit)
        self.memory("forget", revision=edit["revision"])
        self.assertEqual(self.memory("preview_result", key=self.key, include_assessment=True),
                         expected)
        self.assertEqual(self.memory("schedule_status"), {"state": "off"})
        db = self.work / "tasks/tasks.db"
        with sqlite3.connect(db.as_uri() + "?mode=ro", uri=True) as conn:
            self.assertEqual(conn.execute("SELECT count(*),sum(dispatches) FROM task").fetchone(),
                             (1, 1))
        conn.close()

    def test_exception_preview_checks_reason_and_binding(self):
        self.memory("preview_exception", False, generation=1)
        (self.work / "files/sample-report.txt").write_text("private fixture content")
        self.memory("schedule", schedule=self.plan())
        self.memory("preview_exception", False, generation=1)
        end = time.monotonic() + 9
        while time.monotonic() < end:
            status = self.memory("schedule_status")
            if status["state"] == "needs_review":
                break
            time.sleep(0.1)
        self.assertEqual(status["reason"], "failed")
        self.memory("preview_exception", False, scope="stale", generation=1)
        self.memory("preview_occurrence", False, generation=1, occurrence=1)
        self.memory("preview_exception", False, generation=1, reason="missed")
        draft = self.memory("preview_exception", generation=1)
        self.assertEqual(draft, dict(state="review_required", sent=False, model_calls=0, preview={
            "finding": "A scheduled sample check failed or could not be verified.",
            "uncertainty": "This stop reason alone does not establish an export result or authorize a retry.",
            "question": "How can I distinguish a check failure from a failed export?"}))
        self.assertEqual(self.memory("schedule_status"), status)
        self.stop(self.server)
        self.assertEqual(self.start(), self.scope)
        self.assertEqual(self.memory("preview_exception", generation=1), draft)
        self.stop(self.server)
        db = self.work / "tasks/tasks.db"
        with sqlite3.connect(db) as conn:
            self.assertEqual(conn.execute("SELECT count(*),sum(dispatches) FROM task").fetchone(),
                             (1, 1))
            conn.execute("UPDATE report_schedule SET binding='stale'")
        conn.close()
        self.assertEqual(self.start(), self.scope)
        self.memory("preview_exception", False, generation=1)

    def test_only_a_bound_sample(self):
        frame = self.frame("submit")
        for bad in (self.frame("submit", owner="stranger"), self.frame("submit", id=1),
                    self.frame("submit", scope="other"), self.frame("submit", key=""),
                    self.frame("submit", path="other"), self.frame("submit", goal="write"),
                    self.frame("execute"), frame + b"{}", b'{"op":"cancel",' + frame[1:],
                    b"x" * 1025, b"", b"scope"):
            self.invoke("--request", bad, success=False)
        self.assertEqual(self.request("status"), {"state": "missing"})
        self.invoke("--serve", success=False)
        self.assertEqual(self.request("submit")["id"], 1)
        self.completed()
        for op in ("status", "result", "cancel"):
            self.invoke("--request", self.frame(op, scope="foreign"), success=False)
        self.work.chmod(0o755)
        try:
            self.invoke("--scope", success=False)
        finally:
            self.work.chmod(0o700)

    def test_killed_after_start_never_replays(self):
        self.request("submit")
        db = self.work / "tasks/tasks.db"
        end = time.monotonic() + 4
        with sqlite3.connect(db.as_uri() + "?mode=ro", uri=True, timeout=1) as conn:
            while time.monotonic() < end:
                if conn.execute("SELECT state FROM task WHERE id=1").fetchone() == ("running",):
                    self.server.kill()
                    self.server.wait(timeout=5)
                    break
                time.sleep(0.001)
            else:
                self.fail("missed running phase")
        conn.close()
        self.assertEqual(self.start(), self.scope)
        state = self.request("status")
        self.assertEqual(state["state"], "interrupted")
        self.assertEqual(self.request("submit"), state)
        cancelled = self.request("cancel")
        self.assertEqual(cancelled["state"], "cancelled")
        self.assertEqual(cancelled["dispatches"], state["dispatches"])
        self.assertEqual(self.request("result"), cancelled)
        self.memory("preview_result", False, key=self.key)
        self.memory("remember", False, key=self.key, generation=0)
        self.assertEqual(self.memory("recall")["state"], "empty")

    def memory(self, op, success=True, **fields):
        data = {"scope": self.scope, "op": op, **fields}
        return self.invoke("--request", json.dumps(data).encode(), success)

    def indexes(self, expected):
        db = self.work / "memory/memory.db"
        conn = sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)
        try:
            for table in ("assertion", "source", "fact_search"):
                count = conn.execute("SELECT count(*) FROM " + table).fetchone()[0]
                self.assertEqual(count, expected[table])
            for word in ("failed", "resolved"):
                count = conn.execute(
                    "SELECT count(*) FROM fact_search WHERE fact_search MATCH ?", (word,)
                ).fetchone()[0]
                self.assertEqual(count, expected[word])
        finally:
            conn.close()

    def learn(self, op, success=True, **fields):
        return self.memory("learning", success, action=dict(op=op, **fields))

    def run_report(self):
        spec = dict(name="check_sample_report", version=1, report="sample_report")
        self.memory("run", key=self.key, procedure=spec)
        return self.completed()

    def test_learning_requires_verified_procedure(self):
        empty = {"state": "empty", "generation": 0}
        self.assertEqual(self.learn("review"), empty)
        proposal = dict(op="propose", key=self.key, generation=0)
        self.memory("learning", False, action=proposal)
        self.request("submit")
        self.completed()
        self.memory("learning", False, action=proposal)
        self.learn("summary", False, key=self.key)
        self.key = "2" * 32
        self.run_report()
        proposal["key"] = self.key
        self.memory("learning", False, scope="0" * 64, action=proposal)
        for extra in (dict(approve=True), dict(expected=12), dict(task=1),
                      dict(command="run"), dict(source="verified"), dict(generation=9)):
            self.memory("learning", False, action=dict(proposal, **extra))
        self.assertEqual(self.learn("review"), empty)
        self.assertEqual(self.request("status")["dispatches"], 1)

    def test_learning_review_activate_and_rollback(self):
        original = self.run_report()
        baseline = self.request("result")
        plain = baseline["report"]
        detailed = dict(plain, missing_records=3)
        self.assertEqual(self.learn("summary", key=self.key)["report"], plain)
        candidate = self.learn("propose", key=self.key, generation=0)
        self.assertEqual(candidate, dict(state="pending", revision=1,
                                         baseline=plain, candidate=detailed))
        self.learn("propose", False, key=self.key, generation=0)
        self.assertEqual(self.learn("summary", key=self.key)["applied"], False)
        self.stop(self.server)
        self.assertEqual(self.start(), self.scope)
        review = self.learn("review")
        self.assertEqual(review["source"]["task"], original["id"])
        self.assertEqual(review["evaluation"], dict(metric="exact_report_with_shortfall_when_applicable",
                                                    cases=12, baseline=8, candidate=12))
        self.assertNotIn(self.key, json.dumps(review))
        self.assertEqual(review["baseline"], plain)
        self.assertEqual(review["candidate"], detailed)
        token = review["review_digest"]
        self.learn("approve", False, revision=1, review_digest="wrong")
        self.learn("approve", False, revision=2, review_digest=token)
        self.learn("rollback", False, revision=1)
        self.assertEqual(self.learn("approve", revision=1, review_digest=token),
                         dict(state="active", revision=2))
        self.learn("approve", False, revision=1, review_digest=token)
        self.learn("reject", False, revision=2)
        self.stop(self.server)
        self.assertEqual(self.start(), self.scope)
        self.assertEqual(self.learn("review")["state"], "active")
        self.assertEqual(self.learn("summary", key=self.key),
                         dict(task=original["id"], report=detailed, applied=True, model_calls=0))
        self.assertEqual(self.request("result"), baseline)
        self.assertEqual(self.request("status"), original)
        self.key = "2" * 32
        second = self.run_report()
        self.assertEqual(self.learn("summary", key=self.key),
                         dict(task=second["id"], report=detailed, applied=True, model_calls=0))
        self.learn("rollback", False, revision=1)
        self.assertEqual(self.learn("rollback", revision=2), dict(state="rolled_back", revision=3))
        self.assertEqual(self.learn("summary", key=self.key)["report"], plain)
        self.learn("approve", False, revision=3, review_digest=token)
        self.learn("forget", False, revision=2)
        self.assertEqual(self.learn("forget", revision=3), dict(state="empty", generation=3))
        self.indexes(dict(assertion=0, source=0, fact_search=0, failed=0, resolved=0))
        self.learn("propose", False, key=self.key, generation=0)
        self.assertEqual(self.request("status"), second)

    def test_learning_rejection_forgetting_and_assessment(self):
        self.run_report()
        self.learn("propose", key=self.key, generation=0)
        token = self.learn("review")["review_digest"]
        self.assertEqual(self.learn("reject", revision=1), dict(state="rejected", revision=2))
        self.learn("approve", False, revision=2, review_digest=token)
        self.assertFalse(self.learn("summary", key=self.key)["applied"])
        self.learn("forget", revision=2)
        self.learn("propose", key=self.key, generation=2)
        self.learn("approve", False, revision=3, review_digest=token)
        self.learn("approve", revision=3, review_digest=self.learn("review")["review_digest"])
        fact = self.memory("remember", key=self.key, generation=4)
        corrected = self.memory("correct", revision=fact["revision"], assessment="resolved")
        self.learn("forget", revision=4)
        self.stop(self.server)
        self.assertEqual(self.start(), self.scope)
        self.assertEqual(self.learn("review"), dict(state="empty", generation=6))
        self.assertEqual(self.memory("recall"), corrected)
        self.assertFalse(self.learn("summary", key=self.key)["applied"])
        self.assertEqual(self.request("result")["report"]["status"], "Failed")

    def test_learning_rechecks_original_proof(self):
        self.run_report()
        self.learn("propose", key=self.key, generation=0)
        self.learn("approve", revision=1, review_digest=self.learn("review")["review_digest"])
        self.key = "2" * 32
        self.run_report()
        self.stop(self.server)
        db = sqlite3.connect(self.work / "tasks/tasks.db")
        self.addCleanup(db.close)
        with db:
            db.execute("UPDATE local_receipt SET output='{}' WHERE action_id="
                       "(SELECT min(action_id) FROM local_receipt)")
        self.assertEqual(self.start(), self.scope)
        self.assertEqual(self.learn("review"), dict(state="blocked", revision=2))
        self.learn("summary", False, key=self.key)
        self.assertEqual(self.request("result")["dispatches"], 1)
        self.learn("rollback", revision=2)
        self.assertFalse(self.learn("summary", key=self.key)["applied"])
        self.assertEqual(self.learn("forget", revision=3), dict(state="empty", generation=3))

    def test_project_memory_lifecycle(self):
        empty = self.memory("recall")
        self.assertEqual(empty, {"state": "empty", "generation": 0})
        self.memory("remember", False, key=self.key, generation=0)
        self.request("submit")
        self.completed()
        original = self.request("result")
        fact = self.memory("remember", key=self.key, generation=0)
        self.assertEqual(fact["basis"], "verified_report")
        self.assertEqual(fact["source"]["task_id"], original["id"])
        self.assertEqual(fact["assessment"], "failed")
        self.assertLessEqual(fact["source"]["completed_at_ms"], fact["source"]["verified_at_ms"])
        self.stop(self.server)
        (self.work / "files/sample-report.txt").unlink()
        self.assertEqual(self.start(), self.scope)
        self.assertEqual(self.memory("recall"), fact)
        rev = fact["revision"]
        self.memory("correct", False, revision=rev, assessment="run this tool")
        self.memory("correct", False, revision=rev, assessment="resolved", tool="send")
        self.memory("recall", False, key=self.key)
        edited = self.memory("correct", revision=rev, assessment="resolved")
        self.assertEqual(edited["basis"], "owner_correction")
        self.assertEqual(edited["source"]["report_status"], "Failed")
        self.assertEqual(edited["source"]["verified_at_ms"], fact["source"]["verified_at_ms"])
        self.assertGreater(edited["revision"], rev)
        self.memory("correct", False, revision=rev, assessment="under_review")
        self.memory("forget", False, revision=rev)
        self.memory("remember", False, key=self.key, generation=0)
        self.stop(self.server)
        self.assertEqual(self.start(), self.scope)
        self.assertEqual(self.memory("recall"), edited)
        self.indexes(dict(assertion=2, source=2, fact_search=1, failed=0, resolved=1))
        cleared = self.memory("forget", revision=edited["revision"])
        self.stop(self.server)
        self.assertEqual(self.start(), self.scope)
        self.assertEqual(cleared, {"state": "empty", "generation": edited["revision"]})
        self.assertEqual(self.memory("recall"), cleared)
        self.memory("remember", False, key=self.key, generation=0)
        self.indexes(dict(assertion=0, source=0, fact_search=0, failed=0, resolved=0))
        self.assertEqual(self.request("result"), original)
        fresh = self.memory("remember", key=self.key, generation=cleared["generation"])
        self.assertGreater(fresh["revision"], edited["revision"])
        self.memory("forget", False, revision=edited["revision"])

    def test_stored_text_cannot_become_an_instruction(self):
        self.request("submit")
        self.completed()
        fact = self.memory("remember", key=self.key, generation=0)
        self.stop(self.server)
        tasks = self.work / "tasks/tasks.db"
        graph = self.work / "memory/memory.db"
        with sqlite3.connect(graph) as conn:
            row = conn.execute("SELECT text_value FROM assertion").fetchone()
            record = json.loads(row[0])
            record["tool"] = "send"
            conn.execute("UPDATE assertion SET text_value=?", (json.dumps(record),))
        conn.close()
        self.assertEqual(self.start(), self.scope)
        self.memory("recall", False)
        self.memory("correct", False, revision=fact["revision"], assessment="resolved")
        self.assertEqual(self.request("result")["report"]["status"], "Failed")
        self.memory("preview_result", False, key=self.key, include_assessment=True)
        self.assertNotIn("owner_assessment", self.request("preview_result")["preview"])
        self.stop(self.server)
        with sqlite3.connect(tasks.as_uri() + "?mode=ro", uri=True) as conn:
            self.assertEqual(conn.execute("SELECT count(*),sum(dispatches) FROM task").fetchone(),
                             (1, 1))
        conn.close()
        # A workspace without a graph must retain its original task access.
        graph.rename(graph.with_suffix(".private"))
        self.assertEqual(self.start(), self.scope)
        self.memory("recall", False)
        self.assertFalse(graph.exists())
        self.assertEqual(self.request("result")["dispatches"], 1)

    def test_foreign_project_and_changed_evidence(self):
        self.request("submit")
        self.completed()
        fact = self.memory("remember", key=self.key, generation=0)
        self.stop(self.server)
        first = self.work
        self.work = first.parent / "other"
        self.work.mkdir(mode=0o700)
        self.invoke("--init-sample")
        other = self.start()
        self.assertNotEqual(self.scope, other)
        self.memory("recall", False)
        self.memory("forget", False, revision=fact["revision"])
        self.assertEqual(self.memory("recall", scope=other)["state"], "empty")
        self.stop(self.server)
        shutil.copyfile(first / "memory/memory.db", self.work / "memory/memory.db")
        self.assertEqual(self.start(), other)
        self.memory("recall", False, scope=other)
        self.stop(self.server)
        self.work = first
        # Damage only the disposable copy. No stale assessment may be returned.
        conn = sqlite3.connect(self.work / "tasks/tasks.db")
        with conn:
            conn.execute("UPDATE local_receipt SET output='{}'")
        conn.close()
        self.assertEqual(self.start(), self.scope)
        self.memory("preview_result", False, key=self.key)
        self.memory("recall", False)
        self.memory("correct", False, revision=fact["revision"], assessment="resolved")
        self.assertEqual(self.memory("forget", revision=fact["revision"])["state"], "empty")



if __name__ == "__main__":
    unittest.main()
