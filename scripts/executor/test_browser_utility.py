"""No outside provider. Exercise the saved plan, account boundary and actual background worker."""
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile

sys.path.insert(0,str(Path(__file__).resolve().parent))
from test_browser_planning import Planning


def drain_program(self):
    # Worker starts after the HTTPS service has exited.
    self.stop(self.proc)
    worker=sp.Popen([self.projects_binary(),"--workspace-worker",self.project],cwd=self.root,env={})
    try:
        import time
        for _ in range(60):
            self.assertIsNone(worker.poll())
            data=sp.check_output([self.projects_binary(),"--workspace",self.project],cwd=self.root,env={},
                input=json.dumps(dict(kind="conversation",project=self.child,action=dict(kind="page"))),text=True,timeout=8)
            if not json.loads(data)["commit_pending"]:
                break
            time.sleep(.15)
        else:
            self.fail("did not finish")
    finally:
        worker.terminate()
        worker.wait(timeout=8)
    self.start()
    self.login()


class Utility(Planning):
    saved = True
    scenario = "success"

    def runTest(self):
        request = "Build a command-line tool to compress repeated characters into runs. Return each character and its count in order."
        check = 'Examples [["abba",[["a",1],["b",2],["a",1]]]]'
        if self.scenario == "invalid":
            check = "Examples [[1,2],[1,3]]"
        if self.scenario == "unsupported":
            request = "Build a browser app for indexing library records. Let me find entries by keyword."
        plan = dict(objective="Compress runs", assumptions=[], questions=["What is the input format?"],
                    tasks=[dict(source=request, action="Count consecutive characters.", check=check, after=[])])
        receipt = dict(source="c"*64, simulated=False, verified=False, outcome="answered",
                       input=23, output=59, plan=plan)
        self.commit_control("enable")
        _,ref=self.outline(request,970)
        def catalog(flag, **extra):
            return json.loads(sp.check_output([self.projects_binary(),flag,self.project],
                cwd=self.root,env={},input=json.dumps(dict(ref,project=self.child,**extra)),text=True,timeout=8))
        binding=catalog("--planning-rehearsal")["binding"]
        catalog("--import-plan",**{"import":dict(binding=binding,expected_task=receipt["source"],receipt=receipt)})
        def review():
            return self.page()["events"][-1]["planning"]["review"]
        self.action("plan_reply",review=review(),key="d"*32,text="JSON input")
        self.action("save_tasks",review=review())
        page=self.page()
        if self.scenario in ("invalid","unsupported"):
            self.assertNotIn("utility_task",page["progress"])
            return
        task=page["progress"]["utility_task"]
        self.action("utility_preview",409,self.project,task=task)
        self.action("utility_preview",409,task=task,main="untrusted")
        self.action("utility_preview",409,task="e"*64)
        self.action("plan_preview",409,task=task)
        prompt=self.action("utility_preview",task=task)["prompt"]
        self.assertEqual(json.loads(prompt.splitlines()[-1]),{"request":request+"\nQuestion: What is the input format?\nDecision: JSON input"})
        self.assertNotIn("abba",prompt)
        code = """def solve(value):
    runs = []
    for c in value:
        if runs and runs[-1][0] == c:
            runs[-1][1] += 1
        else:
            runs.append([c, 1])
    return runs
"""
        if self.scenario == "local":
            code = code.replace("== c:", "!= c:")
        correct = code
        if self.scenario in ("wrong","overlap"):
            code = "def solve(value): return [[c,value.count(c)] for c in sorted(set(value))]"
        proposal=dict(main=code,helper="",summary="Count adjacent runs.",
                      examples=[["",[]],["a",[["a",1]]],["aab",[["a",2],["b",1]]]])
        if self.scenario == "conflict":
            proposal["examples"].append(["abba", []])
        if self.scenario == "forbidden":
            proposal["main"] = "import socket\ndef solve(value): return value"
        selection=dict(task=task,project=self.child)

        def rpc(frame,ok=True):
            r=sp.run([self.projects_binary(),"--utility-control",self.project],cwd=self.root,
                     input=json.dumps(dict(selection,**frame)),text=True,capture_output=True,timeout=8)
            self.assertEqual(r.returncode==0,ok,r.stderr)
            return json.loads(r.stdout) if ok else None

        if self.scenario == "success":
            self.exercise(task,prompt,proposal,page,utility=True)
        else:
            scope=rpc(dict(kind="disclosure"))
            rpc(dict(kind="authorize",serial=scope["serial"],simulated=True))
            settled=dict(kind="settle",outcome="answered",simulated=True,
                         text=json.dumps(proposal),input=10,output=20)
            self.assertEqual(rpc(settled)["state"],"checking")
            rpc(settled,False)
            if self.scenario=="stale":
                self.action("note",key="8"*32,text="A different request")
        drain_program(self)
        current=self.page()
        self.assertNotIn("utility_task",current["progress"])
        rpc(dict(kind="disclosure"),False)
        if self.scenario in ("wrong","overlap"):
            repair = current["progress"]["repair_task"]
            private = self.action("utility_preview",task=repair)["prompt"]
            self.assertNotIn("abba",private)
            self.assertIn("A private check failed",private)
            self.assertIn("JSON input",private)
        else:
            self.assertNotIn("repair_task",current["progress"])
        if self.scenario == "overlap":
            selection["task"] = repair
            scope = rpc(dict(kind="disclosure"))
            rpc(dict(kind="authorize",serial=scope["serial"],simulated=True))
            # A new generated example can happen to match a private check.
            # Reconstruct exactly the tested examples in the same order.
            proposal["main"] = correct
            proposal["examples"][2] = ["abba",[["a",1],["b",2],["a",1]]]
            self.assertEqual(rpc(dict(settled,text=json.dumps(proposal)))["state"],"checking")
            drain_program(self)
            current = self.page()
            self.assertNotIn("repair_task",current["progress"])
        if self.scenario not in ("success","local","overlap"):
            self.assertEqual(current["progress"]["last_build"],"blocked" if self.scenario=="stale" else "failed")
            self.assertNotIn("utility_files",current["progress"])
            self.assertEqual(self.git("branch","--list").strip(),"")
            return
        self.assertEqual(current["progress"]["last_build"],"committed", current["events"][-1])
        self.assertEqual(self.git("branch","--list").strip(),"atomos-"+task)
        steps = [t for t in self.action("task_queue",offset=0)["items"] if t["kind"]=="step"]
        self.assertEqual([t["state"] for t in steps],["examples_passed"])
        commit=current["progress"]["utility_files"]["commit"]
        self.assertEqual(self.git("rev-parse","atomos-"+task).strip(),commit)
        self.action("tested_files",409,self.project,commit=commit)
        self.action("tested_files",409,commit="0"*40)
        self.action("open_preview",409,commit=commit,part=0)
        names=self.action("tested_files",commit=commit)["files"]
        self.assertIn("README.md",names)
        self.assertIn("program/main.py",names)
        self.assertIn("program/openspec/specs/task-1/spec.md",names)
        with tempfile.TemporaryDirectory() as tmp:
            for slot,name in enumerate(names):
                item=self.action("tested_files",commit=commit,slot=slot,part=0)
                raw=bytes.fromhex(item["data"])
                self.assertEqual(raw,sp.check_output(["git","cat-file","blob",commit+":"+name],cwd=self.checkout))
                path=Path(tmp)/name
                path.parent.mkdir(parents=True,exist_ok=True)
                path.write_bytes(raw)
            cmd=[sys.executable,"-I","-S","-B","program/run.py"]
            self.assertIn(b"5 examples passed" if self.scenario == "overlap" else b"4 examples passed",sp.check_output(cmd+["--test"],cwd=tmp,timeout=8))
            for value,want in [("xaax",[["x",1],["a",2],["x",1]]),("333",[["3",3]])]:
                self.assertEqual(json.loads(sp.check_output(cmd,input=json.dumps(value).encode(),cwd=tmp,timeout=6)),want)
        self.git("update-ref","-d","refs/heads/atomos-"+task)
        self.action("tested_files",409,commit=commit)



