"""Unattended execution in disposable catalogs. No service, socket or live account."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import runpy
import subprocess
import unittest

fixtures = runpy.run_path(str(Path(__file__).with_name("test-project-changes.py")))
token = fixtures["token"]
HOST = {"operation": "check_catalog"}


class Execution(unittest.TestCase):
    command = fixtures["Changes"].command
    call = fixtures["Changes"].call
    post = fixtures["Changes"].post
    cursor = fixtures["Changes"].cursor
    sql = fixtures["Changes"].sql
    git = fixtures["Changes"].git
    save = fixtures["Changes"].save
    act = fixtures["Changes"].act
    approve = fixtures["Changes"].approve

    def setUp(self):
        fixtures["Changes"].setUp(self)
        self.command(op="work", ok=False)
        self.assertEqual(self.command(op="enable_execution"),
                         {"state": "execution_enabled", "network": False})

    def task(self, kind="status", n=1, project=None, ok=True, **fields):
        return self.command(ok=ok, op="assignment", id=project or self.project, task=token(n),
                            action=dict(kind=kind, **fields))

    def publish(self, notice=True):
        self.job = dict(operation="publish_change", change=token(10), publication=self.approve(),
                        simulate_notice=notice)
        result = self.task("submit", job=self.job)
        self.assertEqual(result["state"], "queued")
        self.assertFalse(self.dest.exists())
        return result

    def work(self):
        return self.command(op="work")["steps"]

    def wait_for_notice(self):
        self.publish()
        self.assertEqual(self.work(), 1)
        pending = self.task()
        self.assertEqual(pending["state"], "waiting_approval")
        self.assertEqual(pending["local_evidence"], "files_match")
        self.assertEqual(pending["outside"]["payload"], {"files_match":True, "file_count":4})
        self.assertEqual(pending["outside"]["uses"], 1)
        self.assertEqual(pending["network_calls"], 0)
        self.assertNotIn("Private conversation", str(pending))
        self.assertEqual(self.sql("SELECT count(*) FROM simulated_notice"), [(0,)])
        return pending["request"]

    def test_independent_worker_local_change_and_host_job_no_requests(self):
        first = self.publish(False)
        self.assertEqual(self.task("submit", job=self.job), first)
        self.task("submit", n=2, job=HOST)
        # All submitting processes have exited. Run with no attached terminal
        # and discard the worker reply to model a disconnected observer.
        subprocess.run([fixtures["helpers"]["BIN"]], cwd=self.root, start_new_session=True,
                       input=b'{"op":"work"}', stdout=subprocess.DEVNULL, check=True, timeout=15)
        self.assertEqual(self.work(), 0)
        self.assertEqual(self.task()["local_evidence"], "files_match")
        self.assertEqual(self.task(n=2)["local_evidence"], "catalog_checked")
        self.assertEqual(self.act("verify")["state"], "files_match")
        self.assertEqual(self.git("rev-parse", "HEAD"), self.base)
        for n in (1, 2):
            self.assertEqual(self.task(n=n)["state"], "completed")
            self.assertNotIn("request", self.task(n=n))
        self.assertEqual(self.sql("SELECT count(request) FROM assignment"), [(0,)])
        self.assertEqual(self.sql("SELECT count(*) FROM simulated_notice"), [(0,)])
        events = [e for e in self.call("page")["events"] if e["kind"] == "assignment"]
        self.assertEqual([e["state"] for e in events if e["task"] == token(1)],
                         ["queued", "running", "completed"])
        self.assertEqual(events[-1]["actor"], "instance")

    def test_one_pending_decision_allows_other_project_to_finish(self):
        request = self.wait_for_notice()
        other = self.command(op="create", key=token(70), name="Independent")["id"]
        self.task("submit", n=2, project=other, job=HOST)
        self.assertEqual(self.work(), 1)
        self.assertEqual(self.task(n=2, project=other)["state"], "completed")
        self.assertEqual(self.task(project=other)["state"], "missing")
        self.task("decide", project=other, request=request, allow=True, ok=False)
        self.assertEqual(self.task("submit", job=self.job)["request"], request)
        self.task("submit", job=dict(self.job, simulate_notice=False), ok=False)
        self.assertEqual(self.work(), 0)
        self.assertEqual(self.sql("SELECT count(*) FROM assignment_event WHERE state='waiting_approval'"), [(1,)])
        self.assertEqual(self.sql("SELECT count(*) FROM simulated_notice"), [(0,)])
        self.task("decide", request=request, allow=False)
        self.assertEqual(self.task("submit", job=self.job)["state"], "denied")
        self.task("decide", request=request, allow=True, ok=False)
        self.assertEqual(self.work(), 0)

    def test_concurrent_workers_consume_only_once(self):
        request = self.wait_for_notice()
        self.task("decide", request=token(1), allow=True, ok=False)
        self.task("decide", request=request, allow=True)
        self.assertEqual(self.sql("SELECT count(*) FROM simulated_notice"), [(0,)])
        with ThreadPoolExecutor(max_workers=2) as pool:
            steps = list(pool.map(lambda _: self.work(), range(2)))
        self.assertEqual(sorted(steps), [0, 1])
        self.assertEqual(self.sql("SELECT request FROM simulated_notice"), [(request,)])
        self.assertTrue(self.task()["simulated_notice_consumed"])
        self.assertEqual(self.task()["state"], "completed")
        self.task("decide", request=request, allow=True, ok=False)
        self.assertEqual(self.work(), 0)

    def test_cancel_before_dispatch(self):
        self.publish()
        self.task("cancel")
        self.assertEqual(self.work(), 0)
        self.assertFalse(self.dest.exists())
        self.assertEqual(self.task("submit", job=self.job)["state"], "cancelled")

    def test_revoked_after_approval(self):
        self.task("decide", request=self.wait_for_notice(), allow=True)
        self.task("revoke")
        self.assertEqual(self.work(), 0)
        self.assertEqual(self.task()["state"], "revoked")
        self.assertEqual(self.task()["local_evidence"], "files_match")
        self.assertEqual(self.sql("SELECT count(*) FROM simulated_notice"), [(0,)])

    def test_expiry_blocks_dispatch_after_approval(self):
        self.task("decide", request=self.wait_for_notice(), allow=True)
        self.sql("UPDATE assignment SET expires=0")
        self.assertEqual(self.work(), 1)
        self.assertEqual(self.task()["state"], "expired")
        self.assertFalse(self.task()["simulated_notice_consumed"])

    def test_expiry_before_decision(self):
        request = self.wait_for_notice()
        self.sql("UPDATE assignment SET expires=0")
        self.assertNotIn("request", self.task())
        self.assertEqual(self.task("decide", request=request, allow=True)["state"], "expired")
        self.assertEqual(self.work(), 0)

    def test_changed_files_after_decision(self):
        self.task("decide", request=self.wait_for_notice(), allow=True)
        (self.dest / "tasks.md").write_text("Do something else")
        self.work()
        self.assertEqual(self.task()["state"], "invalidated")
        self.assertEqual(self.sql("SELECT count(*) FROM simulated_notice"), [(0,)])

    def test_changed_payload_cannot_use_original_grant(self):
        self.task("decide", request=self.wait_for_notice(), allow=True)
        self.sql("UPDATE assignment SET request='different'")
        self.work()
        self.assertEqual(self.task()["state"], "invalidated")
        self.assertFalse(self.task()["simulated_notice_consumed"])

    def test_invalid_operations_and_external_fields(self):
        for job in ({"operation":"shell"}, {"operation":"push"}, dict(HOST, admin=True),
                    dict(HOST, url="https://other.invalid"), dict(HOST, path="../elsewhere")):
            self.task("submit", job=job, ok=False)
        self.command(op="work", command="extra", ok=False)
        self.command(op="enable_execution", force=True, ok=False)
        self.assertEqual(self.task(), {"state":"missing"})
        self.assertEqual(self.work(), 0)

    def test_strict_owner_actions(self):
        self.task("submit", job=HOST)
        for kind in ("cancel", "revoke", "status"):
            self.task(kind, destination="other", ok=False)
        self.assertEqual(self.task()["state"], "queued")

    def test_withdrawn_source_blocks_delivery(self):
        self.task("decide", request=self.wait_for_notice(), allow=True)
        self.call("forget", key=token(34), target=self.cursor(2), revision=1)
        self.work()
        self.assertEqual(self.task()["state"], "invalidated")
        self.assertEqual(self.sql("SELECT count(*) FROM simulated_notice"), [(0,)])

    def test_removed_binding_does_not_block_cancellation(self):
        self.publish(False)
        origin = self.checkout.parent / "origin.git"
        origin.rename(origin.with_name("moved"))
        self.task(ok=False)
        self.assertEqual(self.task("cancel")["state"], "cancelled")
        self.assertEqual(self.work(), 0)
        self.assertFalse(self.dest.exists())

    def test_branch_change_blocks_local_write(self):
        self.publish()
        self.git("switch", "-q", "-c", "changed")
        self.task("submit", n=2, job=HOST)
        self.work()
        self.assertFalse(self.dest.exists())
        self.assertEqual(self.task()["state"], "interrupted")
        self.assertEqual(self.task(n=2)["state"], "completed")

    def test_fill_and_release_queue(self):
        for i in range(16):
            self.task("submit", n=i, job=HOST)
        self.assertEqual(self.task("submit", n=16, job=HOST)["state"], "capacity")
        self.assertEqual(self.task("submit", n=2, job=HOST)["state"], "queued")
        self.task("cancel", n=3)
        self.assertEqual(self.task("submit", n=16, job=HOST)["state"], "queued")

    def test_reconcile_after_publication_before_worker_receipt(self):
        self.publish(False)
        self.sql("CREATE TRIGGER stop BEFORE INSERT ON assignment_event WHEN new.state='completed' "
                 "BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.command(op="work", ok=False)
        self.assertEqual(self.task()["state"], "running")
        pin = self.dest.stat().st_ino
        self.sql("DROP TRIGGER stop")
        self.assertEqual(self.work(), 1)
        self.assertEqual(self.task()["state"], "completed")
        self.assertEqual(self.dest.stat().st_ino, pin)
        self.assertEqual(self.sql("SELECT count(*) FROM history WHERE kind='change_published'"), [(1,)])

    def test_consumption_and_simulation_rollback_together(self):
        self.task("decide", request=self.wait_for_notice(), allow=True)
        self.sql("CREATE TRIGGER stop BEFORE INSERT ON simulated_notice "
                 "BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.command(op="work", ok=False)
        self.assertEqual(self.task()["state"], "approved")
        self.assertFalse(self.task()["simulated_notice_consumed"])
        self.sql("DROP TRIGGER stop")
        self.assertEqual(self.work(), 1)
        self.assertEqual(self.sql("SELECT count(*) FROM simulated_notice"), [(1,)])


if __name__ == "__main__":
    unittest.main()
