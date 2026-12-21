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

    def test_offline_sdk(self):
        peer = self.launch()
        self.assertTrue(self.chat(PAGE)["sdk_ready"])
        self.chat(dict(send(1), model="other"), 409)
        self.chat(dict(send(1), history=["ignored"]), 409)
        self.chat(dict(send(1), live=True), 409)
        self.chat(send(1), 403, **{"X-AtomOS-CSRF":"invalid"})
        self.assertEqual(self.sql("SELECT count(*) FROM replay_turn"), [(0,)])
        self.assertEqual(self.chat(send(1))["state"], "completed")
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
        self.assertEqual(self.chat(send(3, "Summarize a synthetic task."))["state"], "completed")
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
            self.assertEqual(self.chat(send(1, "Sample only"))["state"], "interrupted")
        finally:
            thread.join(timeout=5)
        self.assertEqual(received, [dict(model="gpt-6.3-astra", store=False, stream=True,
                                        reasoning={"effort":"low"},
                                        input=[{"role":"user", "content":"Sample only"}])])
        self.assertEqual(self.sql("SELECT phase,held,usage FROM replay_turn"), [("interrupted",1,None)])

    def test_missing_peer(self):
        self.command(op="enable_replay")
        self.listener.close()
        self.assertEqual(self.chat(send(1))["state"], "interrupted")
        self.assertEqual(self.chat(send(1))["state"], "duplicate")
        self.assertEqual(self.sql("SELECT phase,held,usage FROM replay_turn"), [("interrupted",1,None)])
        self.assertFalse(self.chat(PAGE)["sdk_ready"])

    def test_invalid_usage(self):
        self.launch(broken=True)
        self.assertEqual(self.chat(send(1))["state"], "interrupted")
        self.assertEqual(self.chat(PAGE)["events"][-1]["kind"], "replay_interrupted")
        self.assertEqual(self.sql("SELECT held,usage FROM replay_turn"), [(1,None)])

    def test_interrupted_sdk_cannot_be_finished_by_legacy_replay(self):
        self.launch()
        self.sql("""CREATE TRIGGER lost BEFORE INSERT ON history WHEN new.kind='replay_suggestion'
                 BEGIN SELECT RAISE(ABORT,'stop'); END""")
        self.chat(send(1), 409)
        self.sql("DROP TRIGGER lost")
        [(key,)] = self.sql("SELECT token FROM replay_turn")
        self.command(op="replay", id=self.project, action=dict(kind="finish", key=key, outcome="complete"))
        self.assertEqual(self.chat(send(1))["state"], "duplicate")
        self.assertEqual(self.sql("SELECT phase,held,usage FROM replay_turn"), [("sdk_pending",1,None)])
        self.assertEqual(self.chat(PAGE)["events"][-1]["kind"], "replay_started")


if __name__ == "__main__":
    unittest.main()
