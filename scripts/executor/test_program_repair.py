"""Offline repair using disposable projects, a real worker and synthetic responses."""
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_browser_utility import Planning, drain_program


class Repair(Planning):
    saved = True
    scenario = "boundary"

    def rpc(self, task, ok=True, **fields):
        command = [self.projects_binary(), "--utility-control", self.project]
        frame = dict(task=task, project=self.child, **fields)
        reply = sp.run(command, input=json.dumps(frame), cwd=self.root, env={},
                       capture_output=True, text=True, timeout=8)
        self.assertEqual(reply.returncode == 0, ok, reply.stderr)
        if ok:
            return json.loads(reply.stdout)

    def submit(self, task, proposal, correction=False):
        scope = self.rpc(task, kind="disclosure")
        preview = self.action("utility_preview", task=task)
        self.assertEqual(scope["prompt"], preview["prompt"])
        if correction:
            self.assertIn("Previous generated source", scope["prompt"])
            self.assertIn("Failed input and expected output", scope["prompt"])
        if self.scenario == "integrated":
            self.exercise(task, scope["prompt"], proposal, self.page(),
                          utility=True, correction=correction)
            return
        auth = dict(serial=scope["serial"], simulated=True)
        self.rpc(task, False, kind="authorize", **dict(auth, serial=auth["serial"]+1))
        self.rpc(task, kind="authorize", **auth)
        self.rpc(task, False, kind="authorize", **auth)
        self.assertEqual(self.rpc(task, kind="recheck", **auth), scope)
        settle = dict(kind="settle", simulated=True, outcome="answered",
                      text=json.dumps(proposal), input=18, output=45)
        if correction and self.scenario == "superseded":
            self.action("note",key="9"*32,text="A new requirement")
            self.rpc(task,False,kind="recheck",**auth)
            self.rpc(task,False,**settle)
            settle = dict(kind="settle", simulated=True, outcome="unknown")
            self.rpc("f"*64,False,**settle)
        if correction and self.scenario in ("unknown", "paused"):
            settle = dict(kind="settle", simulated=True, outcome=self.scenario)
        self.rpc(task, **settle)
        self.rpc(task, False, **settle)

    def runTest(self):
        case = self.scenario
        self.commit_control("enable")
        self.outline("Build a command-line tool for JSON integers. Return true for positive values and false otherwise.", 876)
        task = self.page()["progress"]["utility_task"]
        original = dict(summary="Detect positive values.", main="def solve(value): return value >= 0",
                        helper="", examples=[[-1, False], [0, False], [3, True]])
        if case == "helper":
            original.update(main="import helper\ndef solve(value): return helper.check(value)",
                            helper="def check(x): return x >= 0")
        elif case == "ambiguous":
            original["main"] = "def solve(value): return value >= 0 and value >= 0"
        elif case == "unavailable":
            original["main"] = "def solve(value): return 1 // value > 0"
        elif case != "boundary":
            original["main"] = "def solve(value): return False"
        self.submit(task, original)
        drain_program(self)
        self.rpc(task, False, kind="disclosure")
        progress = self.page()["progress"]
        if case not in ("boundary", "helper"):
            self.assertEqual(progress["utility_state"], "failed")
            self.assertFalse(self.git("branch", "--list").strip())
            self.assertNotIn("utility_files", progress)
            if case in ("unavailable","ambiguous"):
                self.assertNotIn("repair_task", progress)
                return
            key = progress["repair_task"]
            self.assertNotEqual(task,key)
            self.action("utility_preview",409,task=task)
            if case == "changed":
                self.action("note",key="8"*32,text="Different request")
                self.rpc(key,False,kind="disclosure")
                self.assertNotIn("repair_task",self.page()["progress"])
                return
            correction = dict(main="def solve(value): return value > 0", helper="",
                              summary="Use a strict boundary.", examples=[[9, True], [-2, False], [2, True]])
            if case == "regression":
                correction["main"] = "def solve(value): return value >= 0"
            if case == "rewrite":
                correction["examples"][0] = [0, True]
            if case == "invalid":
                correction = {}
            self.submit(key, correction, True)
            if case in ("integrated", "correct", "regression", "rewrite"):
                drain_program(self)
            self.rpc(key, False, kind="disclosure")
            progress = self.page()["progress"]
            if case not in ("integrated", "correct"):
                self.assertEqual(progress["utility_state"],dict(regression="failed",rewrite="blocked",superseded="unknown").get(case,case))
                self.assertNotIn("repair_task",progress)
                self.assertNotIn("utility_files",progress)
                self.assertFalse(self.git("branch","--list").strip())
                return
        self.assertEqual(progress["utility_state"],"committed")
        self.assertNotIn("repair_task",progress)
        self.assertNotIn("utility_task",progress)
        oid = progress["utility_files"]["commit"]
        self.assertEqual(self.git("rev-parse","atomos-"+task).strip(),oid)
        self.assertEqual(len(self.git("branch","--list").splitlines()),1)
        files = self.action("tested_files",commit=oid)["files"]
        with tempfile.TemporaryDirectory() as tmp:
            for slot,name in enumerate(files):
                part=self.action("tested_files",commit=oid,slot=slot,part=0)
                raw=bytes.fromhex(part["data"])
                self.assertEqual(raw,sp.check_output(["git","cat-file","blob",oid+":"+name],cwd=self.checkout))
                path=Path(tmp)/name
                path.parent.mkdir(parents=True,exist_ok=True)
                path.write_bytes(raw)
            tests=json.loads((Path(tmp)/"program/examples.json").read_bytes())
            self.assertEqual(tests[:3],original["examples"])
            self.assertEqual(len(tests),3 if case in ("boundary","helper") else 6)
            cmd=[sys.executable,"-I","-S","-B","program/run.py"]
            sp.check_output(cmd+["--test"],cwd=tmp,timeout=8)
            for num in (-99,0,1,42):
                self.assertIs(json.loads(sp.check_output(cmd,input=str(num).encode(),cwd=tmp,timeout=6)),num>0)


if __name__ == "__main__":
    if not __debug__ or not sys.flags.isolated or not os.getuid():
        sys.exit("isolated non-root test required")
    os.umask(0o077)
    for scenario in ("boundary","helper","ambiguous","unavailable","correct","regression",
                     "rewrite","invalid","unknown","paused","changed","superseded","integrated"):
        case = Repair()
        case.scenario = scenario
        case.debug()
        print("PASS",scenario,flush=True)
