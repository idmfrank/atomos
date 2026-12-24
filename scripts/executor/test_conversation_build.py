"""Start with an owner message. Keep the service and account disposable."""
import json
import os
from pathlib import Path
import runpy
import subprocess as sp
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from test_project_task import pair, seed
from project_task import preview
from owner_service import implement

Work = runpy.run_path(str(HERE.parent / "test-workspace-work.py"))["Work"]


def exercise(outcome):
    class App(Work):
        def runTest(self):
            self.commit_control("enable")

            def rpc(flag, frame, ok=True):
                p = sp.run([self.projects_binary(), flag, self.project], cwd=self.root,
                           input=json.dumps(frame), capture_output=True, env={}, text=True, timeout=16)
                self.assertEqual(p.returncode == 0, ok, (flag, frame.get("kind"), p.stderr))
                return json.loads(p.stdout) if ok else None

            def control(frame, ok=True):
                return rpc("--conversation-control", frame, ok)

            def next_job():
                return control(dict(kind="next", project=self.child))

            self.assertIsNone(next_job())
            if outcome == "local":
                for letter, request in (("f", "Goal: Organize a collection"), ("a", "Double the input")):
                    self.action("note", key=letter*32, text=request)
                    self.assertEqual(implement(control, self.child, lambda _: self.fail("sent"),
                                               lambda _: self.fail("built")), "idle")
                return
            request = "Build a tool that reads a list of numbers and returns the distinct numbers in increasing order."
            if outcome == "saved":
                _, ref = self.outline(request, 970)
                frame = dict(ref, project=self.child)
                binding = rpc("--planning-rehearsal", frame)["binding"]
                plan = dict(objective="Unique values", assumptions=[], questions=["Which format?"],
                            tasks=[dict(source=request, action="Sort values",
                                        check="No repeated numbers", after=[])])
                receipt = dict(source="c"*64, simulated=False, verified=False, outcome="answered",
                               input=24, output=63, plan=plan)
                frame["import"] = dict(binding=binding, expected_task=receipt["source"], receipt=receipt)
                rpc("--import-plan", frame)
                self.assertIsNone(next_job())
                review = self.page()["events"][-1]["planning"]["review"]
                self.action("plan_reply", review=review, key="d"*32, text="JSON")
                self.assertIsNone(next_job())
                review = self.page()["events"][-1]["planning"]["review"]
                self.action("save_tasks", review=review)
                request += "\nQuestion: Which format?\nDecision: JSON"
            else:
                self.action("note", key="c"*32, text=request)
            scope = next_job()
            self.assertIsNotNone(scope)
            key = dict(project=self.child, task=scope["task"])
            self.assertEqual(preview(control, **key), scope)
            self.assertEqual(json.loads(scope["prompt"].splitlines()[-1]), {"request": request})
            control(dict(kind="disclosure", **dict(key, project=self.project)), False)
            control(dict(kind="authorize", **key, simulated=True, serial=scope["serial"]+1), False)
            rpc("--check-conversation", key, False)
            self.stop(self.proc)
            invoked = []

            def invoke(current):
                self.assertEqual(current, scope)
                invoked.append(True)
                if outcome in ("sdk","saved"):
                    with tempfile.TemporaryDirectory() as tmp:
                        return pair(seed(Path(tmp)), Path(os.environ["ATOMOS_CODEX_TEST"]).resolve(),
                                    control, scope, lambda terms: terms["prior_calls"] == 19)
                bound = dict(key, simulated=True, serial=current["serial"])
                control(dict(kind="authorize", **bound))
                self.assertIsNone(next_job())
                self.assertEqual(control(dict(kind="recheck", **bound)), current)
                args = dict(kind="settle", **key, simulated=True, outcome=outcome)
                if outcome not in ("paused", "unknown"):
                    candidate = dict(summary="Distinct numbers", main="def solve(value): return []",
                                     helper="", examples=[[[1],[1]],[[],[]],[[2],[2]]])
                    if outcome == "invalid":
                        candidate["files"] = ["unexpected"]
                    if outcome == "blocked":
                        candidate["main"] = "import socket\nsocket.socket()"
                    args.update(outcome="answered", text=json.dumps(candidate), input=21, output=45)
                result = control(args)
                control(args, False)
                return result["state"]

            def check(selection):
                self.assertEqual(selection, key)
                rpc("--check-conversation", dict(key, passed=3), False)
                return rpc("--check-conversation", selection)

            result = implement(control, self.child, invoke, check)
            self.assertEqual(invoked, [True])
            self.assertEqual(implement(control, self.child, invoke, check), "idle")
            self.assertEqual(invoked, [True])
            rpc("--check-conversation", key, False)
            self.start()
            self.login()
            if outcome not in ("sdk","saved"):
                if outcome in ("failed", "blocked"):
                    self.assertEqual(result["state"], "failed")
                else:
                    self.assertEqual(result, outcome)
                self.assertFalse(self.git("branch", "--list"))
                return
            self.assertEqual(result["state"], "committed")
            self.assertTrue(result["simulated"])
            self.assertEqual(result["passed"], 3)
            branch = "atomos-" + scope["task"]
            self.assertEqual(result["oid"], self.git("rev-parse", branch))
            self.assertFalse((self.checkout/"program").exists())
            self.assertEqual(self.git("rev-list", "--count", "--all"), "1")
            self.assertIn("program/run.py", self.git("show", branch+":README.md"))
            self.assertIn(request.replace("\n", "\n    "), self.git("show", branch+":program/openspec/specs/task-1/spec.md"))
            self.assertTrue(any("Independent acceptance pending" in e.get("text","")
                                for e in self.page()["events"] if e.get("text")))
            with tempfile.TemporaryDirectory() as tmp:
                for name in ("main.py", "helper.py", "run.py", "examples.json"):
                    path = Path(tmp)/name
                    path.write_bytes(sp.check_output(["git", "show", branch+":program/"+name],
                                                    cwd=self.checkout))
                spec = Path(tmp)/"openspec/specs/task-1/spec.md"
                spec.parent.mkdir(parents=True)
                spec.write_bytes(sp.check_output(["git","show",branch+":program/openspec/specs/task-1/spec.md"],cwd=self.checkout))
                sp.run(["openspec","validate","--all","--strict","--no-interactive"],cwd=tmp,check=True,timeout=12)
                cmd = ["/usr/bin/python3", "-I", "-S", "-B", "run.py"]
                self.assertIn(b"3 examples passed", sp.check_output(cmd+["--test"], cwd=tmp, timeout=10))
                self.assertEqual(json.loads(sp.check_output(cmd, input=b"[4,-7,4,3]", cwd=tmp,
                                                           timeout=10)), [-7,3,4])
    App().debug()
    print("PASS conversation application", outcome, flush=True)


if __name__ == "__main__":
    for case in sys.argv[1:] or ("local","failed","blocked","invalid","paused","unknown","sdk","saved"):
        exercise(case)
