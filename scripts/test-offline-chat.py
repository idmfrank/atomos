"""HTTPS to a disposable Git conversation and both replay adapters. No real PAM."""
import http.client
import json
import os
from pathlib import Path
import runpy
import shutil
import socket
import ssl
import subprocess
import time
import unittest

history = runpy.run_path(str(Path(__file__).with_name("test-project-history.py")))
token = history["token"]
HOST = "entry.example.invalid"
SAMPLE = "Reply with only the digit for 2 + 3."


class Browser(unittest.TestCase):
    command = history["History"].command
    call = history["History"].call
    sql = history["History"].sql

    def projects_binary(self):
        return history["BIN"]

    def setUp(self):
        history["History"].setUp(self)
        self.base = self.root.parent
        self.entry = self.base / "entry-test"
        shutil.copy(os.environ["ATOMOS_ENTRY_TEST"], self.entry)
        (self.base / "atomos-projects").symlink_to(self.projects_binary())
        self.other = self.command(op="create", key=token(45), name="Excluded")["id"]
        self.call("post", project=self.other, key=token(46), text="excluded text")
        self.start()
        self.login()

    def start(self):
        peer = self.base / "peer"
        peer.unlink(missing_ok=True)
        self.proc = subprocess.Popen(
            [self.entry, "--ignored", "--exact", "tests::isolation_peer"], cwd=self.base,
            env={"PATH": os.environ["PATH"], "ATOMOS_TEST_ENTRY": "chat",
                 "ATOMOS_TEST_CONTROL": getattr(self, "control_mode", "off"),
                 "ATOMOS_TEST_ID": self.project}, stdout=subprocess.DEVNULL)
        self.addCleanup(self.stop, self.proc)
        end = time.monotonic() + 8
        while not peer.exists():
            self.assertIsNone(self.proc.poll())
            self.assertLess(time.monotonic(), end)
            time.sleep(.02)
        line, cert = peer.read_bytes().split(b"\n", 1)
        pid, self.port = map(int, line.split())
        self.assertEqual(pid, self.proc.pid)
        self.tls = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        self.tls.load_verify_locations(cadata=cert)

    @staticmethod
    def stop(proc):
        if proc.poll() is None:
            proc.kill()
            proc.wait(timeout=5)

    def http(self, path, body=None, **headers):
        method = "GET" if body is None else "POST"
        headers["Host"] = HOST
        if body is not None:
            headers["Content-Length"] = str(len(body))
        wire = "".join(f"{k}: {v}\r\n" for k, v in headers.items())
        with socket.create_connection(("127.0.0.1", self.port), timeout=6) as raw:
            with self.tls.wrap_socket(raw, server_hostname=HOST) as stream:
                stream.sendall(f"{method} {path} HTTP/1.1\r\n{wire}\r\n".encode() + (body or b""))
                with http.client.HTTPResponse(stream) as reply:
                    reply.begin()
                    self.assertEqual(reply.getheader("Cache-Control"), "no-store")
                    data = reply.read(65537)
                    self.assertLessEqual(len(data), 65536)
                    return reply.status, data.decode(), reply.getheader("Set-Cookie", "").split(";")[0]

    def login(self):
        headers = {"Origin": f"https://{HOST}", "X-AtomOS-Project": "offline"}
        status, csrf, cookie = self.http("/login", b"sample secret", **headers,
                                       **{"Content-Type": "application/octet-stream",
                                          "X-AtomOS-User": "fixture"})
        self.assertEqual(status, 200)
        self.headers = {**headers, "Cookie": cookie, "X-AtomOS-CSRF": csrf}

    def chat(self, action, expected=200, **overrides):
        body = action if isinstance(action, bytes) else json.dumps(action).encode()
        headers = {**self.headers, "Content-Type": "application/json", **overrides}
        status, data, cookie = self.http("/chat", body, **headers)
        self.assertEqual((status, cookie), (expected, ""))
        if expected != 200:
            self.assertFalse(data)
            return
        self.assertNotIn("excluded text", data)
        result = json.loads(data)
        self.assertIs(result["live"], False)
        return result

    def test_scope_and_authority(self):
        send = dict(kind="send", key=token(1), text=SAMPLE)
        self.chat(send, 409)  # History alone doesn't opt in.
        self.command(op="enable_replay")
        for name in ["Cookie", "X-AtomOS-CSRF", "X-AtomOS-Project", "X-AtomOS-User"]:
            self.chat(send, 403, **{name: "wrong"})
        for bad in [{"Origin": "https://outside.invalid"}, {"Content-Type": "text/plain"}]:
            with self.assertRaises((http.client.RemoteDisconnected, ConnectionResetError, ssl.SSLEOFError)):
                self.chat(send, **bad)
        for bad in [dict(send, id=self.other), dict(send, route="openai"), dict(send, text="x"*2049),
                    dict(kind="page", before=self.other+":1"), dict(op="list"), dict(kind="settle"),
                    b'{"kind":"page","kind":"send"}', b'{"kind":"page"}{}']:
            self.chat(bad, 409)
        self.assertEqual(len(self.call("page")["events"]), 1)
        origin = self.root / self.project / "origin.git"
        origin.rename(origin.with_name("moved"))
        self.chat(send, 409)
        self.assertEqual(self.sql("SELECT count(*) FROM replay_turn"), [(0,)])
        self.assertEqual(self.http("/logout", b"", **self.headers)[0], 200)
        self.chat(send, 403)

    def test_reconnect(self):
        self.command(op="enable_replay")
        self.assertIn('id="timeline"', self.http("/")[1])
        self.assertIn('fetch("/chat"', self.http("/owner.js")[1])
        self.assertIn("#timeline", self.http("/owner.css")[1])
        page = dict(kind="page")
        self.assertEqual(self.chat(page)["name"], "First")
        send = dict(kind="send", key=token(1), text=SAMPLE)
        self.assertEqual(self.chat(send)["state"], "completed")
        saved = self.chat(page)
        self.assertEqual(saved["events"], self.call("page")["events"])
        self.assertEqual([e["actor"] for e in saved["events"]], ["instance","owner","instance","provider"])
        answer = saved["events"][-1]
        self.assertEqual((answer["text"], answer["provider"], answer["simulated"], answer["verified"]),
                         ("5", "openai", True, False))
        held, usage = self.sql("SELECT held,usage FROM replay_turn")[0]
        self.assertEqual((held, json.loads(usage)), (1, dict(input=35, output=12, cached_input=10, reasoning_output=4)))
        self.stop(self.proc)
        self.start()
        self.chat(page, 403)
        self.login()
        self.assertEqual(self.chat(page), saved)
        self.assertEqual(self.chat(send)["state"], "duplicate")
        self.chat(dict(send, text="conflicting"), 409)
        self.assertEqual(self.chat(page), saved)
        self.assertEqual(self.chat(dict(send, key=token(2)))["state"], "blocked")
        self.assertEqual(self.sql("SELECT count(*),sum(held) FROM replay_turn"), [(1, 1)])
        self.assertEqual(self.chat(dict(send, key=token(3), text="<b>local</b>"))["state"], "completed")
        events = self.chat(page)["events"]
        self.assertEqual(events[-1]["provider"], "substitute")
        self.assertEqual(events[-3]["text"], "<b>local</b>")
        self.assertEqual(self.chat(dict(page, before=events[-3]["cursor"]))["events"], events[:-3])

    def test_lost_completion(self):
        self.command(op="enable_replay")
        self.sql("""CREATE TRIGGER interrupt BEFORE INSERT ON history WHEN new.kind='replay_suggestion'
                 BEGIN SELECT RAISE(ABORT,'interrupted'); END""")
        send = dict(kind="send", key=token(1), text=SAMPLE)
        self.chat(send, 409)
        self.sql("DROP TRIGGER interrupt")
        self.assertEqual(self.chat(send)["state"], "duplicate")
        self.assertEqual(self.chat(dict(kind="page"))["events"][-1]["kind"], "replay_started")
        self.assertEqual(self.sql("SELECT phase,held FROM replay_turn"), [("pending", 1)])


if __name__ == "__main__":
    unittest.main()
