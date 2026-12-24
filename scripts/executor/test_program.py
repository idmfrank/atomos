"""Exercise the offline program worker on synthetic plans and simulated source."""
import json
from pathlib import Path
import runpy
import sys
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from offline_program import run

Work = runpy.run_path(str(HERE.parent / "test-workspace-work.py"))["Work"]


def exercise(tasks, candidates, final, *, stale=False):
    request = " ".join(t["source"] for t in tasks)
    plan = dict(objective="Build a local utility", assumptions=[],
                questions=["Which format?"], tasks=tasks)
    receipt = dict(source="c"*64, simulated=False, verified=False, outcome="answered",
                   input=24, output=63, plan=plan)

    class Program(Work):
        def runTest(self):
            args = self.prepare_app(request, receipt, ["Structured data"])

            def control(ok=True, **extra):
                p = subprocess.run([self.projects_binary(), "--program-control", self.project],
                                   cwd=self.root, env={}, text=True, timeout=10, capture_output=True,
                                   input=json.dumps(dict(dict(project=self.child, **args), **extra)))
                self.assertEqual(p.returncode == 0, ok, p.stderr)
                return json.loads(p.stdout) if ok else None

            control(False, project=self.project)
            control(False, saved="0"*64)
            if not candidates:
                control(False)
                self.assertEqual(self.git("branch", "--list"), "")
                return
            view = control()
            self.assertEqual(view["state"], "preview")
            self.assertEqual(view["authorized_requests"], 0)
            self.assertIn("Structured data", view["prompt"])
            self.assertTrue(view["simulated"])
            self.assertIsNone(self.commit_control("next"))
            control(False, simulation=dict(target=view["target"], code=dict(
                main="def solve(value): return 0", helper="", path="elsewhere")))
            control(False, simulation=dict(target=view["target"], code=dict(main="x"*3401, helper="")))
            if stale:
                (self.checkout/"program").mkdir()
                control(False, simulation=dict(target=view["target"], code=candidates[0]))
                self.assertEqual(self.git("branch", "--list"), "")
                return
            attempts = []

            def fixture(state):
                if attempts:
                    self.assertEqual(state, "repair")
                    self.assertIn("First failing task", control()["prompt"])
                    self.assertEqual(self.git("branch", "--list"), "")
                else:
                    self.assertEqual(state, "preview")
                code = candidates[len(attempts)]
                control(False, simulation=dict(target="stale", code=code))
                attempts.append(dict(target=control()["target"], code=code))
                return code

            def wait():
                self.assertEqual(control()["attempt"], len(attempts))
                control(False, simulation=attempts[-1])
                self.action("design_tasks", 409, **args)
                self.commit_drain()  # stop HTTP, run the real worker, reopen
                control(False, simulation=attempts[-1])

            view = run(control, wait, fixture)
            self.assertEqual(len(attempts), len(candidates))
            self.assertEqual(view["attempt"], len(attempts))
            self.assertEqual(view, run(control, wait, lambda _: self.fail("duplicate turn")))
            code = candidates[-1]
            self.assertEqual(view["state"], final, self.page()["events"][-1].get("text"))
            self.assertNotIn("target", view)
            self.assertEqual(view, control())
            self.assertIsNone(self.commit_control("next"))
            self.assertFalse((self.checkout/"program").exists())
            if final != "committed":
                self.assertEqual(self.git("branch", "--list"), "")
                return
            branch = view["branch"]
            self.assertEqual(self.git("rev-list", "--count", "--all"), "1")
            self.assertEqual(self.git("rev-parse", branch), view["oid"])
            self.assertEqual(self.git("show", branch+":program/main.py"), code["main"].strip())
            self.assertEqual(self.git("show", branch+":program/helper.py"), code["helper"].strip())
            checks = json.loads(self.git("show", branch+":program/examples.json"))
            self.assertEqual(checks, [json.loads(t["check"][9:]) for t in tasks])
            guide = self.git("show", branch+":README.md")
            with tempfile.TemporaryDirectory() as tmp:
                for i, task in enumerate(tasks, 1):
                    path = f"openspec/specs/task-{i}/spec.md"
                    self.assertIn("program/"+path, guide)
                    spec = self.git("show", branch+":program/"+path)
                    self.assertIn(task["check"], spec)
                    dest = Path(tmp)/path
                    dest.parent.mkdir(parents=True)
                    dest.write_text(spec)
                subprocess.run([str(HERE.parents[1]/"tools/openspec/bin/openspec"),
                                "validate", "--all", "--strict", "--no-interactive"],
                               cwd=tmp, check=True, timeout=40)
            self.commit_drain()
            self.assertEqual(view, control())
            self.assertEqual(self.git("rev-list", "--count", "--all"), "1")

    Program().debug()


if __name__ == "__main__":
    routing = [
        dict(source="Group parcel labels by destination.", action="Group parcels",
             check='Examples [[[["N",2],["W",1]],{"N":[2],"W":[1]}],[[],{}]]', after=[]),
        dict(source="Sort the labels within each group.", action="Sort labels",
             check='Examples [[[["N",9],["N",4]],{"N":[4,9]}]]', after=[1])]
    first = dict(main="import helper\ndef solve(value):\n    return helper.group(value)",
                 helper="def group(rows):\n    d = {}\n    for k,v in rows: d.setdefault(k,[]).append(v)\n    return d")
    fixed = dict(first, helper=first["helper"].replace("return d", "return {k:sorted(v) for k,v in d.items()}"))
    exercise(routing, [first, fixed], "committed")
    exercise(routing, [first, first], "failed")
    exercise(routing, [fixed], None, stale=True)
    exercise([dict(routing[0], check="Check with a real user"), routing[1]], [], None)
    exercise([dict(routing[0], check="Examples [[1,2],[1,3]]"), routing[1]], [], None)
    print("PASS saved plan, independent failure, one repair, local commit, recovery, stale and ambiguous inputs")
    gaps = [dict(source="Build a tool to find the longest gap between consecutive readings and handle empty lists.",
                 action="Measure gaps", after=[], check="Examples [[[1,3,7],4],[[1],0],[[],0]]")]
    exercise(gaps, [dict(main="def solve(value):\n    return max((b-a for a,b in zip(value,value[1:])),default=0)", helper="")], "committed")
    exercise(gaps, [dict(main="import socket\nsocket.socket()", helper="")], "blocked")
    print("PASS independent second utility and blocked guest")
