"""Disposable app assignment through the workspace and the isolated Codex fixture."""
import json
import os
from pathlib import Path
import runpy
import subprocess as sp
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from test_project_task import pair, seed
from project_task import preview
import owner_service


def exercise(plan, answers, folder, verify, failure=None, *, writing=False):
    work = runpy.run_path(str(HERE.parent / "test-workspace-work.py"))["Work"]
    request = " ".join(t["source"] for t in plan["tasks"])
    receipt = dict(source="c"*64, simulated=False, verified=False, outcome="answered",
                   input=23, output=59, plan=plan)

    class Design(work):
        def runTest(self):
            args = self.prepare_app(request, receipt, answers)
            local = self.action("build_tasks", **args)
            if writing:
                self.assertTrue(local["documents"])
                self.assertEqual(local["state"], "preview")
                self.assertIsNone(self.commit_control("next"))
            else:
                self.assertEqual(local["state"], "unsupported")
            review = self.action("design_tasks", **args)
            if writing:
                self.assertEqual(review, local)
            self.assertEqual(review["steps"], [t["action"] for t in plan["tasks"]])
            self.assertEqual(review["authorized_requests"], 0)
            self.action("design_tasks", 409, self.project, **args)
            self.action("design_tasks", 409, **args, target="wrong")
            self.action("design_tasks", 409, **args, target=review["target"], files=[])
            assigned = self.action("design_tasks", **args, target=review["target"])
            self.assertEqual(assigned, self.action("design_tasks", **args, target=review["target"]))
            self.assertEqual(assigned["state"], "waiting")
            key = dict(project=self.child, task=assigned["task"])
            self.assertEqual(key, self.commit_control("next"))
            self.commit_control("disclosure", False, project=self.project, task=key["task"])

            def control(frame):
                return self.commit_control(**frame)

            scope = preview(control, **key)
            self.assertEqual(self.commit_control("next_design", project=self.child), scope)
            payload = json.loads(scope["prompt"].splitlines()[-1])
            expected = dict(decisions=[list(p) for p in zip(plan["questions"], answers)])
            if writing:
                expected["tasks"] = [[t["action"], t["check"], t["after"]] for t in plan["tasks"]]
            else:
                expected["requirements"] = [[t["source"], t["after"]] for t in plan["tasks"]]
            self.assertEqual(payload, expected)
            if failure is None:
                binary = Path(os.environ["ATOMOS_CODEX_TEST"]).resolve(strict=True)
                def launch(release, account, *, selection, maintenance, fixture):
                    self.assertTrue(fixture)
                    self.assertEqual(selection, (control, self.child, key["task"]))
                    return pair(folder, binary, control, scope, lambda terms: terms["prior_calls"] == 19)

                with patch.object(owner_service.project_task, "catalog_channel", return_value=control), \
                        patch.object(owner_service, "supervise", side_effect=launch) as turns:
                    def run():
                        return owner_service.design_once(folder, None, project=self.child,
                                                         fixture=True, catalog_binding=())

                    self.assertEqual(run(), "candidate")
                    self.assertEqual(run(), "idle")
                    turns.assert_called_once()
            else:
                self.commit_control("authorize", **key, serial=scope["serial"], simulated=True)
                self.commit_control("settle", **key, simulated=True, outcome="answered",
                                    text=failure, input=30, output=12)
            self.commit_control("disclosure", False, **key)
            self.assertIsNone(self.commit_control("next"))
            self.commit_drain()  # Stops HTTPS before the worker runs.
            state = self.action("design_tasks", **args)["state"]
            if failure is not None:
                self.assertIn(state, ("failed", "blocked"))
                self.assertEqual(self.git("branch", "--list"), "")
                return
            self.assertEqual(state, "committed", self.page()["events"][-1].get("text"))
            self.assertEqual(self.git("rev-list", "--count", "--all"), "1")
            prefix = "brief" if writing else "app"
            self.assertFalse((self.checkout/prefix).exists())
            self.assertFalse(self.page()["commit_pending"])
            branch = review["branch"]
            events = [e for e in self.page()["events"] if e.get("task") == key["task"]]
            self.assertEqual(sum(e["actor"] == "codex" for e in events), 1)
            self.assertFalse(any(e["actor"] == "codex_live" for e in events))
            app = self.base / "generated"
            app.mkdir()
            guide = self.git("show", branch+":README.md")
            self.assertIn("OpenSpec", guide)
            for i in range(1,len(plan["tasks"])+1):
                self.assertIn(f"{prefix}/openspec/specs/task-{i}/spec.md",guide)
            for name in self.git("ls-tree", "-r", "--name-only", branch).splitlines():
                if name == "README.md":
                    continue
                self.assertTrue(name.startswith(prefix+"/") and ".." not in name)
                file = app/name[len(prefix)+1:]
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_text(self.git("show", branch+":"+name))
            self.assertEqual(len(list(app.glob("openspec/specs/*/spec.md"))), len(plan["tasks"]))
            if writing:
                self.assertEqual(len(list(app.rglob("*.md"))), 2 * len(plan["tasks"]))
                for i, task in enumerate(plan["tasks"], 1):
                    spec = (app/f"openspec/specs/task-{i}/spec.md").read_text()
                    self.assertIn(task["check"], spec)
                    self.assertIn(f"Prerequisites {task['after']}", spec)
                    self.assertTrue((app/f"task-{i}.md").is_file())
                self.assertEqual(self.action("design_tasks", **args)["state"], "committed")
                self.assertIsNone(self.commit_control("next"))
            else:
                sp.run(["/usr/bin/node", "tests.js"], cwd=app, check=True, timeout=8)
            sp.run([str(HERE.parents[1] / "tools/openspec/bin/openspec"),
                    "validate", "--all", "--strict", "--no-interactive"],
                   cwd=app, check=True, timeout=40)
            verify(app)

    Design().debug()


