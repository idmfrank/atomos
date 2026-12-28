"""Disposable HTTPS to isolated Codex and fake SDK through the real session controller."""
import json
import os
from pathlib import Path
import runpy
import shutil
import socket
import subprocess as sp
import sys
import time
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import test_project_task as fixture

suite = runpy.run_path(str(HERE.parent / "test-workspace-work.py"))


class Planning(suite["Work"]):
    saved = False

    def runTest(self):
        self.commit_control("enable")
        first = "Build a library catalog. Let me add books, group titles by author and track loans."
        second = "Include overdue totals by month and export a printable summary."
        self.outline(first, 940)
        self.outline("What are your tasks?", 941)
        self.outline(second, 942)
        self.outline("What is running?", 943)
        page = self.page()
        task = page["planning_task"]
        prompt = self.action("plan_preview", task=task)["prompt"]
        self.assertEqual(json.loads(prompt.splitlines()[-1]), {"request": first+" "+second})
        self.assertIn('id="plan-dialog"', self.http("/")[1])
        answer = dict(objective="Reading", assumptions=[], questions=["Which format?"],
                      tasks=[dict(source=first, action="Organize", check="Book saved", after=[]),
                             dict(source=second, action="Print", check="Totals printed", after=[1])])
        self.exercise(task, prompt, answer, page)

    def exercise(self, task, prompt, answer, page, writing=False, utility=False, correction=False, delegation=None):
        self.stop(self.proc)
        root = self.base/"broker"
        seed = fixture.SEED.replace("'a'.repeat(32)", json.dumps(self.project))
        if correction:
            # Reuse the disposable ledger, including the original settled call.
            previous = root
            root = self.base/"correction"
            app = fixture.stage(root).parent.parent/"auth"
            modules = app/"node_modules"
            pinned = modules.resolve(strict=True)
            modules.unlink()
            shutil.copytree(pinned, modules)
            (previous/"account").rename(root/"account")
        else:
            with patch.object(fixture, "SEED", seed):
                app = fixture.seed(root).parent/"auth"
        shutil.copy(self.projects_binary(), app/"atomos-projects")
        wire = root/"crates/atomos-provider/fixtures/qualification.sse"
        (app/"qualification.sse").write_bytes(wire.read_bytes().rstrip()+b"\n\n")
        transport = app/"session-transport.fixture.mjs"
        transport.write_text(transport.read_text().replace(
            "  if(++writes", "  expected="+json.dumps([dict(role="user",content=prompt)])+
            "; answer="+json.dumps(json.dumps(answer))+";\n  if(++writes"))
        target = app/"browser-session.mjs"
        target.write_text("import './session-transport.fixture.mjs';\n"+target.read_text())
        if self.saved:
            # Simulate only the privileged provisioning in this disposable copy.
            # Exercise the real credential read, HTTPS, worker and approval.
            credential = root/"atomos-vault"
            credential.write_bytes(b"disposable sdk policy passphrase")
            credential.chmod(0o400)
            source = target.read_text()
            start = source.index("  const dir=process.env.CREDENTIALS_DIRECTORY;")
            end = source.index("  const fd=fs.openSync", start)
            source = source[:start]+"  const dir="+json.dumps(str(root))+";\n"+source[end:]
            target.write_text(source.replace("privateEntry(fields[7])", "true"))
        with socket.socket(socket.AF_UNIX) as listener:
            address = self.root/"workspace.sock"
            if delegation:
                address = delegation/"atomos-delegate.sock"
                # Model cold socket activation. The caller must receive a durable
                # reservation even if the account service starts after five seconds.
                startup = "server.listen({fd:3});"
                assert startup in target.read_text()
                target.write_text(target.read_text().replace(startup, "setTimeout(()=>server.listen({fd:3}),6000);", 1)
                    .replace("'/run/atomos-delegate.sock'", json.dumps(str(address)))
                    .replace("'/run/credentials/atomos-delegate.service/delegation-policy'", json.dumps(str(delegation/"policy"))))
            listener.bind(str(address))
            address.chmod(0o600)
            listener.listen(4)
            # Only the disposable copy can use an inherited peer. The account
            # service cannot open any sockets, even if the fixture regresses.
            broker, client = socket.socketpair()
            with broker, client:
                client.sendall(f"isolated {os.getuid()+1} 1\n".encode())
                peer = sp.Popen([sys.executable,"-I","-B",str(HERE/"test_project_task.py"),
                                 "client",os.environ["ATOMOS_CODEX_TEST"]],stdin=client,stdout=client)
                self.addCleanup(self.stop, peer)
                target = app/"browser-planner.mjs"
                if delegation:
                    bridge = root/"catalog-bridge"
                    bridge.write_text("import os,sys\n"
                                      "assert sys.flags.isolated and sys.argv[1]=='--utility-control'\n"
                                      f"program={str(app/'atomos-projects')!r}\n"
                                      "os.execv(program,[program,*sys.argv[1:]])\n")
                    bridge.chmod(0o400)
                    target.write_text(target.read_text().replace(
                        "'/run/credentials/atomos-delegate.service/catalog-bridge'", json.dumps(str(bridge))))
                target.write_text(target.read_text().replace("connect=client,",
                    "connect=()=>new net.Socket({fd:"+str(broker.fileno())+"}),"))
                proc = sp.Popen([sys.executable,"-I","-c",suite["web"]["launcher"],str(listener.fileno()),
                                 "browser-session.mjs",str(root/"account"),str(self.root),self.project,
                                 *(["--delegated"] if delegation else ["--workspace","--planning"]+
                                   (["--server-vault"] if self.saved else []))],cwd=app,env={"HOME":str(app),"PATH":os.environ["PATH"]},
                                pass_fds=(listener.fileno(),broker.fileno()))
                self.addCleanup(self.stop,proc)
        if delegation:
            return proc,peer
        self.start()
        self.login()
        prefix = (self.child+"f"*32).encode()
        check = lambda command: self.control(prefix+command.encode())
        def wait():
            for _ in range(180):
                self.assertIsNone(proc.poll())
                value = check("status")
                if value not in ("checking","opening"):
                    return value
                time.sleep(1)
            self.fail("review timed out")
        self.assertEqual(check("vault"), "saved" if self.saved else "unavailable")
        command = "saved plan "+task+"\n" if self.saved else "plan "+task+"\ndisposable sdk policy passphrase"
        if writing:
            command = command.replace("plan ", "text ")
        if utility:
            command = command.replace("plan ", "code ")
        self.assertEqual(check(command),"checking")
        review = wait().split()
        self.assertEqual(review[:1],["review"])
        self.assertEqual(review[2:4],["1","20" if correction else "19"])
        self.assertEqual(self.page(),page)
        decision = "approve"+review[1]
        self.assertEqual(self.control((self.project+"f"*32+decision).encode()),"unavailable")
        self.assertEqual(check(decision),"opening")
        self.assertEqual(check(decision),"unavailable")
        if utility:
            self.assertEqual(wait(),"candidate")
            self.assertEqual(peer.wait(timeout=10),0)
            self.action("utility_preview",409,task=task)
            self.assertTrue(self.page()["commit_pending"])
            self.stop(proc)
            address.unlink()
            return
        if writing:
            self.assertEqual(wait(), "candidate")
            self.assertEqual(peer.wait(timeout=10), 0)
            self.action("document_preview", 409, task=task)
            self.commit_drain()
            self.assertEqual(self.page()["progress"]["last_build"], "committed")
            self.assertNotIn("writing_task", self.page()["progress"])
            self.assertEqual(self.git("branch", "--list").strip(), "atomos-"+task)
            return
        self.assertEqual(wait(),"imported")
        self.assertEqual(peer.wait(timeout=10),0)
        current = self.page()
        self.assertNotIn("planning_task",current)
        self.assertEqual(current["events"][-2]["planning"]["question"],"Which format?")
        self.assertEqual(current["progress"]["saved_tasks"],0)
        self.assertFalse(current["commit_pending"])
        self.assertEqual(self.action("task_queue",offset=0)["items"],[])
        self.action("plan_preview",409,task=task)
        print("PASS browser review, isolated Codex, simulated SDK, saved question, no replay or assignment")


