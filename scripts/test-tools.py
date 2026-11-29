#!/usr/bin/env python3
"""Disposable local-tool process tests; no owner files, services, credentials or inference."""
import hashlib
import json
import os
from pathlib import Path
import select
import signal
import socket
import subprocess
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
BIN = TARGET / "debug/atomos-tools"
PROBE = TARGET / "debug/examples/sandbox_probe"

class Tools(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="atomos-tool-process-")
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.base.chmod(0o700)
        self.root = self.base / "workspace"
        self.root.mkdir(mode=0o700)
        self.args = [str(BIN), "--workspace", str(self.root), "--max-bytes", "1048576",
                     "--max-entries", "256", "--reserve-bytes", "65536"]
        self.request({"op": "initialize"})

    def request(self, request, ok=True, **kwargs):
        p = subprocess.run(self.args, input=json.dumps(request), text=True, capture_output=True, timeout=8, **kwargs)
        self.assertEqual(p.stderr, "")
        self.assertEqual(p.returncode, 0 if ok else 1)
        data = json.loads(p.stdout)
        self.assertEqual(data["ok"], ok)
        return data.get("output", data)

    def child(self, args=None, **kwargs):
        p = subprocess.Popen(args or self.args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                             stderr=subprocess.PIPE, **kwargs)
        self.addCleanup(self.cleanup, p)
        return p

    @staticmethod
    def cleanup(p):
        if p.poll() is None:
            p.kill()
            p.wait(timeout=3)
        for s in (p.stdin, p.stdout, p.stderr):
            if s:
                s.close()

    def test_full_catalog_has_exact_private_effects_across_processes(self):
        old, new = "pending\nkeep", "verified\nkeep"
        sha = lambda s: hashlib.sha256(s.encode()).hexdigest()
        self.request(dict(op="create", path="note.txt", text=old))
        changed = self.request(dict(op="replace", path="note.txt", expected_sha256=sha(old), text=new))
        self.assertEqual((self.root / "note.txt").read_text(), new)
        self.request(dict(op="restore", recovery=changed["recovery"], destination="before.txt", expected_sha256=sha(old)))
        self.assertEqual((self.root / "before.txt").read_text(), old)
        self.request(dict(op="mkdir", path="logs"))
        self.request(dict(op="move", path="note.txt", destination="logs/note.txt", expected_sha256=sha(new)))
        trash = self.request(dict(op="trash", path="logs/note.txt", expected_sha256=sha(new)))
        self.assertFalse((self.root / "logs/note.txt").exists())
        self.request(dict(op="restore", recovery=trash["recovery"], destination="restored.txt", expected_sha256=sha(new)))
        read = self.request(dict(op="read", path="restored.txt"))
        self.assertEqual((read["text"], read["sha256"]), (new, sha(new)))
        listing = self.request(dict(op="list", path="."))
        self.assertFalse(listing["truncated"])
        self.assertEqual([e["path"] for e in listing["entries"]], ["before.txt", "logs", "restored.txt"])
        found = self.request(dict(op="find", name_contains="restored"))
        self.assertEqual([e["path"] for e in found["entries"]], ["restored.txt"])

    def test_inspection_is_read_only_and_reports_bounded_real_fields(self):
        before = sorted(str(p.relative_to(self.root)) for p in self.root.rglob("*"))
        out = self.request(dict(op="inspect"))
        self.assertGreater(out["workspace_total_bytes"], 0)
        self.assertLessEqual(out["workspace_available_bytes"], out["workspace_total_bytes"])
        self.assertGreater(out["memory_total_kib"], 0)
        self.assertLessEqual(out["memory_available_kib"], out["memory_total_kib"])
        self.assertTrue(4 <= len(out["cpu_ticks"]) <= 10)
        self.assertEqual(before, sorted(str(p.relative_to(self.root)) for p in self.root.rglob("*")))

    def test_malformed_oversized_and_authority_inputs_do_not_echo(self):
        for raw in ['{"op":"shell","command":"private-fixture"}',
                    '{"op":"inspect","approved":true}', '{"op":"initialize","op":"inspect"}',
                    '{"op":"read","path":"../private-fixture"}', "x" * 65537]:
            p = subprocess.run(self.args, input=raw, text=True, capture_output=True, timeout=8)
            self.assertEqual(p.returncode, 1)
            self.assertFalse(json.loads(p.stdout)["ok"])
            self.assertNotIn("private-fixture", p.stdout)
            self.assertEqual(p.stderr, "")
        self.assertEqual(list(self.root.iterdir()), [self.root / ".atomos"])

    def test_kernel_denies_outside_files_network_and_program_execution(self):
        outside = self.base / "outside"
        outside.mkdir(mode=0o700)
        (outside / "sentinel").write_text("private synthetic sentinel")
        (outside / "sentinel").chmod(0o600)
        (self.root / "subdir").mkdir(mode=0o700)
        p = subprocess.run([str(PROBE), str(self.root), str(outside), "boundary"],
                           capture_output=True, text=True, timeout=8)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(p.stdout.strip(), "PASS")
        self.assertFalse((outside / "escape.txt").exists())
        self.assertEqual((outside / "sentinel").read_text(), "private synthetic sentinel")

    def test_kernel_rejects_write_through_descriptor_reparented_outside(self):
        outside = self.base / "outside"
        outside.mkdir(mode=0o700)
        subdir = self.root / "subdir"
        subdir.mkdir(mode=0o700)
        p = self.child([str(PROBE), str(self.root), str(outside), "reparent"], bufsize=0)
        self.assertTrue(select.select([p.stdout], [], [], 3)[0])
        self.assertEqual(p.stdout.readline(), b"READY\n")
        subdir.rename(outside / "moved")
        p.stdin.write(b"G")
        p.stdin.close()
        self.assertEqual(p.wait(timeout=5), 0)
        self.assertEqual(p.stdout.read().strip(), b"PASS")
        self.assertFalse((outside / "moved/escape.txt").exists())

    def test_inherited_socket_and_extra_descriptors_are_refused(self):
        a, b = socket.socketpair()
        self.addCleanup(a.close)
        self.addCleanup(b.close)
        p = subprocess.run(self.args, input='{"op":"inspect"}', text=True, capture_output=True,
                           pass_fds=(a.fileno(),), timeout=8)
        self.assertEqual((p.returncode, json.loads(p.stdout)["error"]), (1, "denied"))
        p = subprocess.run(self.args, stdin=a, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=8)
        self.assertEqual((p.returncode, p.stdout, p.stderr), (1, b"", b""))
        p = subprocess.run(self.args, input=b'{"op":"inspect"}', stdout=a, stderr=subprocess.PIPE, timeout=8)
        self.assertEqual((p.returncode, p.stderr), (1, b""))
        a.close()
        b.settimeout(1)
        self.assertEqual(b.recv(1024), b"")
        output = self.base / "output"
        with output.open("wb") as stream:
            p = subprocess.run(self.args, input=b'{"op":"inspect"}', stdout=stream, stderr=subprocess.PIPE, timeout=8)
        self.assertEqual(p.returncode, 1)
        self.assertEqual(output.read_bytes(), b"")

    def test_blocked_input_obeys_wall_deadline(self):
        p = self.child()
        start = time.monotonic()
        self.assertEqual(p.wait(timeout=7), 124)
        self.assertLess(time.monotonic() - start, 7)
        self.assertEqual(p.stdout.read(), b"")
        self.assertEqual(list(self.root.iterdir()), [self.root / ".atomos"])

    def test_term_during_input_stops_without_effects(self):
        p = self.child()
        # Wait until the process has installed its own handlers before signalling.
        end = time.monotonic() + 3
        while True:
            status = Path(f"/proc/{p.pid}/status").read_text()
            caught = int(next(l.split()[1] for l in status.splitlines() if l.startswith("SigCgt:")), 16)
            if caught & (1 << (signal.SIGTERM - 1)):
                break
            self.assertLess(time.monotonic(), end)
            time.sleep(.005)
        p.terminate()
        self.assertEqual(p.wait(timeout=5), 143)
        self.assertEqual(list(self.root.iterdir()), [self.root / ".atomos"])

    def test_output_backpressure_cannot_leave_runner_alive(self):
        self.request(dict(op="create", path="escaped.txt", text="\x01" * 8192))
        p = self.child(pipesize=4096)
        p.stdin.write(b'{"op":"read","path":"escaped.txt"}')
        p.stdin.close()
        self.assertEqual(p.wait(timeout=7), 124)
        partial = p.stdout.read()
        self.assertLessEqual(len(partial), 65536)
        with self.assertRaises(json.JSONDecodeError):
            json.loads(partial)

    def test_missing_or_unsafe_scope_never_initializes_or_resets(self):
        unknown = self.base / "missing"
        args = list(self.args)
        args[2] = str(unknown)
        p = subprocess.run(args, input='{"op":"initialize"}', text=True, capture_output=True, timeout=8)
        self.assertEqual(p.returncode, 1)
        self.assertFalse(unknown.exists())
        args = list(self.args)
        args[-1] = "0"
        p = subprocess.run(args, input='{"op":"initialize"}', text=True, capture_output=True, timeout=8)
        self.assertEqual(p.returncode, 1)
        self.assertTrue((self.root / ".atomos/policy").is_file())


if __name__ == "__main__":
    unittest.main(verbosity=2)
