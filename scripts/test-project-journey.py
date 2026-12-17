"""Offline cross-process qualification. Synthetic inputs and owner decisions only."""
import json
import os
from pathlib import Path
import resource
import runpy
import sqlite3
import statistics
import subprocess
import sys
import time
import unittest

HERE = Path(__file__).resolve().parent
BIN = Path(os.environ["ATOMOS_PROJECT_BIN"]).resolve(strict=True)
Project = runpy.run_path(str(HERE / "test-project-specs.py"))["ProjectFixture"]
Workspace = runpy.run_path(str(HERE / "test-workspace.py"))["WorkspaceCase"]
Instance = runpy.run_path(str(HERE / "test-instance.py"))["Instance"]


def wire(value):
    return json.dumps(value, separators=(",", ":")).encode()


class Reader(Project):
    calls = 0

    def invoke(self, *args, **kwargs):
        self.calls += 1
        return super().invoke(*args, **kwargs)


def resume():
    """Read from a new interpreter with no previous responses or setup objects."""
    frame = sys.stdin.buffer.read(4097)
    if len(frame) > 4096:
        raise ValueError("oversized fixture input")
    grant = json.loads(frame)
    client = Reader()
    client.root = Path.cwd() / "projects"
    client.launch = Path.cwd() / "launch"
    client.active = BIN
    client.scope = grant["scope"]
    client.assertEqual(client.old("open")["scope"], client.scope)
    status = client.ask("spec_handoff_status")
    brief = client.ask("spec_handoff", revision=status["revision"], disclose=grant["disclose"])
    result = {"brief": brief}
    if grant["inspect_indexes"]:
        result["open"] = client.old("records", action=dict(op="list", view="open"))
        result["work"] = client.ask("work_links")
        result["links"] = client.ask("evidence_links")
        result["proof"] = client.invoke("--evidence", data=dict(project="alpha", scope=client.scope,
            action=dict(op="check_evidence", **grant["receipt"])))
    sys.stdout.buffer.write(wire(dict(calls=client.calls, result=result)))


def measure(operation, expected):
    samples = 30
    times = []
    for i in range(samples+1):
        start = time.monotonic_ns()
        value = operation()
        elapsed = (time.monotonic_ns()-start)/1_000_000
        if value != expected:
            raise AssertionError("unexpected measured response")
        if i:
            times.append(elapsed)
    times.sort()
    return dict(samples=samples, median_ms=round(statistics.median(times), 3),
                p95_ms=round(times[28], 3), p99_ms=round(times[29], 3),
                compact_json_bytes=len(wire(expected)))


