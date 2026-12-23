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
    suite = runpy.run_path(str(HERE.parent / "test-workspace-work.py"))
    work, token = suite["Work"], suite["token"]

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

            # Feed legacy detours through the catalog, never through a new prompt.
            self.outline("Double the input", 1100)
            self.outline("What are your tasks?", 1101)
            self.assertEqual(poll(), "idle")
            self.assertIn("draft", self.page()["events"][-2]["planning"])
            self.outline("Build a reading tracker", 1102)
            self.outline("I already told you.", 1103)
            self.assertEqual(poll(), "idle")
            self.assertIn("question", self.page()["events"][-2]["planning"])
            extra = "Include overdue totals by month and export a printable summary."
            for index, simulated in enumerate((True, False)):
                base = 1110 + 10*index
                _, first = self.outline(request, base)
                self.action("check",task=token(base+1))
                self.drain()
                self.start()
                self.login()
                self.outline("What are your tasks?", base+2)
                before = control(selection)
                self.assertEqual(json.loads(before["prompt"].splitlines()[-1]), {"request": request})
                _, last = self.outline(extra, base+3)
                self.outline("Assistant, what are you actually doing now?", base+4)
                control(dict(selection,kind="disclosure",task=before["task"]),False)
                old = control(selection)
                self.outline("I already told you.",base+5)
                control(dict(selection,kind="disclosure",task=old["task"]),False)
                current = self.page()
                self.assertEqual(current["resume"],[first["source"],last["source"]])
                scope = control(selection)
                self.assertEqual(self.page(),current)
                self.assertEqual(current["planning_task"],scope["task"])
                self.assertEqual(self.action("plan_preview",task=scope["task"])["prompt"],scope["prompt"])
                self.action("plan_preview",409,task=old["task"])
                self.action("plan_preview",409,self.project,task=scope["task"])
                self.action("authorize",409,task=scope["task"])
                self.assertEqual(json.loads(scope["prompt"].splitlines()[-1]), {"request":request+" "+extra})
                self.assertNotIn("Assistant,",scope["prompt"])
                self.assertEqual(preview(control,self.child,scope["task"]),scope)
                key = dict(project=self.child, task=scope["task"], simulated=simulated)
                claim = dict(key,kind="authorize",serial=scope["serial"])
                self.assertEqual(control(claim),scope)
                control(claim,False)
                self.assertIsNone(control(selection))
                self.assertEqual(control(dict(claim,kind="recheck")),scope)
                reply = dict(objective="Library",assumptions=[],questions=["Which format?"],tasks=[
                    dict(source=request,action="Keep a catalog",check="A loan is recorded",after=[]),
                    dict(source=extra,action="Report",check="Totals are printable",after=[1])])
                result = dict(key,kind="settle",outcome="answered",input=10,output=15,text=json.dumps(reply))
                self.assertEqual(control(result)["state"],"simulated" if simulated else "imported")
                control(result,False)
                self.assertEqual(poll(),"idle")
                plan = self.page()["events"][-3]["planning"]
                self.assertEqual(plan["proposal"],reply)
                if simulated:
                    self.assertNotIn("review",plan)
                else:
                    self.assertEqual(plan["question"],"Which format?")
                    self.action("plan_reply",key=token(base+6),review=plan["review"],text="Plain text")
                    review=self.page()["events"][-1]["planning"]["review"]
                    self.assertEqual(self.action("save_tasks",review=review)["tasks"],2)
                self.command(op="conversation",id=self.child,action=dict(kind="forget",
                    key=token(base+7),target=first["source"],revision=1))
                self.assertEqual(poll(),"idle")
                self.assertNotIn("proposal",self.action("outline",**last))
                self.assertEqual(self.page()["progress"]["saved_tasks"],0)
            self.assertEqual(len(calls),1)
            print("PASS resumed local work, two sources, changed head, single claim, reload, reply and withdrawal")

    with tempfile.TemporaryDirectory() as tmp:
        folder = seed(Path(tmp))
        Planner().debug()


if __name__ == "__main__":
    exercise("Build a library catalog. Let me add books, organize titles by author, "
             "track loans and print a list of overdue books. Save all changes locally.")
