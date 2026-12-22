"""Offline end to end. Disposable encrypted account and project, no external sockets."""
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess as sp
import sys
import tempfile
from contextlib import ExitStack

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from owner_guard import enter
from test_qualification import stage, no_network
from project_task import exchange, preview
from service_role import dispatch

SEED = """
import { fixture, pass, answer } from './session-fixture.mjs';
import { chatGrant, codexOnce } from './chat-grant.mjs';
const dir = process.argv[1], anchor = 'a'.repeat(32);
const approval = await fixture(dir);
const rpc = a => a.kind === 'inspect' ? { phase: 'closed', approval, serial: 0 }
  : { phase: 'ready', grant: a.grant };
await chatGrant({ dir, pass, project: anchor, rpc, limit: 1,
  operation: { includedOnly: true, stopped: () => false, confirm: r => r.grant } });
await codexOnce({ dir, pass, anchor, operation: {
  includedOnly:true, allowAuth:true, idle:()=>true, prepare:s=>s.profile,
  confirm:r=>r.decision, send:()=>({...answer,answer:{text:'5'}}) } });
"""


def seed(root):
    directory = stage(root).parent
    shutil.copyfile(HERE / "owner-pipe.mjs", directory / "owner-pipe.mjs")
    modules = directory.parent / "auth/node_modules"
    pinned = modules.resolve(strict=True)
    modules.unlink()
    shutil.copytree(pinned, modules)
    sp.run(["/usr/bin/node", "--input-type=module", "-e", SEED, root / "account"],
           cwd=directory.parent / "auth", check=True, preexec_fn=no_network,
           env={"PATH": "/usr/bin:/bin", "HOME": str(root)}, timeout=200)
    shutil.copyfile(HERE / "project-task.test.mjs", directory / "project-task.test.mjs")
    return directory


def pair(folder, binary, control, scope, approve):
    secret = bytearray(b"disposable sdk policy passphrase")
    with ExitStack() as stack:
        def child(role, path):
            proc = sp.Popen(["/usr/bin/python3", "-I", "-B", __file__, role, path],
                            stdin=sp.PIPE, stdout=sp.PIPE)
            stack.enter_context(proc)
            stack.callback(proc.kill)
            return proc

        broker = child("fixture", folder)
        assert broker.stdout.readline() == ("confined %d\n" % os.getuid()).encode()
        peer = child("client", binary)
        result = exchange(broker, peer, secret, lambda: True, approve, control, scope, simulated=True)
        assert not any(secret)
        return result


def terminal_recovery(folder):
    """Use a local terminal with the disposable missing-reply fixture."""
    import pty
    import re
    import select
    import time

    script = """
import assert from 'node:assert/strict';
import {pass} from './session-fixture.mjs';
import {reviewTaskRecovery} from './task-recovery.mjs';
import {taskRecovery} from './chat-grant.mjs';
const account={dir:process.argv[1],pass,anchor:'a'.repeat(32)};
const scope={project:'c'.repeat(32),task:'d'.repeat(64),serial:0,
             prompt:'Plan only. Create a local expense tracker.'};
const result=await reviewTaskRecovery(account,scope,()=>true);
assert.equal(result.recovery,'acknowledged');
assert.equal(result.authorized_requests,0);
assert.equal(result.outcome,'unknown');
assert.equal(result.retained_units,1050000);
assert.deepEqual(await taskRecovery(account,scope),result);
"""
    root = folder.parents[1]
    master, slave = pty.openpty()
    with ExitStack() as stack:
        stack.callback(os.close, master)
        stack.callback(os.close, slave)
        child = stack.enter_context(sp.Popen(
            ["/usr/bin/node", "--input-type=module", "-e", script, root / "missing"],
            cwd=folder.parent / "auth", preexec_fn=no_network, env={"HOME": str(root), "PATH": "/usr/bin:/bin"},
            stdout=sp.DEVNULL, stderr=slave, stdin=slave))
        stack.callback(child.kill)
        limit = time.monotonic() + 240
        output = b""
        while b"Enter cancels." not in output:
            if child.poll() is not None or len(output) > 4096 or time.monotonic() > limit:
                raise RuntimeError("missing disposable review")
            if select.select([master], [], [], 1)[0]:
                output += os.read(master, 4096)
        assert b"Zero requests authorized" in output and b"1050000" in output
        assert b"expense tracker" not in output and b"disposable sdk" not in output
        challenge, = re.findall(rb"ACKNOWLEDGE [a-f0-9]{16}", output)
        os.write(master, challenge + b"\n")
        assert child.wait(timeout=180) == 0
    print("PASS offline terminal acknowledgment of a legacy planning receipt", flush=True)


def integration(binary, folder):
    work = runpy.run_path(str(HERE.parent / "test-workspace-work.py"))["Work"]

    class ProjectTask(work):
        def runTest(self):
            square, score = self.publish_rules(self.square, self.score)
            self.commit_control("enable")
            local = self.commit_queue(score)
            task = self.commit_queue(square)
            self.commit_drain()
            key = dict(project=self.child, task=task)
            self.commit_control("disclosure", False, project=self.child, task=local)
            self.commit_control("disclosure", False, project=self.project, task=task)
            self.commit_control("authorize", False, **key, simulated=True, serial=87)

            def control(frame):
                return self.commit_control(**frame)

            scope = preview(control, **key)
            self.assertEqual(scope["serial"], 0)
            self.assertIn("square the input", scope["prompt"])
            journal = folder.parents[1] / "account/qualification-session.json"
            original = journal.read_bytes()
            self.assertEqual(pair(folder, binary, control, scope, lambda _: False), "declined")
            self.assertEqual(journal.read_bytes(), original)
            self.assertEqual(preview(control, **key), scope)
            self.assertEqual(pair(folder, binary, control, scope,
                                  lambda r: r["prior_calls"] == 19), "candidate")
            self.assertNotEqual(journal.read_bytes(), original)
            self.commit_control("disclosure", False, **key)
            self.commit_control("settle", False, **key, simulated=True, outcome="unknown")
            self.commit_drain()
            job = self.action("commit_plan", change=square)
            self.assertEqual(job["state"], "committed")
            self.assertEqual(self.git("rev-parse", "atomos-"+task).strip(), job["commit"])
            events = [e for e in self.page()["events"] if e.get("task") == task]
            self.assertEqual(sum(e["actor"] == "codex" for e in events), 1)
            self.assertTrue(any("3 tests passed" in e["text"] for e in events))
            self.assertTrue(any("output tokens" in e["text"] for e in events))
            self.assertFalse(any(e["actor"] == "codex_live" for e in events))

    ProjectTask().debug()


if __name__ == "__main__":
    if not __debug__ or not sys.flags.isolated or not os.getuid():
        sys.exit("isolated non-root test required")
    os.umask(0o077)
    path = Path(sys.argv[-1]).resolve(strict=True)
    if sys.argv[1] == "fixture":
        enter(path, path.parents[1] / "account", "a" * 32, "project-test")
    elif sys.argv[1] == "client":
        dispatch("project-client", path, None)
    else:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            folder = seed(root)
            sp.run(["/usr/bin/node", folder / "project-task.test.mjs", root / "account"],
                   preexec_fn=no_network, check=True, env={"PATH": "/usr/bin:/bin", "HOME": tmp},
                   timeout=840)
            terminal_recovery(folder)
            integration(path, folder)
        print("PASS local bypass, decline, single SDK turn, receipt, usage, tests and Git")
