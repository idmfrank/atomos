"""Disposable project schedules. Optional transient user service, no installed unit."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import json
import os
import runpy
import secrets
import subprocess
import sys
import time
import unittest

HERE = Path(__file__).resolve().parent
fx = runpy.run_path(str(HERE / "test-project-execution.py"))
BIN = Path(os.environ["ATOMOS_PROJECTS_BIN"]).resolve(strict=True)
token = fx["token"]


class Schedules(unittest.TestCase):
    command = fx["Execution"].command
    call = fx["Execution"].call
    post = fx["Execution"].post
    cursor = fx["Execution"].cursor
    sql = fx["Execution"].sql
    git = fx["Execution"].git
    save = fx["Execution"].save
    approve = fx["Execution"].approve
    act = fx["Execution"].act
    task = fx["Execution"].task
    publish = fx["Execution"].publish
    work = fx["Execution"].work
    wait_for_notice = fx["Execution"].wait_for_notice

    def setUp(self):
        fx["Execution"].setUp(self)
        self.series(ok=False)
        self.command(op="enable_schedules")
        self.assertEqual(self.series(), {"state": "off"})

    def series(self, kind="status", project=None, ok=True, **data):
        return self.command(ok=ok, op="schedule", id=project or self.project,
                            action=dict(kind=kind, **data))

    def start(self, delay=2, runs=1):
        self.plan = dict(generation=1, first_at=int(time.time())+delay, interval_seconds=60, runs=runs)
        return self.series("set", plan=self.plan)

    def due(self, offset=0):
        time.sleep(max(0, self.plan["first_at"]+offset-time.time()+0.05))

    def test_limits_and_replacement(self):
        initial = self.start(60, runs=24)
        self.assertEqual(self.series("set", plan=self.plan), initial)
        for changes in (dict(interval_seconds=59), dict(interval_seconds=86401),
                        dict(generation=2), dict(runs=25), dict(operation="publish_change"),
                        dict(first_at=0), dict(destination="other")):
            self.series("set", plan=dict(self.plan, **changes), ok=False)
        self.assertEqual(self.work(), 0)
        self.series("cancel", generation=1)
        self.assertEqual(self.series("set", plan=self.plan)["state"], "cancelled")
        for changes in (dict(interval_seconds=59), dict(interval_seconds=86401), dict(runs=0),
                        dict(first_at=0), dict(first_at=int(time.time())+31*86400), dict(runs=25)):
            self.series("set", plan=dict(self.plan, generation=2, **changes), ok=False)
        self.series("set", plan=dict(self.plan, generation=2))
        self.series("cancel", generation=1, ok=False)
        self.series("set", plan=self.plan, ok=False)
        self.assertEqual(self.series(generation=1)["state"], "cancelled")
        self.assertEqual(self.series()["state"], "active")

    def test_competing_workers_and_reconnect(self):
        self.start(runs=2)
        self.due()
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda _: self.work(), range(2)))
        state = self.series()
        self.assertEqual((state["accepted"], state["completed"]), (1, 1))
        self.assertEqual(state["next_at"], self.plan["first_at"]+60)
        item = state["occurrences"][0]
        self.assertEqual(item["local_evidence"], "catalog_checked")
        self.command(op="enable_schedules")
        self.assertEqual(self.series("set", plan=self.plan), state)
        self.assertEqual(self.work(), 0)
        events = [e for e in self.call("page")["events"] if e.get("task")==item["task"]]
        self.assertEqual([e["state"] for e in events], ["queued","running","completed"])
        self.assertTrue(all(e["actor"]=="instance" and e["occurrence"]==1 for e in events))
        self.command(op="assignment",id=self.project,task=item["task"],
                     action=dict(kind="submit",job=fx["HOST"]),ok=False)
        self.series("cancel", generation=1)
        self.assertEqual(self.series()["completed"], 1)

    def test_same_plan_in_two_projects(self):
        other = self.command(op="create", key=token(70), name="Other")["id"]
        self.start(3)
        self.series("set", project=other, plan=self.plan)
        self.due()
        self.work()
        a, b = self.series(), self.series(project=other)
        self.assertEqual(a["state"], "completed")
        self.assertEqual(b["state"], "completed")
        self.assertNotEqual(a["occurrences"][0]["task"], b["occurrences"][0]["task"])

    def test_clock_regression_stops_and_does_not_revive(self):
        self.start(60)
        self.sql("UPDATE project_schedule SET observed=observed+600")
        self.work()
        self.assertEqual(self.series()["reason"], "clock_rollback")
        self.assertEqual(self.series()["accepted"], 0)
        self.assertEqual(self.work(), 0)

    def test_queue_capacity_preserves_waits(self):
        for i in range(16):
            self.task("submit", n=i, job=fx["HOST"])
        self.start()
        self.due()
        self.work()
        self.assertEqual(self.series()["reason"], "capacity")
        self.assertEqual(self.series()["accepted"], 0)
        self.assertEqual(self.sql("SELECT count(*) FROM assignment WHERE state='completed'"), [(16,)])

    def test_late_wakeup_records_missed_window_without_burst(self):
        self.start(runs=3)
        self.due(30)
        self.assertEqual(self.work(), 1)
        self.assertEqual(self.work(), 0)
        self.assertEqual(self.series()["reason"], "missed_window")
        self.assertEqual(self.series()["occurrences"], [])

    def test_changed_binding_blocks_work(self):
        self.start()
        origin = self.checkout.parent / "origin.git"
        moved = origin.with_name("moved")
        origin.rename(moved)
        self.due()
        self.work()
        moved.rename(origin)
        self.assertEqual(self.series()["reason"], "authority_changed")
        self.assertEqual(self.work(), 0)

    def fail_at(self, phase):
        self.start()
        self.sql("CREATE TRIGGER stop BEFORE INSERT ON assignment_event "
                 f"WHEN new.state='{phase}' BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.due()
        self.command(op="work", ok=False)
        self.sql("DROP TRIGGER stop")

    def test_admission_rollback_is_atomic(self):
        self.fail_at("queued")
        self.assertEqual(self.series()["accepted"], 0)
        self.assertEqual(self.sql("SELECT count(*) FROM assignment"), [(0,)])
        self.work()
        self.assertEqual(self.series()["state"], "completed")
        self.assertEqual(self.series()["accepted"], 1)

    def test_cancel_queued_task_with_series(self):
        self.fail_at("running")
        self.assertEqual(self.series()["occurrences"][0]["state"], "queued")
        self.series("cancel", generation=1)
        self.assertEqual(self.work(), 0)
        self.assertEqual(self.series()["occurrences"][0]["state"], "cancelled")
        self.assertEqual(self.series()["state"], "cancelled")

    def test_revoke_occurrence_stops_series(self):
        self.fail_at("running")
        k = self.series()["occurrences"][0]["task"]
        self.command(op="assignment",id=self.project,task=k,action=dict(kind="revoke"))
        self.assertEqual(self.work(), 0)
        self.assertEqual(self.series()["reason"], "revoked")

    def test_restart_after_possible_dispatch(self):
        self.fail_at("completed")
        self.assertEqual(self.series()["occurrences"][0]["state"], "running")
        self.work()
        self.assertEqual(self.series()["reason"], "interrupted")
        self.assertEqual(self.series()["completed"], 0)
        self.assertEqual(self.sql("SELECT count(*) FROM assignment_event WHERE state='running'"), [(1,)])
        self.assertEqual(self.work(), 0)

    def test_replay_upgrade_preserves_schedule(self):
        saved = self.start(60)
        self.command(op="enable_replay")
        self.command(op="enable_changes")
        self.command(op="enable_execution")
        self.assertEqual(self.series(), saved)
        self.series("cancel", generation=1)

    def test_wait_does_not_block_scheduled_work(self):
        request = self.wait_for_notice()
        self.start()
        self.due()
        self.work()
        self.assertEqual(self.series()["state"], "completed")
        self.assertEqual(self.task()["request"], request)
        self.assertFalse(self.task()["simulated_notice_consumed"])

    def two_windows(self):
        """Opt-in real-time recurrence check with no simulated host clock."""
        self.start(4, runs=2)
        with subprocess.Popen([BIN, "--supervise"], cwd=self.root, start_new_session=True,
                              stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL) as proc:
            try:
                self.due(3)
                first = self.series()
                self.assertEqual(first["completed"], 1)
                self.assertEqual(first["state"], "active")
                self.due(63)
                self.assertIsNone(proc.poll())
                final = self.series()
                self.assertEqual(final["state"], "completed")
                self.assertEqual(final["occurrences"][0], first["occurrences"][0])
                self.assertEqual([o["position"] for o in final["occurrences"]], [1, 2])
                self.assertEqual(len({o["task"] for o in final["occurrences"]}), 2)
                self.assertTrue(all(o["local_evidence"]=="catalog_checked" for o in final["occurrences"]))
                self.assertIsNone(final["next_at"])
            finally:
                if proc.poll() is None:
                    proc.terminate()
                    try:
                        proc.wait(timeout=6)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        raise
        self.assertEqual(proc.returncode, 0)
        self.assertEqual(self.work(), 0)

    def supervised(self):
        """Opt-in transient service rehearsal. Never address an installed unit."""
        unit = "atomos-schedule-test-" + secrets.token_hex(12) + ".service"

        def prop(name):
            r = subprocess.run(["systemctl","--user","show",unit,"-p",name,"--value"],
                               timeout=5, capture_output=True, text=True)
            return r.stdout.strip()

        def wait(predicate, seconds=8):
            deadline = time.monotonic()+seconds
            while time.monotonic()<deadline:
                if predicate():
                    return
                time.sleep(0.1)
            self.fail("transient supervisor timeout")

        def stop():
            subprocess.run(["systemctl","--user","stop",unit], timeout=8, capture_output=True)
            wait(lambda: prop("LoadState")=="not-found")

        self.start(6)
        subprocess.run(["systemd-run","--user","--quiet","--collect","--unit",unit,
                        "--working-directory",self.root,"--service-type=exec",
                        "-p","Restart=on-failure","-p","RestartSec=200ms",
                        "-p","StartLimitIntervalSec=90","-p","StartLimitBurst=3",
                        "-p","RuntimeMaxSec=40","-p","TimeoutStopSec=5",
                        "-p","NoNewPrivileges=yes","-p","UMask=0077","-p","LimitCORE=0",
                        "-p","RestrictAddressFamilies=AF_UNIX","-p","StandardOutput=null",
                        "-p","StandardError=null","/usr/bin/env","-i","PATH=/usr/bin:/bin",
                        BIN,"--supervise"], check=True, timeout=10)
        self.addCleanup(stop)

        def crash(restarts):
            pid = prop("MainPID")
            self.assertGreater(int(pid), 0)
            subprocess.run(["systemctl","--user","kill","--kill-whom=main","--signal=KILL",unit],
                           check=True, timeout=5)
            wait(lambda: prop("MainPID") not in ("", "0", pid))
            self.assertEqual(int(prop("NRestarts")), restarts)

        crash(1)
        # No project client is running. Read the durable result before reconnect.
        wait(lambda: self.sql("SELECT state FROM project_schedule")==[("completed",)], 16)
        self.assertEqual(self.sql("SELECT count(*) FROM assignment"), [(1,)])
        crash(2)
        time.sleep(1.5)
        self.assertEqual(prop("ActiveState"), "active")
        result = self.series()
        self.assertEqual(result["completed"], 1)
        self.assertEqual(result["occurrences"][0]["local_evidence"], "catalog_checked")
        self.assertEqual(self.series("set", plan=self.plan), result)
        self.assertEqual(self.sql("SELECT count(*) FROM assignment_event WHERE state='running'"), [(1,)])


if __name__ == "__main__":
    if sys.argv[1:] in (["--supervised"], ["--two-windows"]):
        suite = unittest.TestSuite([Schedules(sys.argv[1][2:].replace("-", "_"))])
        sys.exit(0 if unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful() else 1)
    unittest.main()
