"""Run completed programs through real HTTPS, restart, worker and isolated synthetic SDK."""
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_program_repair import Repair, drain_program


class Revision(Repair):
    def progress(self):
        return self.page()["progress"]

    def queue(self, text, number):
        self.action("note", key=str(number)*32, text=text)
        key = self.progress()["update_target"]
        self.action("revise_program", 409, target="f"*64)
        self.action("revise_program", target=key)
        self.action("revise_program", 409, target=key)
        return key

    def runTest(self):
        case = self.scenario
        self.commit_control("enable")
        text = "Build a command-line tool for JSON integers. Return true for nonnegative values."
        if case == "planned":
            text = "Build a command-line tool to check integers. Return true for positive values."
            _, ref = self.outline(text, 876)
            def catalog(flag, **extra):
                command = [self.projects_binary(), flag, self.project]
                frame = dict(ref, project=self.child, **extra)
                return json.loads(sp.check_output(command, input=json.dumps(frame), cwd=self.root,
                                                  env={}, text=True, timeout=8))
            binding = catalog("--planning-rehearsal")["binding"]
            plan = dict(objective="Check numbers", assumptions=[], questions=["What is the input format?"],
                        tasks=[dict(source=text, action="Check a number.", check="Examples [[0,false]]", after=[])])
            receipt = dict(source="c"*64, simulated=False, verified=False, outcome="answered",
                           input=23, output=59, plan=plan)
            catalog("--import-plan", **{"import":dict(binding=binding,expected_task=receipt["source"],receipt=receipt)})
            def review():
                return self.page()["events"][-1]["planning"]["review"]
            self.action("plan_reply",review=review(),key="d"*32,text="JSON input")
            self.action("save_tasks",review=review())
        else:
            self.outline(text, 876)
        task = self.progress()["utility_task"]
        original = dict(summary="Check numbers.", main="def solve(value): return value >= 0",
                        helper="", examples=[[-1, False], [1, True], [3, True]])
        self.submit(task, original)
        drain_program(self)
        oid = self.progress()["utility_files"]["commit"]
        before = self.action("tested_files", commit=oid)
        local = case in ("local", "changed", "conflict", "same", "chain", "unsupported")
        message = dict(conflict="For 1, return false.", unsupported="Add a network server.", same="For 2, return true.").get(
            case, "For 0, return false." if local else "Also return false for values over ten.")
        key = self.queue(message, 8)
        if case == "changed":
            self.action("note", key="6"*32, text="Never mind.")
        drain_program(self)
        if not local:
            self.assertEqual(self.progress()["update_task"], key)
            prompt = self.action("utility_preview", task=key)["prompt"]
            self.assertIn(message, prompt)
            if case == "planned":
                self.assertIn("return value > 0", prompt)
                self.assertNotIn("Examples [[0", prompt)
            else:
                self.assertIn("return value >= 0", prompt)
            self.assertNotIn("nonnegative", prompt)
            self.rpc(task, False, kind="disclosure")
            answer = dict(main="def solve(value): return 0 <= value <= 10", helper="",
                          summary="Apply maximum.", examples=[[11, False], [10, True], [0, True]])
            if case == "planned":
                answer["main"] = "def solve(value): return 0 < value <= 10"
                answer["examples"][2] = [2, True]
            if case == "regression":
                answer["main"] = "def solve(value): return value <= 10"
            if case == "invalid":
                answer = {}
            if case == "integrated":
                self.exercise(key, prompt, answer, self.page(), utility=True, correction=True)
            elif case in ("unknown","paused"):
                review = self.rpc(key, kind="disclosure")
                self.rpc(key, kind="authorize", serial=review["serial"], simulated=True)
                result = dict(kind="settle", simulated=True, outcome=case)
                self.rpc("9"*64, False, **result)
                self.rpc(key, False, **dict(result, simulated=False))
                self.rpc(key, **result)
                self.rpc(key, False, **result)
            elif case == "stale":
                self.action("note", key="6"*32, text="Never mind.")
                self.action("utility_preview", 409, task=key)
                self.assertNotIn("update_task", self.progress())
            else:
                self.submit(key, answer)
            if case not in ("invalid", "stale","unknown","paused"):
                drain_program(self)
        self.rpc(key, False, kind="disclosure")
        progress = self.progress()
        self.assertEqual(before, self.action("tested_files", commit=oid))
        self.assertEqual(self.git("rev-parse","atomos-"+task).strip(), oid)
        state = dict(conflict="failed", same="unchanged", changed="blocked", regression="failed",
                     invalid="invalid", stale="review", unsupported="blocked", unknown="unknown", paused="paused").get(case, "committed")
        self.assertEqual(progress["update_state"], state)
        new = progress["utility_files"]["commit"]
        if state != "committed":
            self.assertEqual(new, oid)
            self.assertEqual(len(self.git("branch","--list").splitlines()), 1)
            return
        self.assertEqual(progress["prior_files"]["commit"], oid)
        self.assertEqual(self.git("rev-parse",new+"^").strip(),oid)
        self.assertEqual(self.git("rev-parse","atomos-"+key).strip(),new)
        files = self.action("tested_files",commit=new)["files"]
        with tempfile.TemporaryDirectory() as tmp:
            for slot,name in enumerate(files):
                part=self.action("tested_files",commit=new,slot=slot,part=0)
                raw=bytes.fromhex(part["data"])
                self.assertEqual(raw,sp.check_output(["git","cat-file","blob",new+":"+name],cwd=self.checkout))
                path=Path(tmp)/name
                path.parent.mkdir(parents=True,exist_ok=True)
                path.write_bytes(raw)
            tests=json.loads((Path(tmp)/"program/examples.json").read_bytes())
            if case == "planned":
                self.assertEqual(tests[:4], [[0,False]] + original["examples"])
                self.assertIn("program/openspec/specs/application/spec.md",files)
            else:
                self.assertEqual(tests[:3],original["examples"])
            cmd=[sys.executable,"-I","-S","-B","program/run.py"]
            sp.check_output(cmd+["--test"],cwd=tmp,timeout=8)
            for num in (-99,0,1,10,11,42):
                result=json.loads(sp.check_output(cmd,input=str(num).encode(),cwd=tmp,timeout=6))
                self.assertIs(result, num>0 if local else (0<num<=10 if case=="planned" else 0<=num<=10))
        if case == "local":
            self.git("update-ref","-d","refs/heads/atomos-"+key)
            self.action("tested_files",409,commit=new)
            self.assertEqual(before,self.action("tested_files",commit=oid))
        if case == "chain":
            second = self.queue("Also return false for values over ten.", 7)
            drain_program(self)
            self.submit(second,dict(main="def solve(value): return 0 < value <= 10",
                        summary="Set maximum.", helper="", examples=[[11,False],[5,True],[10,True]]))
            drain_program(self)
            current = self.progress()["utility_files"]["commit"]
            self.assertEqual(self.git("rev-parse", current+"^").strip(), new)
            self.assertIn([0,False], json.loads(self.git("show",current+":program/examples.json")))


if __name__ == "__main__":
    if not __debug__ or not sys.flags.isolated or not os.getuid():
        sys.exit("isolated non-root test required")
    os.umask(0o077)
    for scenario in sys.argv[1:] or ("local","assisted","same","changed","conflict","regression",
                                    "invalid","stale","chain","integrated","paused","unknown","unsupported","planned"):
        case = Revision()
        case.scenario = scenario
        case.debug()
        print("PASS",scenario,flush=True)
