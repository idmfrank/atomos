"""Offline planner dispatch through the browser catalog, App Server and simulated SDK."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from test_project_task import pair, seed
import owner_service
from project_task import dispatch_plan, preview


def exercise(request):
    if not __debug__ or not sys.flags.isolated or not os.getuid():
        sys.exit("isolated non-root test required")
    os.umask(0o077)
    binary = Path(os.environ["ATOMOS_CODEX_TEST"]).resolve(strict=True)
    work = runpy.run_path(str(HERE.parent / "test-workspace-work.py"))["Work"]

    class Planner(work):
        def runTest(self):
            def control(frame, ok=True):
                proc = subprocess.run([self.projects_binary(), "--planner-control", self.project],
                                      cwd=self.root, env={}, text=True, capture_output=True,
                                      timeout=10, input=json.dumps(frame))
                self.assertEqual(proc.returncode == 0, ok, (frame["kind"], proc.stderr))
                return json.loads(proc.stdout) if ok else None

            self.commit_control("enable")
            calls = []

            def invoke(scope):
                calls.append(scope)
                self.assertEqual(scope["serial"], 0)
                self.assertEqual(json.loads(scope["prompt"].splitlines()[-1]), {"request": request})
                self.assertNotIn("Double the input", scope["prompt"])
                self.assertNotIn(self.child, scope["prompt"])
                return pair(folder, binary, control, scope, lambda r: r["prior_calls"] == 19)

            def poll():
                return dispatch_plan(control, self.child, invoke)

            self.assertEqual(poll(), "idle")
            self.outline("Double the input", 941)
            self.assertEqual(poll(), "idle")
            self.assertFalse(calls)
            self.action("next", 409)
            self.outline("Build a reading tracker", 940)
            self.assertEqual(poll(), "idle")
            result, _ = self.outline(request, 942)
            self.assertEqual(result["state"], "needs_planner")
            print("PASS local bypass, browser denial and automatic selection", flush=True)
            # Substitute only the site launcher and ownership checks. Exercise the
            # real watcher, catalog, isolated App Server and simulated broker.
            def supervise(release, account, *, selection, fixture, maintenance):
                self.assertTrue(fixture)
                channel, project, task = selection
                return invoke(preview(channel, project, task))

            with patch.object(owner_service.project_task, "catalog_channel", return_value=control), \
                    patch.object(owner_service, "supervise", side_effect=supervise) as launch:
                self.assertEqual(owner_service.watch_planning(
                    folder, None, catalog_binding=(), project=self.child, fixture=True), "simulated")
                launch.assert_called_once()
            self.assertEqual(self.page()["events"][-1]["planning"]["state"], "simulated")
            self.assertEqual(poll(), "idle")
            self.assertEqual(len(calls), 1)
            print("PASS one isolated Codex turn, simulated receipt, reload and no replay", flush=True)
            selection = dict(kind="next", project=self.child)
            self.outline(request, 943)
            stale = control(selection)
            self.outline(request, 944)
            control(dict(selection, kind="disclosure", task=stale["task"]), False)
            for n, state in enumerate(("unknown", "paused", "invalid", "imported")):
                if n:
                    self.outline(request, 944+n)
                scope = control(selection)
                key = dict(project=self.child, task=scope["task"], simulated=False)
                claim = dict(key, kind="authorize", serial=scope["serial"])
                control(dict(claim, serial=999), False)
                self.assertEqual(control(claim), scope)
                control(claim, False)
                self.assertEqual(poll(), "idle")
                control(dict(claim, kind="recheck", simulated=True), False)
                finish = dict(key, kind="settle", outcome=state)
                if state in ("invalid", "imported"):
                    reply = dict(objective="A proposal", assumptions=[], questions=["Which format?"],
                                 tasks=[dict(source=request, action="Review", check="Check", after=[])])
                    finish.update(outcome="answered", input=10, output=15,
                                  text=json.dumps(reply) if state == "imported" else "{}")
                self.assertEqual(control(finish)["state"], state)
                control(finish, False)
                self.assertEqual(poll(), "idle")
                self.assertFalse(self.page()["commit_pending"])
                self.assertEqual(self.git("branch", "--list"), "")
            self.assertEqual(len(calls), 1)
            print("PASS stale selection, claim recovery, pause, invalid reply and private proposal")

    with tempfile.TemporaryDirectory() as tmp:
        folder = seed(Path(tmp))
        Planner().debug()


if __name__ == "__main__":
    exercise("Build a library catalog. Let me add books, organize titles by author, "
             "track loans and print a list of overdue books. Save all changes locally.")
