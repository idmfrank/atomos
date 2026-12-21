"""Synthetic HTTPS to a single supervised SDK runtime. No real account or PAM."""
import json
import os
from pathlib import Path
import runpy
import shutil
import socket
import subprocess
import sys
import threading
import time
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
SOURCE = Path(os.environ["ATOMOS_PROJECTS_BIN"]).resolve(strict=True)
fixtures = runpy.run_path(str(HERE / "test-offline-chat.py"))
token = fixtures["token"]
SAMPLE = fixtures["SAMPLE"]
PAGE = {"kind": "page"}


def send(i, text=SAMPLE):
    return dict(kind="send", key=token(i), text=text, sdk=True)


class BrowserSDK(fixtures["Browser"]):
    def projects_binary(self):
        return self.app / "catalog"

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.app = Path(tmp.name)
        shutil.copy(SOURCE, self.projects_binary())
        super().setUp()
        self.address = str(self.app / "sdk.sock")
        self.listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.addCleanup(self.listener.close)
        self.listener.bind(self.address)
        self.listener.listen(2)

    def launch(self, broken=False):
        self.command(op="enable_replay")
        for name in ["offline-chat", "sdk-answer", "strict-json", "provider-failure", "proposal"]:
            shutil.copyfile(HERE / "auth" / (name + ".mjs"), self.app / (name + ".mjs"))
        (self.app / "node_modules").symlink_to(HERE / "auth/node_modules")
        stream = (HERE.parent / "crates/atomos-provider/fixtures/qualification.sse").read_bytes()
        if broken:
            stream = stream.replace(b'"total_tokens":47', b'"total_tokens":48')
        (self.app / "qualification.sse").write_bytes(stream)
        fd = self.listener.fileno()
        # Give Node only descriptor 3 and no ambient account or URL settings.
        launcher = ("import os,sys; os.dup2(int(sys.argv[1]),3); os.set_inheritable(3,True); "
                    "os.execv('/usr/bin/node',['node','--max-old-space-size=32','offline-chat.mjs'])")
        peer = subprocess.Popen([sys.executable, "-I", "-c", launcher, str(fd)],
                                pass_fds=(fd,), cwd=self.app, env={}, stdin=subprocess.DEVNULL,
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.addCleanup(self.stop, peer)
        return peer

    def process(self, mode="--sdk-once", project=None):
        child = subprocess.Popen([self.projects_binary(), mode, project or self.project],
                                 cwd=self.root, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                 stderr=subprocess.DEVNULL)
        self.addCleanup(self.stop, child)
        return child

    def work(self, ok=True, project=None):
        self.assertEqual(self.process(project=project).wait(timeout=6), 0 if ok else 1)

    def enqueue(self, request):
        self.assertEqual(self.chat(request)["state"], "queued")
        page = self.chat(PAGE)
        self.assertFalse(page["sdk_ready"])
        self.assertEqual(page["sdk_state"], "queued")
        self.assertEqual(page["events"][-1]["kind"], "replay_queued")

    def test_offline_sdk(self):
        peer = self.launch()
        self.assertTrue(self.chat(PAGE)["sdk_ready"])
        self.chat(dict(send(1), model="other"), 409)
        self.chat(dict(send(1), history=["ignored"]), 409)
        self.chat(dict(send(1), live=True), 409)
        self.chat(send(1), 403, **{"X-AtomOS-CSRF":"invalid"})
        self.assertEqual(self.sql("SELECT count(*) FROM replay_turn"), [(0,)])
        self.enqueue(send(1))
        self.work()
        page = self.chat(PAGE)
        self.assertFalse(page["sdk_ready"])
        answer = page["events"][-1]
        self.assertTrue(answer["sdk"] and answer["simulated"])
        self.assertFalse(answer["verified"])
        self.assertEqual(answer["simulated_usage"], {"input":35, "output":12})
        self.assertEqual(answer["text"], "5")
        self.stop(self.proc)
        self.start()
        self.login()
        self.assertEqual(self.chat(PAGE), page)
        self.assertEqual(self.chat(send(1))["state"], "duplicate")
        self.assertEqual(self.chat(send(2))["state"], "blocked")
        [(key, held, usage)] = self.sql("SELECT token,held,usage FROM replay_turn")
        self.assertTrue(held)
        self.assertEqual(json.loads(usage), dict(sdk=True, input=35, output=12,
                                                 cached_input=10, reasoning_output=4))
        # Explicit, independent fixture settlement. Never available over HTTP.
        self.command(op="replay", id=self.project, action=dict(kind="settle", key=key))
        self.assertTrue(self.chat(PAGE)["sdk_ready"])
        self.enqueue(send(3, "Summarize a synthetic task."))
        self.work()
        self.assertEqual(self.chat(PAGE)["events"][-1]["text"], "Offline SDK example. No action was taken.")
        self.assertIsNone(peer.poll())

    def test_only_selected_text_crosses_socket(self):
        self.command(op="enable_replay")
        self.call("post", key=token(7), text="private history")
        received = []

        def capture():
            self.listener.settimeout(4)
            with self.listener.accept()[0] as client, client.makefile("rb") as pipe:
                received.append(json.loads(pipe.read(4097)))
                client.sendall(b'{"text":"unverified"}')

        thread = threading.Thread(target=capture)
        thread.start()
        try:
            self.enqueue(send(1, "Sample only"))
            self.work()
        finally:
            thread.join(timeout=5)
        self.assertEqual(received, [dict(model="gpt-6.3-astra", store=False, stream=True,
                                        reasoning={"effort":"low"},
                                        input=[{"role":"user", "content":"Sample only"}])])
        self.assertEqual(self.sql("SELECT phase,held,usage FROM replay_turn"), [("interrupted",1,None)])

    def test_missing_peer(self):
        self.command(op="enable_replay")
        self.listener.close()
        self.enqueue(send(1))
        self.work()
        self.assertEqual(self.chat(send(1))["state"], "duplicate")
        self.assertEqual(self.sql("SELECT phase,held,usage FROM replay_turn"), [("interrupted",1,None)])
        self.assertFalse(self.chat(PAGE)["sdk_ready"])

    def test_invalid_usage(self):
        self.launch(broken=True)
        self.enqueue(send(1))
        self.work()
        self.assertEqual(self.chat(PAGE)["events"][-1]["kind"], "replay_interrupted")
        self.assertEqual(self.sql("SELECT held,usage FROM replay_turn"), [(1,None)])

    def test_interrupted_sdk_cannot_be_finished_by_legacy_replay(self):
        self.launch()
        self.sql("""CREATE TRIGGER lost BEFORE INSERT ON history WHEN new.kind='replay_suggestion'
                 BEGIN SELECT RAISE(ABORT,'stop'); END""")
        self.enqueue(send(1))
        self.work(ok=False)
        self.sql("DROP TRIGGER lost")
        [(key,)] = self.sql("SELECT token FROM replay_turn")
        self.command(op="replay", id=self.project, action=dict(kind="finish", key=key, outcome="complete"))
        self.assertEqual(self.chat(send(1))["state"], "duplicate")
        self.assertEqual(self.sql("SELECT phase,held,usage FROM replay_turn"), [("sdk_claimed",1,None)])
        self.assertEqual(self.chat(PAGE)["events"][-1]["kind"], "replay_started")

        self.work()
        self.assertEqual(self.sql("SELECT phase,held,usage FROM replay_turn"), [("interrupted",1,None)])
        self.assertEqual(self.chat(PAGE)["events"][-1]["kind"], "replay_interrupted")

    def test_atomic_admission(self):
        self.command(op="enable_replay")
        self.sql("""CREATE TRIGGER fail BEFORE INSERT ON history WHEN new.kind='replay_queued'
                 BEGIN SELECT RAISE(ABORT,'stop'); END""")
        before = self.chat(PAGE)
        self.chat(send(1), 409)
        self.assertEqual(self.chat(PAGE), before)
        self.assertEqual(self.sql("SELECT count(*) FROM replay_turn"), [(0,)])

    def test_disconnected_and_restart(self):
        self.launch()
        self.enqueue(send(1))
        self.assertEqual(self.chat(send(1))["state"], "duplicate")
        self.chat(send(1, "conflict"), 409)
        self.assertEqual(self.chat(send(2))["state"], "blocked")
        self.stop(self.proc)
        self.work(project=self.other)
        self.assertEqual(self.sql("SELECT phase,held FROM replay_turn"), [("sdk_queued",0)])
        self.work()
        self.work()
        self.start()
        self.login()
        self.assertEqual(self.chat(PAGE)["events"][-1]["text"], "5")
        self.assertEqual(self.chat(send(1))["state"], "duplicate")
        self.assertEqual(self.sql("SELECT count(*) FROM history WHERE kind='replay_suggestion'"), [(1,)])

    def test_lease_no_lock_during_socket_and_worker_loss(self):
        self.command(op="enable_replay")
        self.enqueue(send(1))
        active = self.process("--sdk-worker")
        self.listener.settimeout(4)
        with self.listener.accept()[0] as peer:
            self.assertTrue(peer.recv(4096))
            self.assertEqual(self.chat(PAGE)["sdk_state"], "running")
            self.work(ok=False)
            self.assertEqual(self.chat(dict(kind="send",key=token(9),text="local"))["state"],"completed")
            self.stop(active)
        self.work()
        self.assertEqual(self.sql("SELECT phase,held FROM replay_turn WHERE route='openai'"),
                         [("interrupted",1)])
        self.listener.settimeout(.1)
        with self.assertRaises(socket.timeout):
            self.listener.accept()

    def test_idle_worker_wakes_and_respects_pause(self):
        self.launch()
        self.enqueue(send(1))
        def signal(access):
            self.command(op="replay", id=self.project, action=dict(kind="recheck", access=access))
        signal("exhausted")
        self.work()
        self.assertEqual(self.chat(PAGE)["sdk_state"], "paused")
        self.assertEqual(self.sql("SELECT held FROM replay_turn"), [(0,)])
        child = self.process("--sdk-worker")
        time.sleep(.25)
        self.assertIsNone(child.poll())
        signal("eligible")
        deadline = time.monotonic()+5
        while self.sql("SELECT phase FROM replay_turn") != [("completed",)]:
            self.assertIsNone(child.poll())
            self.assertLess(time.monotonic(),deadline)
            time.sleep(.05)
        self.assertEqual(self.chat(PAGE)["events"][-1]["text"],"5")

    def test_obsolete_unsent_work(self):
        self.command(op="enable_replay")
        for i,expected in enumerate(["cancelled","stale","authorization"],start=1):
            self.enqueue(send(i))
            page=self.chat(PAGE)
            [(k,)]=self.sql("SELECT token FROM replay_turn WHERE phase='sdk_queued'")
            if i==1:
                self.command(op="replay",id=self.project,action=dict(kind="cancel",key=k))
            elif i==2:
                self.call("forget",target=page["events"][-1]["source"],revision=1,key=token(99))
            else:
                for access in ("revoked","eligible"):
                    self.command(op="replay",id=self.project,action=dict(kind="recheck",access=access))
            self.work()
            self.assertEqual(self.sql("SELECT phase,held FROM replay_turn ORDER BY rowid DESC LIMIT 1"),
                             [(expected,0)])
            self.assertEqual(self.sql("SELECT count(*) FROM sdk_review"), [(0,)])
        self.assertEqual(self.sql("SELECT count(*) FROM history WHERE kind='replay_started'"), [(0,)])


if __name__ == "__main__":
    unittest.main()
