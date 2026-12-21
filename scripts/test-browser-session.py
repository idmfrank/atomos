"""Disposable HTTPS, inherited Unix listener and synthetic SDK. No live credentials."""
import http.client
import ssl
import os
from pathlib import Path
import runpy
import shutil
import socket
import subprocess
import sys
import time
import unittest

here = Path(__file__).resolve().parent
base = runpy.run_path(str(here / "test-browser-plan.py"))
token, page = base["token"], base["page"]
# Pass only a local listening socket. Deny outbound connections in the broker,
# all its workers and their descendants, even if a test transport regresses.
launcher = """
import ctypes as ct,errno,os,sys
lib=ct.CDLL('libseccomp.so.2')
lib.seccomp_init.restype=ct.c_void_p
lib.seccomp_rule_add.argtypes=[ct.c_void_p,ct.c_uint32,ct.c_int,ct.c_uint]
lib.seccomp_load.argtypes=[ct.c_void_p]
ctx=lib.seccomp_init(0x7fff0000)
for name in [b'connect',b'socket']:
    n=lib.seccomp_syscall_resolve_name(name)
    if n<0 or lib.seccomp_rule_add(ctx,0x00050000|errno.EPERM,n,0):sys.exit(1)
if lib.seccomp_load(ctx):sys.exit(1)
os.dup2(int(sys.argv[1]),3,inheritable=True)
os.environ.update(LISTEN_PID=str(os.getpid()),LISTEN_FDS='1')
os.execvp('node',['node',*sys.argv[2:]])
"""


class WebSession(base["fixtures"]["Browser"]):
    control_mode = "enabled"
    prepare = base["BrowserPlan"].prepare
    owner = base["BrowserPlan"].owner

    def control(self, data, expected=200, **changes):
        headers = {**self.headers, "Content-Type": "application/octet-stream", **changes}
        status, value, cookie = self.http("/chat-session", data, **headers)
        self.assertEqual((status, cookie), (expected, ""))
        self.assertNotIn("disposable", value)
        return value

    def test_boundary(self):
        self.assertIn('id="unlock-form"', self.http("/")[1])
        for bad in ({"X-AtomOS-CSRF": "wrong"}, {"Cookie": ""}, {"X-AtomOS-Project": "entry"},
                    {"X-AtomOS-User": "fixture"}):
            self.control(b"ignored", 403, **bad)
        self.control(b"no socket", 409)
        for data, headers in ((b"x"*1101, {}), (b"x", {"Origin":"https://outside.invalid"}),
                              (b"x", {"Content-Type":"application/json"})):
            with self.assertRaises((http.client.RemoteDisconnected, ConnectionResetError, ssl.SSLEOFError)):
                self.control(data, **headers)
        self.chat(dict(kind="unlock"), 409)

    def test_review_and_stop(self):
        self.stop(self.proc)
        app = self.base / "broker"
        app.mkdir(mode=0o700)
        for file in (here / "auth").glob("*.mjs"):
            shutil.copyfile(file, app/file.name)
        shutil.copy(self.projects_binary(), app/"atomos-projects")
        shutil.copy(os.environ["ATOMOS_QUALIFICATION_DECODER"], app/"qualification-decode")
        (app/"node_modules").symlink_to((here/"auth/node_modules").resolve(strict=True))
        wire = here.parent/"crates/atomos-provider/fixtures/qualification.sse"
        (app/"qualification.sse").write_bytes(wire.read_bytes().rstrip()+b"\n\n")
        # Install mock transport only in this private test copy, never by a runtime flag.
        target = app/"browser-session.mjs"
        target.write_text("import './session-transport.fixture.mjs';\n"+target.read_text())
        env = {"HOME": str(app), "PATH": os.environ["PATH"], "TMPDIR": str(app)}
        command = "import {fixture} from './session-fixture.mjs';console.log(await fixture(process.cwd()+'/account'));"
        approval = subprocess.check_output(["node", "--input-type=module", "-e", command],
                                           env=env, cwd=app, timeout=240, text=True).strip()
        self.assertRegex(approval, "^[a-f0-9]{64}$")
        self.start()
        self.login()
        claim = dict(self.prepare(), approval=approval)
        self.owner(claim)
        self.owner(dict(claim, kind="finish", answer=base["record"]))
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
            address = self.root/"session.sock"
            listener.bind(str(address))
            address.chmod(0o600)
            listener.listen(4)
            proc = subprocess.Popen([sys.executable, "-I", "-c", launcher, str(listener.fileno()),
                                     "browser-session.mjs", str(app/"account"), str(self.root), self.project],
                                    cwd=app, env=env, pass_fds=(listener.fileno(),))
            self.addCleanup(self.stop, proc)
        ref = b"f"*32
        start = ref+b"unlock3\ndisposable sdk policy passphrase"
        self.assertEqual(self.control(start), "checking")
        self.assertEqual(self.control(start), "unavailable")
        self.assertEqual(self.control(b"d"*32+b"status"), "unavailable")
        def wait_for(phase, timeout=90):
            end = time.monotonic()+timeout
            while time.monotonic()<end:
                self.assertIsNone(proc.poll())
                status = self.control(ref+b"status")
                if status.split()[0]==phase:
                    return status
                self.assertIn(status, ("checking", "opening"))
                time.sleep(1)
            self.fail("broker deadline")
        review = wait_for("review")
        self.assertEqual(review.split()[2:4], ["3", "18"])
        self.assertEqual(self.chat(page)["chat_session"]["phase"], "closed")
        self.assertEqual(self.control(ref+b"approve"+b"0"*64), "unavailable")
        decision = ref+b"approve"+review.split()[1].encode()
        self.assertEqual(self.control(decision), "opening")
        self.assertEqual(self.control(decision), "unavailable")
        wait_for("active")
        self.stop(self.proc)
        self.start()
        self.login()
        self.assertEqual(self.control(ref+b"status"), "unavailable")
        for i in (1, 2):
            session = self.chat(page)["chat_session"]
            self.assertEqual(session["remaining"], 4-i)
            action = dict(kind="ask", grant=session["grant"], key=token(90+i), text=f"Color {i}?")
            self.chat(action)
            self.chat(action)
            end = time.monotonic()+30
            while time.monotonic()<end:
                saved = self.chat(page)
                if saved["chat_session"]["phase"] not in ("queued", "sending"):
                    break
                time.sleep(1)
            self.assertEqual(saved["chat_session"]["phase"], "ready")
            self.assertEqual(len(saved["events"]), 3+2*i)
            self.assertEqual(saved["events"][-1]["text"], "Azure")
            if i==1:
                self.stop(self.proc)
                self.start()
                self.login()
                self.assertEqual(self.control(ref+b"status"), "unavailable")
        self.chat(dict(kind="stop_session", grant=session["grant"]))
        self.assertEqual(self.chat(page)["chat_session"]["phase"], "closed")
        self.chat(dict(action, key=token(99)), 409)


if __name__ == "__main__":
    unittest.main()
