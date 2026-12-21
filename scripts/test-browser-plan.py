"""Disposable HTTPS project and owner-process checks. No network provider or vault."""
import json
from pathlib import Path
import runpy
import subprocess
import unittest

fixtures = runpy.run_path(str(Path(__file__).with_name("test-offline-chat.py")))
token = fixtures["token"]
page = {"kind": "page"}
draft = dict(kind="prepare", key=token(31), text="Name one sample color.")
record = dict(response_id="r", created_id="r", message_id="m", item_id="m",
              model="gpt-6.3-astra", status="completed", role="assistant",
              kind="output_text", text="Azure", streamed_text="Azure", supplemental_events=1,
              usage=dict(input_tokens=4, output_tokens=2, total_tokens=6,
                         input_tokens_details=dict(cached_tokens=1),
                         output_tokens_details=dict(reasoning_tokens=0)))


class BrowserPlan(fixtures["Browser"]):
    def owner(self, action, ok=True, project=None):
        p = subprocess.run([self.projects_binary(), "--browser-turn", project or self.project],
                           cwd=self.root, env={}, timeout=5, capture_output=True, text=True,
                           input=json.dumps(action) + "\n")
        self.assertEqual(p.returncode == 0, ok, p.stderr)
        if ok:
            return json.loads(p.stdout)

    def prepare(self):
        self.command(op="enable_replay")
        self.assertEqual(self.chat(page)["browser_state"], "empty")
        self.assertEqual(self.chat(draft)["state"], "prepared")
        selected = self.owner(dict(kind="inspect"))
        self.assertEqual(selected["text"], draft["text"])
        return dict(kind="claim", binding=selected["binding"], approval="a"*64)

    def test_owner_boundary(self):
        claim = self.prepare()
        self.assertEqual(self.chat(draft)["state"], "prepared")
        self.chat(dict(draft, key=token(32)), 409)
        self.chat(dict(draft, text="changed"), 409)
        self.chat(dict(draft, id=self.other), 409)
        self.chat(claim, 409)
        self.chat(dict(kind="inspect"), 409)
        self.owner(claim, False, self.other)
        self.owner(dict(claim, binding="c"*64), False)
        self.assertEqual(len(self.chat(page)["events"]), 2)
        self.assertEqual(self.owner(claim)["state"], "claimed")
        self.owner(claim, False)
        finish = dict(claim, kind="finish", answer=record)
        self.chat(finish, 409)
        self.owner(dict(finish, approval="b"*64), False)
        self.owner(dict(finish, answer=dict(record, streamed_text="different")), False)
        self.assertEqual(self.chat(page)["browser_state"], "claimed")
        self.assertEqual(self.owner(finish)["state"], "answered")
        self.owner(finish, False)
        self.assertEqual(self.chat(draft)["state"], "answered")
        self.stop(self.proc)
        self.start()
        self.login()
        saved = self.chat(page)
        self.assertEqual(saved["browser_state"], "answered")
        _, source, answer = saved["events"]
        self.assertEqual((answer["kind"], answer["text"], answer["actor"], answer["verified"]),
                         ("browser_answer", "Azure", "provider", False))
        self.assertNotIn(claim["approval"], json.dumps(saved))
        self.assertEqual(self.sql("SELECT count(*) FROM replay_turn"), [(0,)])
        self.call("forget", target=source["cursor"], revision=1, key=token(33))
        self.assertNotIn("Azure", json.dumps(self.chat(page)))

    def test_failure_preserves_simulation(self):
        self.command(op="enable_replay")
        for text in ["x"*513, "two\nlines", " ", " padded", "bad\x1b"]:
            self.chat(dict(draft, text=text), 409)
        self.chat(dict(kind="send", key=token(55), text=fixtures["SAMPLE"]))
        old = self.sql("SELECT phase,held,usage FROM replay_turn")
        self.chat(draft)
        claim = dict(kind="claim", binding=self.owner(dict(kind="inspect"))["binding"], approval="b"*64)
        self.owner(claim)
        self.owner(dict(claim, kind="finish", answer=None))
        self.owner(claim, False)
        self.assertEqual(self.chat(page)["browser_state"], "interrupted")
        self.assertEqual(old, self.sql("SELECT phase,held,usage FROM replay_turn"))

    def test_obsolete(self):
        claim = self.prepare()
        target = self.chat(page)["events"][-1]["cursor"]
        self.call("correct", target=target, revision=1, key=token(34), text="New sample")
        self.owner(claim, False)
        self.assertEqual(self.chat(page)["browser_state"], "interrupted")


if __name__ == "__main__":
    unittest.main()