if __name__ == "__main__":
    if not __debug__ or not sys.flags.isolated or not os.getuid():
        sys.exit("isolated non-root test required")
    os.umask(0o077)
    plan = dict(objective="Inventory", assumptions=[], questions=["Where to save?"], tasks=[
        dict(source="Build an inventory to record boxes with labels and weights.",
             action="Enter boxes", check="Accept weight", after=[]),
        dict(source="Calculate the total weight, save the inventory and print an ordered list.",
             action="Report weights", check="Check total and printout", after=[1])])
    with tempfile.TemporaryDirectory() as tmp:
        exercise(plan, ["Locally"], seed(Path(tmp)), lambda app: None)
    exercise(plan, ["Locally"], None, None, '{"command":"run"}')
    exercise(plan, ["Locally"], None, None, json.dumps(dict(
        title="Totals", item="row", fields=[], columns=[["Value", "number"]],
        outputs=[["Sum", "number", ["sum0"], ""]], print=[0], totals=[0],
        tests=[[[], [[3]], [4]], [[], [[1]], [1]]])))
    print("PASS isolated design, local commit, invalid schema and failed examples")

    writing = dict(objective="Prepare product notes", assumptions=[],
                   questions=["Which platform?"], tasks=[
        dict(source="Prepare a guide to organizing reports.", action="Write a guide to sorting.",
             check="Explain the default sort order.", after=[]),
        dict(source="Describe the keyboard controls and include examples.", action="Define the controls for sorting.",
             check="Map each input to its behavior.", after=[1])])

    def check_notes(folder):
        assert "most recent" in (folder/"task-1.md").read_text()
        assert "| Sort | S |" in (folder/"task-2.md").read_text()

    with tempfile.TemporaryDirectory() as tmp:
        exercise(writing, ["Desktop"], seed(Path(tmp)), check_notes, writing=True)
    exercise(writing, ["Desktop"], None, None, '{"sections":[]}', writing=True)
    print("PASS one writing turn, closed browser, specifications, incomplete draft blocked")
