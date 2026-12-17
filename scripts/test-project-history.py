"""Independent owner clients against a disposable catalog. No accounts or services."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import threading
import time
import unittest

BIN = Path(os.environ["ATOMOS_PROJECTS_BIN"]).resolve(strict=True)
DEVICE = "d" * 32


def token(i):
    return f"{i:032x}"


class History(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "catalog"
        self.root.mkdir(mode=0o700)
        self.db = self.root / "projects.db"
        self.guard = self.root / "history.guard"
        self.command(op="init")
        self.project = self.command(op="create", key="a"*32, name="First")["id"]
        self.call("page", ok=False)
        self.assertFalse(self.guard.exists())
        self.assertEqual(self.command(op="enable_history"), {"state": "enabled"})

    def command(self, ok=True, **frame):
        result = subprocess.run([BIN], cwd=self.root, input=json.dumps(frame).encode(),
                                capture_output=True, timeout=15)
        self.assertLessEqual(len(result.stdout), 65536)
        self.assertNotIn(os.fsencode(self.root), result.stdout+result.stderr)
        if not ok:
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, b"")
            self.assertEqual(result.stderr, b"project catalog request refused or incomplete\n")
            return
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(result.stderr)
        return json.loads(result.stdout)

    def call(self, kind, project=None, ok=True, **fields):
        return self.command(ok, op="conversation", id=project or self.project,
                            action=dict(kind=kind, **fields))

    def post(self, i, text, **kw):
        return self.call("post", key=token(i), text=text, **kw)

    def cursor(self, i):
        return f"{self.project}:{i}"

    def sql(self, statement):
        with closing(sqlite3.connect(self.db)) as db, db:
            return db.execute(statement).fetchall()

    def test_concurrent_clients_order_and_replay(self):
        barrier = threading.Barrier(4)

        def send(i):
            barrier.wait(timeout=5)
            return self.post(i, f"message {i}")

        with ThreadPoolExecutor(max_workers=4) as clients:
            replies = list(clients.map(send, [1, 2, 3, 2]))
        self.assertEqual(replies[1], replies[3])
        by_position = {r["cursor"]: i for i, r in zip([1, 2, 3], replies)}
        for reader in [DEVICE, token(8)]:
            page = self.call("resume", reader=reader)
            self.assertEqual(page["head"], self.cursor(4))
            self.assertEqual(page["unread"], 4)
            self.assertEqual(page["events"][0]["actor"], "instance")
            self.assertIsNone(page["events"][0]["recorded_s"])
            for pos, event in enumerate(page["events"][1:], 2):
                self.assertEqual(event["cursor"], self.cursor(pos))
                self.assertGreater(event["recorded_s"], 0)
                self.assertEqual(event["actor"], "owner")
                self.assertEqual(event["text"], f"message {by_position[event['cursor']]}")
        self.post(1, "changed", ok=False)
        self.assertEqual(self.call("lookup", key=token(1)), replies[0])

    def test_lost_ack_restart_and_late_reader(self):
        request = dict(op="conversation", id=self.project,
                       action=dict(kind="post", key=token(9), text="saved"))
        subprocess.run([BIN], input=json.dumps(request).encode(), cwd=self.root,
                       stdout=subprocess.DEVNULL, check=True, timeout=10)
        saved = self.call("lookup", key=token(9))
        self.assertEqual(saved["cursor"], self.cursor(2))
        self.assertEqual(self.command(**request), saved)
        self.call("read", reader=DEVICE, through=saved["cursor"])
        self.post(10, "later")
        late = self.call("read", reader=DEVICE, through=self.cursor(1))
        self.assertEqual(late["through"], self.cursor(2))
        self.assertEqual(late["unread"], 1)
        self.assertEqual(self.call("resume", reader=DEVICE)["events"][0]["text"], "later")
        self.assertEqual(self.call("resume", reader=token(2))["unread"], 3)
        self.call("read", reader=DEVICE, through=self.cursor(4), ok=False)
        self.assertEqual(self.command(op="enable_history"), {"state": "enabled"})

    def test_foreign_cursor_and_late_event_are_isolated(self):
        other = self.command(op="create", key="b"*32, name="Second")["id"]
        cursor = self.post(1, "First secret")["cursor"]
        self.assertGreater(self.call("page", project=other)["events"][0]["recorded_s"], 0)
        self.post(2, "other", project=other)
        self.post(3, "delayed first message")
        self.assertEqual(self.call("page", project=other, query="First")["events"], [])
        self.assertEqual(self.call("lookup", project=other, key=token(1)), {"state":"missing"})
        self.post(1, "First secret", project=other, ok=False)
        for kind, args in [("entry", dict(cursor=cursor)), ("page", dict(after=cursor)),
                           ("read", dict(reader=DEVICE, through=cursor)),
                           ("forget", dict(target=cursor, revision=1, key=token(4)))]:
            self.call(kind, project=other, ok=False, **args)
        self.assertEqual(self.call("page", project=other)["head"], f"{other}:2")
        self.post(5, "verified", actor="provider", ok=False)
        self.call("post", key=token(6), text="fake", verified=True, ok=False)

    def test_correction_forgetting_and_stale_write(self):
        target = self.post(1, "first private string")["target"]
        edit = dict(target=target, key=token(2), revision=1, text="current private string")
        changed = self.call("correct", **edit)
        self.assertEqual(self.call("correct", **edit), changed)
        self.call("correct", **dict(edit, key=token(3)), ok=False)
        self.assertEqual(self.call("page", query="first private")["events"], [])
        event = self.call("page", query="current")["events"][0]
        self.assertEqual((event["cursor"], event["revision"]), (target, 2))
        self.assertEqual(self.call("entry", cursor=target)["events"], [event])
        forget = dict(target=target, revision=2, key=token(4))
        receipt = self.call("forget", **forget)
        self.assertEqual(self.call("forget", **forget), receipt)
        self.call("correct", **dict(edit, key=token(5), revision=3), ok=False)
        self.post(1, "first private string", ok=False)
        self.assertEqual(self.call("lookup", key=token(1))["target"], target)
        self.assertEqual(self.call("page", query="private")["events"], [])
        self.assertTrue(self.call("entry", cursor=target)["events"][0]["forgotten"])
        self.assertEqual(self.sql("SELECT count(body) FROM message_event"), [(0,)])
        self.assertEqual(self.sql("SELECT count(content_digest) FROM message_event"), [(0,)])
        self.assertNotIn(b"private string", self.db.read_bytes())
        self.assertNotIn("private string", str(self.call("page")))

    def test_binding_rechecked_on_every_request(self):
        self.post(1, "do not disclose")
        origin = self.root / self.project / "origin.git"
        origin.rename(origin.with_name("moved"))
        self.call("page", ok=False)
        self.call("lookup", key=token(1), ok=False)
        self.post(2, "fail", ok=False)
        self.assertEqual(self.sql("SELECT count(*) FROM message_event"), [(1,)])

    def test_page_both_directions_and_literal_search(self):
        for i in range(55):
            self.post(i, f"line {i} %_" if i in (0, 54) else f"line {i}")
        latest = self.call("page")
        self.assertEqual(len(latest["events"]), 50)
        self.assertTrue(latest["more"])
        older = self.call("page", before=latest["events"][0]["cursor"])
        self.assertEqual(len(older["events"]), 6)
        self.assertFalse(older["more"])
        again = self.call("page", after=older["events"][-1]["cursor"])
        self.assertEqual(latest["events"], again["events"])
        hits = self.call("page", query="%_")["events"]
        self.assertEqual([h["cursor"] for h in hits], [self.cursor(2), self.cursor(56)])
        self.assertEqual(self.call("entry", cursor=hits[0]["cursor"])["events"], hits[:1])
        self.assertEqual(self.call("page"), latest)

    def test_utf8_and_encoded_pages(self):
        self.post(1, "\U0001f310"*2048)
        self.post(2, "\U0001f310"*2048+"x", ok=False)
        self.post(3, " ", ok=False)
        self.post(4, "x\0y", ok=False)
        self.call("page", query="x"*257, ok=False)
        for i in range(10, 16):
            self.post(i, '"' * 8192)
        result = self.call("page")
        self.assertTrue(result["more"])
        self.assertEqual(len(result["events"]), 3)
        self.assertEqual(result["events"][-1]["text"], '"' * 8192)

    def test_transaction_failure_rolls_back_text_and_key(self):
        original = self.post(1, "preserved")
        self.sql("CREATE TRIGGER stop BEFORE INSERT ON message_event "
                 "BEGIN SELECT RAISE(ABORT,'stop'); END")
        change = dict(key=token(2), target=original["target"], revision=1, text="replacement")
        self.call("correct", **change, ok=False)
        self.assertEqual(self.call("page")["events"][-1]["text"], "preserved")
        self.assertEqual(self.call("lookup", key=token(2)), {"state":"missing"})
        self.sql("DROP TRIGGER stop")
        self.assertEqual(self.call("correct", **change)["cursor"], self.cursor(3))

    def test_restore_requires_current_pair(self):
        def manifest():
            return [hashlib.sha256(p.read_bytes()).digest() for p in (self.db, self.guard)]

        original = self.post(1, "obsolete")
        old, old_guard = self.db.read_bytes(), self.guard.read_bytes()
        self.call("forget", target=original["target"], revision=1, key=token(2))
        current, current_guard = self.db.read_bytes(), self.guard.read_bytes()
        expected = manifest()
        self.db.write_bytes(old)
        self.call("page", ok=False)
        self.command(op="enable_history", ok=False)
        self.guard.write_bytes(old_guard)
        # Two old files can agree. Compare with the independent manifest before opening.
        self.assertNotEqual(manifest(), expected)
        self.db.write_bytes(current)
        self.call("page", ok=False)
        self.guard.unlink()
        self.command(op="enable_history", ok=False)
        self.assertFalse(self.guard.exists())
        self.guard.write_bytes(current_guard)
        self.guard.chmod(0o600)
        self.assertEqual(manifest(), expected)
        self.assertNotIn("obsolete", str(self.call("page")))
        self.command(op="create", key="b"*32, name="Second")
        self.assertNotEqual(self.guard.read_bytes(), current_guard)

    def test_sqlite_full_preserves_committed_history(self):
        self.post(1, "preserved")
        self.sql("CREATE TABLE pressure(data BLOB)")
        self.sql("CREATE TRIGGER fill BEFORE INSERT ON message_event "
                 "BEGIN INSERT INTO pressure VALUES(zeroblob(5000000)); END")
        self.post(2, "new", ok=False)
        self.assertEqual(self.call("page")["events"][-1]["text"], "preserved")
        self.assertEqual(self.call("lookup", key=token(2)), {"state": "missing"})
        self.sql("DROP TRIGGER fill")
        self.assertEqual(self.post(2, "new")["cursor"], self.cursor(3))

    def test_bounded_reader_slots(self):
        for i in range(8):
            self.call("read", reader=token(i), through=self.cursor(1))
        self.call("read", reader=token(8), through=self.cursor(1), ok=False)
        self.assertEqual(self.call("resume", reader=token(0))["unread"], 0)

    def test_fixed_history_and_pressure(self):
        def body(i):
            return f"fixed-{i:03d} ".ljust(8192, "x")

        for i in range(256):
            self.assertEqual(self.post(i, body(i))["cursor"], self.cursor(i+2))
            if i+1 in (1, 64, 256):
                start = time.perf_counter_ns()
                page = self.call("page")
                elapsed = time.perf_counter_ns() - start
                encoded = json.dumps(page, ensure_ascii=False, separators=(",", ":")).encode()
                self.assertLessEqual(len(encoded)+1, 65536)
                self.assertEqual(page["more"], i > 0)
                print(dict(messages=i+1, full_text_bytes=(i+1)*8192,
                           page_bytes=len(encoded)+1, page_ns=elapsed,
                           catalog_bytes=self.db.stat().st_size+self.guard.stat().st_size))
        self.assertEqual(self.post(256, "overflow")["state"], "capacity")
        self.assertEqual(self.call("lookup", key=token(256)), {"state": "missing"})
        self.assertEqual(self.post(0, body(0))["cursor"], self.cursor(2))
        hits = self.call("page", query="fixed-000")["events"]
        self.assertEqual([e["cursor"] for e in hits], [self.cursor(2)])
        self.call("forget", key=token(257), target=self.cursor(2), revision=1)
        self.assertEqual(self.post(256, "overflow")["state"], "committed")


if __name__ == "__main__":
    unittest.main()
