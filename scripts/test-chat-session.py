"""HTTPS and private catalog controls. No provider connection or credential store."""
import json
from pathlib import Path
import runpy
import subprocess
import time
import unittest

base = runpy.run_path(str(Path(__file__).with_name("test-browser-plan.py")))
token, page, record = (base[k] for k in ("token", "page", "record"))
grant = "d" * 64


class Session(base["BrowserPlan"]):
    def control(self, action, ok=True, project=None):
        p = subprocess.run([self.projects_binary(), "--chat-session", project or self.project],
                           cwd=self.root, env={}, timeout=5, capture_output=True, text=True,
                           input=json.dumps(action) + "\n")
        self.assertEqual(p.returncode == 0, ok, p.stderr)
        if ok:
            return json.loads(p.stdout)

    def begin(self):
        claim = self.prepare()
        self.owner(claim)
        self.owner(dict(claim, kind="finish", answer=record))
        self.opening = dict(kind="open", grant=grant, approval=claim["approval"],
                            expires=int(time.time())+300, serial=0, limit=2)
        self.chat(self.opening, 409)
        self.control(self.opening, False, self.other)
        self.control(dict(self.opening, limit=33), False)
        self.control(dict(self.opening, expires=1), False)
        self.control(dict(self.opening, approval="0"*64), False)
        self.assertEqual(self.control(self.opening)["phase"], "ready")
        self.control(self.opening, False)
        return dict(kind="ask", grant=grant, key=token(70), text="Pick a second color.")

    def test_two_turns(self):
        ask = self.begin()
        self.chat(dict(ask, grant="f"*64), 409)
        self.chat(ask, 403, **{"X-AtomOS-CSRF": "wrong"})
        self.chat(dict(ask, text="x"*2049), 409)
        self.chat(dict(ask, role="assistant"), 409)
        for i in (0, 1):
            post = dict(ask, key=token(70+i), text="Color "+str(i))
            self.chat(post)
            self.chat(post)
            self.chat(dict(post, text="collision"), 409)
            self.chat(dict(post, key=token(81)), 409)
            pending = self.control(dict(kind="inspect"))
            self.assertEqual(pending["text"], post["text"])
            claim = dict(post, kind="claim", serial=i)
            self.chat(claim, 409)
            self.control(dict(claim, text="changed"), False)
            self.assertEqual(self.control(claim)["phase"], "sending")
            self.control(claim, False)
            finish = dict(kind="finish", grant=grant, serial=i+1, answer=record, paused=False)
            self.chat(finish, 409)
            self.control(dict(finish, serial=99), False)
            self.control(finish)
            self.control(finish, False)
            self.chat(post)
        self.chat(dict(ask, key=token(82)), 409)
        self.stop(self.proc)
        self.start()
        self.login()
        result = self.chat(page)
        self.assertEqual(result["chat_session"]["phase"], "closed")
        self.assertEqual(len(result["events"]), 7)
        self.assertTrue(all(e["kind"]=="browser_answer" for e in result["events"][4::2]))
        self.call("forget", target=result["events"][3]["cursor"], revision=1, key=token(89))
        self.assertTrue(all(e["forgotten"] for e in self.chat(page)["events"][4:7:2]))

    def test_revoke_pending_and_stale_tab(self):
        ask = self.begin()
        self.chat(ask)
        self.chat(dict(kind="stop_session", grant=grant))
        self.control(dict(ask, kind="claim", serial=0), False)
        self.control(dict(self.opening, grant="e"*64))
        self.chat(dict(ask, key=token(90)), 409)
        self.chat(dict(kind="stop_session", grant=grant), 409)
        self.assertEqual(self.chat(page)["chat_session"]["phase"], "ready")

    def test_stop_in_flight(self):
        ask = self.begin()
        self.chat(ask)
        self.control(dict(ask, kind="claim", serial=0))
        self.chat(dict(kind="stop_session", grant=grant))
        self.assertTrue(self.chat(page)["chat_session"]["stopped"])
        self.control(dict(self.opening, serial=1), False)
        self.control(dict(kind="finish", grant=grant, serial=1, answer=record, paused=False))
        self.assertEqual(self.chat(page)["chat_session"]["phase"], "closed")
        self.chat(dict(ask, key=token(77)), 409)

    def test_usage_pause(self):
        ask = self.begin()
        self.chat(ask)
        self.control(dict(ask, kind="claim", serial=0))
        self.control(dict(kind="finish", grant=grant, serial=1, answer=None, paused=True))
        self.assertEqual(self.chat(page)["chat_session"]["phase"], "paused")
        self.chat(dict(ask, key=token(77)), 409)
        self.assertEqual(len(self.chat(page)["events"]), 4)

    def test_correction_revokes(self):
        ask = self.begin()
        self.chat(ask)
        source = self.chat(page)["events"][-1]["cursor"]
        self.call("correct", target=source, revision=1, key=token(78), text="Changed")
        self.control(dict(ask, kind="claim", serial=0), False)
        self.assertEqual(self.chat(page)["chat_session"]["phase"], "closed")


if __name__ == "__main__":
    unittest.main()
