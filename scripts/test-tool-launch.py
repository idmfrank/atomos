#!/usr/bin/env python3
"""Disposable production child-entry tests; no deployment configuration."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time
import unittest
ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve() / "debug/atomos-tools"
class Launch(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="atomos-child-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.root.chmod(0o700)
        self.args = [str(BIN), "--workspace", str(self.root), "--max-bytes", "1048576",
                     "--max-entries", "256", "--reserve-bytes", "65536"]
        p = subprocess.run(self.args, input='{"op":"initialize"}', text=True, capture_output=True, timeout=8)
        self.assertEqual(p.returncode, 0)
    def test_child_entry_closes_extra_socket_and_retains_mandatory_sandbox(self):
        a,b = socket.socketpair()
        self.addCleanup(a.close); self.addCleanup(b.close)
        args = [str(BIN), "--child-of", str(os.getpid()), *self.args[1:]]
        p = subprocess.run(args, input='{"op":"inspect"}', text=True, capture_output=True,
                           pass_fds=(a.fileno(),), timeout=8)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertTrue(json.loads(p.stdout)["ok"])
        b.sendall(b"x")
        self.assertEqual(a.recv(1), b"x")
    def test_wrong_parent_fails_before_creating_a_file(self):
        p = subprocess.run([str(BIN), "--child-of", "0", *self.args[1:]],
                           input='{"op":"create","path":"x","text":"no"}',text=True,capture_output=True,timeout=8)
        self.assertEqual(p.returncode, 1)
        self.assertFalse((self.root / "x").exists())
    def test_worker_death_kills_the_blocked_tool_child(self):
        code = """import os,subprocess,sys,time
p=subprocess.Popen([sys.argv[1],'--child-of',str(os.getpid()),*sys.argv[2:]],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
due=time.monotonic()+3
while time.monotonic()<due:
 try:
  lines=open('/proc/'+str(p.pid)+'/status').read().splitlines()
  mask=int(next(l.split()[1] for l in lines if l.startswith('SigCgt:')),16)
  if mask & (1 << 13):break
 except (FileNotFoundError,ProcessLookupError):raise SystemExit(1)
 time.sleep(.01)
else:raise SystemExit(2)
print(p.pid,flush=True)
time.sleep(30)
"""
        parent = subprocess.Popen([sys.executable,"-c",code,*self.args],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        self.addCleanup(lambda: parent.poll() is None and parent.kill())
        self.addCleanup(parent.stdout.close)
        self.addCleanup(parent.stderr.close)
        line = parent.stdout.readline()
        self.assertTrue(line.strip().isdigit())
        pid = int(line)
        parent.kill(); parent.wait(timeout=3)
        due = time.monotonic()+2
        while time.monotonic()<due:
            try:
                state = Path(f"/proc/{pid}/stat").read_text().split(") ",1)[1].split()[0]
                if state == "Z":break
            except (FileNotFoundError,ProcessLookupError):break
            time.sleep(.01)
        else:self.fail("tool child survived worker death")
        self.assertFalse((self.root / "x").exists())
if __name__ == "__main__":
    unittest.main(verbosity=2)
