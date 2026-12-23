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
        self.stop(self.proc)
        root = self.base/"broker"
        seed = fixture.SEED.replace("'a'.repeat(32)", json.dumps(self.project))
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
                target.write_text(target.read_text().replace("connect=client,",
                    "connect=()=>new net.Socket({fd:"+str(broker.fileno())+"}),"))
                proc = sp.Popen([sys.executable,"-I","-c",suite["web"]["launcher"],str(listener.fileno()),
                                 "browser-session.mjs",str(root/"account"),str(self.root),self.project,
                                 "--workspace","--planning",*(["--server-vault"] if self.saved else [])],cwd=app,env={"HOME":str(app),"PATH":os.environ["PATH"]},
                                pass_fds=(listener.fileno(),broker.fileno()))
                self.addCleanup(self.stop,proc)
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
        self.assertEqual(check(command),"checking")
        review = wait().split()
        self.assertEqual(review[:1],["review"])
        self.assertEqual(review[2:4],["1","19"])
        self.assertEqual(self.page(),page)
        decision = "approve"+review[1]
        self.assertEqual(self.control((self.project+"f"*32+decision).encode()),"unavailable")
        self.assertEqual(check(decision),"opening")
        self.assertEqual(check(decision),"unavailable")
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


if __name__ == "__main__":
    if not __debug__ or not sys.flags.isolated or not os.getuid():
        sys.exit("isolated non-root test required")
    os.umask(0o077)
    Planning().debug()
    server = Planning()
    server.saved = True
    server.debug()