class Writing(Planning):
    saved = True

    def runTest(self):
        request = "Please prepare instructions on how to use the report list and explain the default sort order."
        plan = dict(objective="Report guide", assumptions=[], questions=["Which format?"],
                    tasks=[dict(source=request, action="Write a report guide.",
                                check="Explain the default sort order.", after=[])])
        answer = dict(sections=[dict(task=1, title="Report order", inputs=[],
                                    body="Open the list to see the latest reports first. Click Date to reverse the order.")])
        self.documents(plan, ["Plain text"], answer)
        self.checked_preview()

    def checked_preview(self):
        import hashlib
        sha = lambda raw: hashlib.sha256(raw).hexdigest()
        branch = self.git("branch", "--list").strip()
        step = self.action("task_queue", offset=0)["items"][0]
        self.assertEqual(step["state"], "planned")
        document = sp.check_output(["/usr/bin/git", "cat-file", "blob", branch+":brief/task-1.md"],
                                   cwd=self.checkout)
        html = "<!doctype html><title>Report</title>" + " " * 32768
        suite = "require('node:assert').ok(require('node:fs').readFileSync('index.html','utf8').includes('<title>Report</title>'))"
        row = dict(ordinal=1, document=sha(document), passed=1)
        frame = dict(project=self.child, source=int(step["plan"]), task=branch[7:],
                     commit=self.git("rev-parse",branch).strip(), html=html, suite=suite,
                     tested_html=sha(html.encode()), tested_suite=sha(suite.encode()), checks=[row])

        def submit(ok=False, **changes):
            result = sp.run([self.projects_binary(),"--checked-preview",self.project],
                            input=json.dumps(dict(frame,**changes)), cwd=self.root,
                            text=True, capture_output=True, timeout=12)
            self.assertEqual(result.returncode == 0, ok)
            if ok:
                return json.loads(result.stdout)

        for bad in [dict(checks=[]),dict(checks=[row,row]),dict(checks=[dict(row,passed=0)]),
                    dict(checks=[dict(row,ordinal=2)]),dict(checks=[dict(row,document="f"*64)]),
                    dict(html="changed"),dict(suite="changed"),dict(project=self.project),
                    dict(commit="a"*40),dict(path="other"),dict(html="x"*65537,tested_html=sha(b"x"*65537))]:
            submit(**bad)
        self.assertEqual(self.git("branch","--list").strip(),branch)
        self.assertEqual(self.action("task_queue",offset=0)["items"][0]["state"],"planned")
        receipt = submit(True)
        current = self.page()
        self.assertEqual(receipt, submit(True))
        submit(checks=[dict(row,passed=2)])
        self.assertEqual(self.page()["events"],current["events"])
        self.assertEqual(current["progress"]["checked_tasks"],1)
        self.assertEqual(self.action("task_queue",offset=0)["items"][0]["state"],"checked")
        self.assertEqual(self.git("rev-parse",branch).strip(),frame["commit"])
        self.assertEqual(sp.check_output(["/usr/bin/git","cat-file","blob",receipt["commit"]+":index.html"],
                                         cwd=self.checkout),html.encode())
        self.assertFalse((self.checkout/"index.html").exists())
        print("PASS offline check scope, exact bytes, task status, replay and original branch")

        oid=receipt["commit"]
        self.assertEqual(current["progress"]["preview"],dict(commit=oid,decision=None))
        read=lambda part:self.action("open_preview",commit=oid,part=part)
        first,second=read(0),read(1)
        self.assertEqual(bytes.fromhex(first["data"]+second["data"]),html.encode())
        self.assertEqual(first["digest"],frame["tested_html"])
        self.assertIsNone(first["review"])
        self.assertEqual(first["tests"][0]["passed"],1)
        names=self.action("tested_files",commit=oid)["files"]
        self.assertIn("tests.cjs",names)
        self.assertNotIn("preview.png",names)
        for part,expected in enumerate((first,second)):
            chunk=self.action("tested_files",commit=oid,slot=names.index("index.html"),part=part)
            self.assertEqual(chunk["data"],expected["data"])
            self.assertEqual(chunk["digest"],expected["digest"])
        for bad in [dict(part=2),dict(commit=frame["commit"]),dict(path="tests.cjs")]:
            self.action("open_preview",409,**dict(dict(part=0,commit=oid),**bad))
        self.action("open_preview",409,self.project,part=0,commit=oid)
        args=dict(commit=oid,decision="changes",note="Make the report easier to read.")
        for bad in [dict(note=" "),dict(note="x"*513),dict(commit="b"*40),dict(decision="publish")]:
            self.action("review_preview",409,**dict(args,**bad))
        ref="refs/heads/"+receipt["branch"]
        # Match the worker's ref-only writes. Creating a reflog also
        # invalidates an unborn base and would mask the branch check.
        self.git("-c","core.logAllRefUpdates=false","update-ref",ref,frame["commit"],oid)
        self.action("open_preview",409,commit=oid,part=0)
        self.action("review_preview",409,**args)
        self.git("-c","core.logAllRefUpdates=false","update-ref",ref,oid,frame["commit"])
        self.assertEqual(read(0)["digest"],first["digest"])
        self.assertEqual(self.page()["events"],current["events"])
        self.action("review_preview",**args)
        self.stop(self.proc)
        self.start()
        self.login()
        saved=self.page()
        self.assertEqual(saved["progress"]["preview"]["decision"],"changes")
        self.assertEqual(saved["events"][-1]["actor"],"owner")
        self.assertIn(args["note"],saved["events"][-1]["text"])
        self.action("review_preview",**args)
        self.action("review_preview",409,**dict(args,decision="accepted"))
        self.assertEqual(read(0)["review"],["changes",args["note"]])
        self.assertEqual(self.page()["events"],saved["events"])
        self.assertEqual(self.action("task_queue",offset=0)["items"][0]["state"],"checked")
        print("PASS exact private preview, branch drift, scoped durable feedback and replay")
        print("PASS browser writing review, saved credential, single draft and local commit")

    def documents(self, plan, answers, answer):
        request = " ".join(t["source"] for t in plan["tasks"])
        receipt = dict(source="c"*64, simulated=False, verified=False, outcome="answered",
                       input=23, output=59, plan=plan)
        args = self.prepare_app(request, receipt, answers)
        preview = self.action("build_tasks", **args)
        self.assertTrue(preview["documents"])
        task = self.action("design_tasks", **args, target=preview["target"])["task"]
        page = self.page()
        self.assertEqual(page["progress"]["writing_task"], task)
        self.action("plan_preview", 409, task=task)
        self.action("document_preview", 409, self.project, task=task)
        prompt = self.action("document_preview", task=task)["prompt"]
        self.assertTrue(prompt.startswith("Write the requested documents."))
        for frame in [dict(kind="next"),dict(kind="enable"),dict(kind="stop"),
                      dict(kind="authorize",serial=0,simulated=True),
                      dict(kind="disclosure",project=self.project,task=task)]:
            msg = dict(project=self.child,task=task)
            msg.update(frame)
            if frame["kind"] in ("next","enable"):
                msg = frame
            result = sp.run([self.projects_binary(),"--writing-control",self.project],cwd=self.root,
                            input=json.dumps(msg),text=True,capture_output=True,timeout=5)
            self.assertNotEqual(result.returncode,0)
        self.exercise(task, prompt, answer, page, True)


if __name__ == "__main__":
    if not __debug__ or not sys.flags.isolated or not os.getuid():
        sys.exit("isolated non-root test required")
    os.umask(0o077)
    Planning().debug()
    server = Planning()
    server.saved = True
    server.debug()
    Writing().debug()
