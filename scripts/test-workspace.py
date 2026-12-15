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


if __name__ == "__main__":
    unittest.main()