class Journey(Project):
    def setUp(self):
        super().setUp()
        self.worker = Workspace()
        self.addCleanup(self.worker.doCleanups)
        self.worker.setUp()
        self.peer = Instance()
        self.addCleanup(self.peer.doCleanups)
        self.peer.projects = self.root
        self.peer.keys = self.tmp / "identity"
        self.peer.client = self.tmp / "client"
        for path in self.peer.keys, self.peer.client:
            path.mkdir(mode=0o700)
        self.peer.invoke("--enroll", cwd=self.peer.keys)
        pin = self.peer.client / "pin.json"
        pin.write_bytes(self.peer.invoke("--pin", self.peer.keys, "alpha"))
        pin.chmod(0o600)
        evidence = self.launch / "evidence.json"
        evidence.write_bytes(wire(dict(project_scope=self.scope, workspace_scope=self.worker.scope,
                                       root=str(self.worker.work))))
        evidence.chmod(0o600)

    def fresh(self, limited=False):
        grant = dict(scope=self.scope, disclose=[2] if limited else [1, 2, 3], inspect_indexes=not limited)
        if not limited:
            grant["receipt"] = dict(revision=7, workspace=self.worker.scope, task_key=self.worker.key)
        output = subprocess.check_output([sys.executable, "-I", __file__, "--resume"],
                                         input=wire(grant), cwd=self.tmp, timeout=12)
        envelope = json.loads(output)
        self.assertEqual(envelope["calls"], 3 if limited else 7)
        return envelope["result"]

    def signed(self):
        proc, challenge = self.peer.begin()
        reply = self.peer.signed(challenge)
        out, err = proc.communicate(reply, timeout=7)
        self.assertEqual((proc.returncode, err), (0, b""))
        return json.loads(out)

    def test_journey(self):
        metrics = {"initial_project_bytes": self.db.stat().st_size}
        # The fixture plays the trusted client. No language model maps owner prose here.
        fields = self.draft(key="count", objective="Verify the export", constraint="Private limit",
                            requirement="Check the sample count", when="the sample export is checked",
                            then="the sample export contains 12 records")
        intent = dict(fields, source="Private planning note")
        before = self.db.read_bytes()
        partial = self.ask("propose", intent=dict(intent, then=""))
        self.assertEqual(partial["state"], "clarify")
        proposal = self.ask("propose", intent=intent)
        self.assertEqual(proposal["document"], dict(version=1, draft=fields, source=intent["source"]))
        self.assertEqual(self.db.read_bytes(), before)
        self.save(0, source=intent["source"], **fields)
        self.save(1)
        self.work(2, key="inspect", description="Inspect the export")
        self.ask("link_work", generation=3, work=dict(scope=self.scope, key="inspect", revision=3),
                 specification=dict(scope=self.scope, key="count", revision=1))
        self.ask("save_spec_handoff", generation=4, specifications=[1, 2], work=[3])
        shown = self.review("count")
        self.assertEqual(shown["document"], proposal["document"])
        self.assertIsNone(shown["review"])
        self.decide(shown)
        self.assertEqual(self.worker.request("status"), {"state": "missing"})
        status = self.worker.run_report()
        self.assertEqual((status["state"], status["dispatches"], status["model_calls"]),
                         ("completed", 1, 0))
        receipt = dict(workspace=self.worker.scope, task_key=self.worker.key)
        proof = self.invoke("--evidence", data=dict(project="alpha", scope=self.scope,
            action=dict(op="link_evidence", key="count", revision=1, generation=6, **receipt)))
        self.assertEqual(proof, dict(revision=7, draft=1, verification="verified", outcome="unmet"))
        self.work(7, key="later", description="Unselected follow up")
        self.save(8, key="excluded", requirement="Do not include this")
        self.worker.stop(self.worker.server)
        self.assertEqual(self.fresh()["proof"], dict(revision=7, verification="unknown", outcome=None))
        self.assertEqual(self.worker.start(), self.worker.scope)
        self.assertEqual(self.worker.request("status"), status)

        # Freeze the complete expected view independently of the returned records.
        count = dict(key="count", revision=1, requirement="Check the sample count",
                     decision="approved", decision_changed=True)
        pending = dict(key="reading-group", revision=2, requirement="add a remote option",
                       decision="pending", decision_changed=False)
        brief = dict(revision=5, status="current", stale=0, withheld=0,
                     specifications=[count, pending], sources_verified=False, execution_authorized=False,
                     open=[dict(key="inspect", revision=3, description="Inspect the export")])
        opened = dict(generation=9, items=dict(inspect=3, later=8))
        expected = dict(brief=brief, open=opened, proof=proof,
                        work=dict(generation=9, current=[dict(revision=4, work=3, specification=1)], stale=[]),
                        links=dict(generation=9, saved=[dict(revision=7, draft=1)], stale=[]))
        limited = dict(brief=dict(brief, status="partial", withheld=2, specifications=[pending], open=[]))
        before = self.db.read_bytes()
        self.assertEqual(self.fresh(), expected)
        self.assertEqual(self.fresh(limited=True), limited)
        self.peer.expected = dict(opened, source="project_memory", project="alpha", operation="open_work_v1")
        proc, challenge = self.peer.begin()
        reply = self.peer.signed(challenge)
        self.peer.finish(proc, reply)
        another, _ = self.peer.begin()
        self.peer.finish(another, reply, "review_required")
        wrong = json.loads(challenge)
        wrong["pin"]["scope"] = "0"*64
        self.peer.signed(wire(wrong), ok=False)

        metrics["direct_open"] = measure(
            lambda: self.old("records", action=dict(op="list", view="open")), opened)
        metrics["signed_open"] = measure(self.signed, self.peer.expected)
        metrics["brief"] = measure(
            lambda: self.ask("spec_handoff", revision=5, disclose=[1, 2, 3]), brief)
        metrics["resume"] = measure(self.fresh, expected)
        metrics["resume"]["project_calls"] = 7
        metrics["restricted"] = measure(lambda: self.fresh(limited=True), limited)
        metrics["restricted"]["project_calls"] = 3
        self.assertEqual(before, self.db.read_bytes())

        # Recovery is confined to this fixture's private stopped store.
        sha = self.export()
        metrics["backup_bytes"] = (self.backup / "project.amg").stat().st_size
        self.project.rename(self.tmp / "stopped")
        start = time.monotonic_ns()
        self.invoke("--restore", self.backup, sha)
        metrics["restore_ms"] = round((time.monotonic_ns()-start)/1_000_000, 3)
        self.assertEqual(self.fresh(), expected)
        self.assertEqual(self.signed(), self.peer.expected)

        snapshot = self.ask("export_spec", key="count", revision=1, profile="restricted")
        self.assertNotIn("Private", snapshot["markdown"])
        snapshot["markdown"] = snapshot["markdown"].replace("contains 12 records", "is flagged as failed")
        preview = self.ask("preview_import", input=snapshot)
        self.assertEqual((preview["state"], preview["incoming"]), ("ready", ["criterion"]))
        request = dict(project="alpha", scope=self.scope,
                       action=dict(op="apply_import", input=snapshot, generation=9, target=preview["target"]))
        self.assertEqual(self.invoke("--apply-import", data=request),
                         dict(revision=10, review="pending", execution_authorized=False))
        self.invoke("--apply-import", data=request, ok=False)
        self.assertIsNone(self.review("count")["review"])
        self.assertEqual(self.fresh(), dict(
            brief=dict(brief, stale=1, status="stale", specifications=[pending]),
            open=dict(opened, generation=10),
            work=dict(generation=10, current=[], stale=[4]),
            links=dict(generation=10, saved=[], stale=[7]),
            proof=dict(revision=7, verification="stale", outcome=None)))
        self.assertEqual(self.fresh(limited=True), limited)
        self.assertEqual(self.worker.request("status"), status)
        with sqlite3.connect((self.worker.work / "tasks/tasks.db").as_uri()+"?mode=ro", uri=True) as db:
            self.assertEqual(db.execute("SELECT count(*),sum(dispatches) FROM task").fetchone(), (1, 1))
        metrics["final_project_bytes"] = self.db.stat().st_size
        usage = Path(f"/proc/{self.worker.server.pid}/status").read_text().splitlines()
        metrics["restarted_worker_peak_rss_kib"] = int(next(
            row.split()[1] for row in usage if row.startswith("VmHWM:")))
        metrics["task_db_bytes"] = (self.worker.work / "tasks/tasks.db").stat().st_size
        metrics["largest_child_peak_rss_kib"] = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
        print(json.dumps(metrics, sort_keys=True))


if __name__ == "__main__":
    if sys.argv[1:] == ["--resume"]:
        resume()
    else:
        unittest.main(defaultTest="Journey")
