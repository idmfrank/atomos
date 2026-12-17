"""Offline instance reads against a disposable project and independent verifier."""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from managed_scratch import scratch

BIN = Path(os.environ["ATOMOS_PROJECT_BIN"]).resolve(strict=True)
ADAPTER = Path(__file__).with_name("read-instance.sh").resolve(strict=True)


class Instance(unittest.TestCase):
    def invoke(self, *args, cwd=None, data=b"", ok=True):
        r = sp.run([BIN, *args], cwd=cwd or self.projects, input=data,
                   capture_output=True, timeout=8)
        if not ok:
            self.assertEqual((r.returncode, r.stdout), (1, b""))
            return
        self.assertEqual((r.returncode, r.stderr), (0, b""))
        self.assertLessEqual(len(r.stdout), 4096)
        return r.stdout

    def setUp(self):
        context = ExitStack()
        self.addCleanup(context.close)
        self.root = context.enter_context(scratch())
        self.projects, self.keys, self.client = (self.root / x for x in ("projects", "keys", "client"))
        for path in (self.projects, self.keys, self.client):
            path.mkdir(mode=0o700)
        scope = json.loads(self.invoke(data=b'{"op":"create","project":"alpha"}'))["scope"]
        self.invoke(data=json.dumps(dict(op="records", project="alpha", scope=scope, action=dict(
            op="add_work", generation=0, key="inspect", description="private text",
            source="private source"))).encode())
        self.db = self.projects / "alpha/memory.db"
        self.invoke("--enroll", cwd=self.keys)
        self.key = self.keys / "instance.pk8"
        self.pin = self.client / "pin.json"
        self.pin.write_bytes(self.invoke("--pin", self.keys, "alpha"))
        self.pin.chmod(0o600)
        self.expected = dict(source="project_memory", operation="open_work_v1",
                             project="alpha", items={"inspect": 1}, generation=1)

    def begin(self):
        proc = sp.Popen([BIN, "--verify-open"], cwd=self.client, stdin=sp.PIPE,
                        stdout=sp.PIPE, stderr=sp.PIPE)
        def close():
            if proc.poll() is None:
                proc.kill()
            proc.wait()
            for f in (proc.stdin, proc.stdout, proc.stderr):
                f.close()
        self.addCleanup(close)
        frame = proc.stdout.readline(4097)
        self.assertIn("pin", json.loads(frame))
        return proc, frame

    def finish(self, proc, data, error=None):
        out, _ = proc.communicate(data, timeout=7)
        self.assertEqual(proc.returncode, int(error is not None))
        self.assertEqual(json.loads(out), dict(source=error) if error else self.expected)

    def signed(self, frame, ok=True):
        return self.invoke("--attest-open", self.keys, "alpha", data=frame, ok=ok)

    def fresh(self):
        proc, frame = self.begin()
        self.finish(proc, self.signed(frame))

    def test_recovery_and_replacement(self):
        before = self.db.read_bytes()
        original = self.key.read_bytes()
        self.invoke("--enroll", cwd=self.keys, ok=False)
        self.assertEqual(self.key.read_bytes(), original)
        self.fresh()
        self.key.unlink()
        self.invoke("--pin", self.keys, "alpha", ok=False)
        self.assertFalse(self.key.exists())
        self.invoke("--enroll", cwd=self.keys)
        proc, frame = self.begin()
        self.signed(frame, ok=False)
        self.finish(proc, b"", "unavailable")
        self.key.write_bytes(original)
        self.assertEqual(self.invoke("--pin", self.keys, "alpha"), self.pin.read_bytes())
        self.fresh()
        clone = self.root / "clone"
        shutil.copytree(self.keys, clone)
        self.assertNotEqual(self.invoke("--pin", clone, "alpha"), self.pin.read_bytes())
        self.invoke("--attest-open", clone, "alpha", data=frame, ok=False)
        self.assertEqual(self.db.read_bytes(), before)

    def test_private_files(self):
        self.key.chmod(0o644)
        self.invoke("--pin", self.keys, "alpha", ok=False)
        self.key.chmod(0o600)
        other = self.root / "other"
        os.link(self.key, other)
        self.invoke("--pin", self.keys, "alpha", ok=False)
        self.key.unlink()
        self.key.symlink_to(other)
        self.invoke("--pin", self.keys, "alpha", ok=False)
        self.invoke("--enroll", cwd=self.keys, ok=False)
        self.pin.chmod(0o644)
        r = sp.run([BIN, "--verify-open"], cwd=self.client, input=b"", capture_output=True, timeout=7)
        self.assertEqual((r.returncode, json.loads(r.stdout)), (1, dict(source="review_required")))

    def test_correlated_once(self):
        first, frame = self.begin()
        valid = self.signed(frame)
        self.finish(first, valid)
        second, another = self.begin()
        for field in ("session", "request"):
            self.assertNotEqual(json.loads(frame)[field], json.loads(another)[field])
        self.finish(second, valid, "review_required")
        for change in ("owner", "instance", "scope", "project", "public", "operation", "action"):
            altered = json.loads(frame)
            if change in ("operation", "action"):
                altered[change] = "remember"
            else:
                altered["pin"][change] = dict(owner=0, public=[1]*32).get(change, "wrong")
            self.signed(json.dumps(altered).encode(), ok=False)

    def test_untrusted_frames(self):
        for mutate in (lambda b: b+b, lambda b: b[:-4], lambda b: b" "*4097,
                       lambda b: b.replace(b"inspect", b"another"),
                       lambda b: b.replace(b'"read":', b'"source":"verified_result","read":')):
            proc, frame = self.begin()
            self.finish(proc, mutate(self.signed(frame)), "review_required")

    def test_timeout_and_disconnect(self):
        proc, _ = self.begin()
        self.finish(proc, b"", "unavailable")
        proc, frame = self.begin()
        reply = self.signed(frame)
        proc.stdin.write(reply)
        proc.stdin.flush()
        # Even valid bytes require EOF before expiry.
        self.assertEqual(proc.wait(timeout=7), 1)
        self.assertEqual(json.loads(proc.stdout.read()), dict(source="unavailable"))

    def test_full_index(self):
        scope = json.loads(self.pin.read_bytes())["scope"]
        for index in range(1, 32):
            key = "k" + str(index).zfill(31)
            self.invoke(data=json.dumps(dict(op="records", project="alpha", scope=scope,
                action=dict(op="add_work", generation=index, key=key,
                            description="one", source="two"))).encode())
            self.expected["items"][key] = index + 1
        self.expected["generation"] = 32
        self.fresh()

    def test_crossed_response(self):
        for field in ("session", "request"):
            proc, frame = self.begin()
            other = json.loads(frame)
            other[field] = [7]*32
            self.finish(proc, self.signed(json.dumps(other).encode()), "review_required")
        proc, frame = self.begin()
        self.key.unlink()
        self.invoke("--enroll", cwd=self.keys)
        other = json.loads(frame)
        other["pin"] = json.loads(self.invoke("--pin", self.keys, "alpha"))
        self.finish(proc, self.signed(json.dumps(other).encode()), "review_required")

    def test_display(self):
        display = self.client / "display.json"
        instance = json.loads(self.pin.read_bytes())["instance"]
        for name, target in [("not\nvalid", instance), ("Example", "different"), ("Example", instance)]:
            display.write_text(json.dumps(dict(display=name, tone="direct", instance=target)))
            display.chmod(0o600)
            if target == instance and name == "Example":
                self.expected.update(presentation=dict(display=name, tone="direct"))
            self.fresh()

    def test_adapter(self):
        (self.client / "atomos-project").symlink_to(BIN)
        for f in ("known_hosts", "ssh_config"):
            (self.client / f).write_text("# fixture\n")
            (self.client / f).chmod(0o600)
        # Exercise the actual client on a closed local pipe without opening a socket.
        (self.client / "ssh_config").write_text("Host atomos-instance\n  ProxyCommand /bin/false\n")
        def run(path, expected, code):
            result = sp.run(["/bin/bash", path], cwd=self.client, capture_output=True, timeout=9)
            self.assertEqual((result.returncode, result.stderr, json.loads(result.stdout)),
                             (code, b"", expected))
        run(ADAPTER, dict(source="unavailable"), 1)
        adapter = self.root / "adapter"
        peer = self.client / "peer"
        adapter.write_text(ADAPTER.read_text().replace("5s ssh -T", "5s ./peer -T"))
        for status, expected in ((0, self.expected), (1, dict(source="review_required")),
                                 (255, dict(source="unavailable"))):
            peer.write_text('#!/bin/bash\ncd ../projects || exit 1\n'
                            '../client/atomos-project --attest-open "$(realpath ../keys)" alpha\n' + f"exit {status}\n")
            peer.chmod(0o700)
            run(adapter, expected, int(status != 0))


if __name__ == "__main__":
    unittest.main()