class Direct(Planning):
    """One unresolved owner message, no proposal or prewritten task list."""

    def runTest(self):
        self.commit_control("enable")
        request = ("Build a command-line tool that reads a JSON list of signed integers. "
                   "Return the largest fall from one reading to the next, or zero if none fall.")
        self.outline(request, 876)
        page = self.page()
        task = page["progress"]["utility_task"]
        self.assertNotEqual(task, page["planning_task"])
        prompt = self.action("utility_preview", task=task)["prompt"]
        self.assertEqual(json.loads(prompt.splitlines()[-1]), {"request":request})
        frame = dict(task=task, project=self.child)

        def rpc(**fields):
            return json.loads(sp.check_output([self.projects_binary(),"--utility-control",self.project],
                cwd=self.root, env={}, input=json.dumps(dict(frame,**fields)),text=True, timeout=8))

        self.action("plan_preview", 409, task=task)
        self.action("utility_preview", 409, task=page["planning_task"])
        scope = rpc(kind="disclosure")
        self.assertEqual(scope["prompt"],prompt)
        for flag in ("--conversation-control","--planner-control","--writing-control"):
            other = sp.run([self.projects_binary(),flag,self.project],cwd=self.root,env={},
                           input=json.dumps(dict(frame,kind="disclosure")),text=True,capture_output=True,timeout=8)
            self.assertNotEqual(other.returncode,0)
        rpc(kind="authorize",serial=scope["serial"],simulated=True)
        self.assertEqual(rpc(kind="recheck",serial=scope["serial"],simulated=True),scope)
        code = "import helper\ndef solve(value): return max([0]+[helper.drop(a,b) for a,b in zip(value,value[1:])])"
        proposal = dict(summary="Measure the largest fall.",main=code,helper="def drop(a,b): return a-b",
                        examples=[[[],0],[[0,1],0],[[1,-3,5],4]])
        result = rpc(kind="settle",outcome="answered",simulated=True,
                     text=json.dumps(proposal),input=32,output=53)
        self.assertEqual(result["state"], "checking")
        self.assertTrue(self.page()["commit_pending"])
        drain_program(self)
        current = self.page()
        self.assertEqual(current["progress"]["utility_state"],"committed")
        self.assertNotIn("utility_task",current["progress"])
        commit = current["progress"]["utility_files"]["commit"]
        self.assertEqual(self.git("rev-parse","atomos-"+task).strip(),commit)
        names = self.action("tested_files",commit=commit)["files"]
        with tempfile.TemporaryDirectory() as tmp:
            for name in names:
                path = Path(tmp)/name
                path.parent.mkdir(exist_ok=True,parents=True)
                path.write_bytes(sp.check_output(["git","cat-file","blob",commit+":"+name],cwd=self.checkout))
            actual = sp.check_output([sys.executable,"-I","-S","-B","program/run.py"],
                                     input=b"[2,-6,3,2,1,-10]",cwd=tmp,timeout=6)
            self.assertEqual(json.loads(actual),11)

if __name__=="__main__":
    if not __debug__ or not sys.flags.isolated or not os.getuid():
        sys.exit("isolated non-root test required")
    os.umask(0o077)
    Direct().debug()
    print("PASS one message, two modules, independent input",flush=True)
    for scenario in ("success","wrong","stale","forbidden","invalid","unsupported","local","conflict","overlap"):
        test=Utility()
        test.scenario=scenario
        test.debug()
        print("PASS",scenario,flush=True)
