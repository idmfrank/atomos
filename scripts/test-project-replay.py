"""Offline project adapter checks. Each command runs in a new process."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import runpy
import unittest

helpers = runpy.run_path(str(Path(__file__).with_name("test-project-history.py")))
token = helpers["token"]
QUESTION = "Reply with only the digit for 2 + 3."


class Replay(unittest.TestCase):
    command = helpers["History"].command
    call = helpers["History"].call
    post = helpers["History"].post
    cursor = helpers["History"].cursor
    sql = helpers["History"].sql

    def setUp(self):
        helpers["History"].setUp(self)
        self.post(1, "excluded private history")
        self.post(2, QUESTION)
        self.other = self.command(op="create", key="b"*32, name="Other")["id"]
        self.post(3, QUESTION, project=self.other)
        self.action("status", key=token(8), ok=False)
        self.assertEqual(self.command(op="enable_replay"), {"state":"simulation_only", "live":False})
        self.sel = dict(key=token(8), source=self.cursor(3), revision=1, route="openai")
        self.second = dict(self.sel, key=token(9), source=f"{self.other}:2")

    def action(self, kind, project=None, ok=True, **fields):
        return self.command(ok, op="replay", id=project or self.project,
                            action=dict(kind=kind, **fields))

    def packet(self, selection=None, project=None):
        selection = selection or self.sel
        r = self.action("review", project, selection=selection)
        return dict(selection=selection, review=r["review"], access="eligible")

    def begin(self, **kw):
        return self.action("begin", **(kw or self.packet()))

    def finish(self, outcome="complete", key=None, **kw):
        return self.action("finish", key=key or token(8), outcome=outcome, **kw)

    def test_exact_projection_and_replacement_after_session_loss(self):
        p = self.action("review", selection=self.sel)["preview"]
        self.assertTrue(p["simulated"])
        self.assertFalse(p["live"])
        self.assertEqual(p["tools"], 0)
        self.assertEqual(p["request"], {
            "account":"fixture-plan", "destination":"https://api.openai.com/v1/responses",
            "body":{"model":"gpt-6.3-astra", "input":[{"role":"user","content":QUESTION}],
                    "store":False, "stream":True, "reasoning":{"effort":"low"}}})
        self.assertNotIn("excluded", json.dumps(p))
        r = self.begin()
        self.assertTrue(r["held"])
        self.assertIsNone(r["reported"])
        result = self.finish()
        self.assertEqual(result["reported"], dict(input=35, output=12, cached_input=10, reasoning_output=4))
        self.assertTrue(result["held"])
        self.assertEqual(self.call("page", query="5")["events"][0]["actor"], "provider")
        local = dict(self.sel, key=token(20), route="substitute")
        self.action("begin", **dict(self.packet(), selection=local), ok=False)
        self.begin(**self.packet(local))
        self.finish(key=token(20))
        replies = [e for e in self.call("page")["events"] if e["actor"]=="provider"]
        self.assertEqual([e["provider"] for e in replies], ["openai", "substitute"])
        for e in replies:
            self.assertTrue(e["simulated"])
            self.assertFalse(e["verified"])
            self.assertEqual(e["source"], self.cursor(3))
        self.assertEqual(self.sql("SELECT count(*) FROM replay_turn"), [(2,)])

    def test_invalid_access_and_unreviewed_fields(self):
        packet = self.packet()
        for access in ("changed_account", "unknown", "revoked", "exhausted", "unavailable"):
            self.assertEqual(self.begin(**dict(packet, access=access))["state"], "blocked")
        for field in ("url", "provider_handle", "credential", "tools", "verified", "account"):
            self.action("begin", **packet, **{field:"bad"}, ok=False)
        for change in (dict(key=token(9)), dict(route="substitute"), dict(source=self.cursor(2)),
                       dict(source=self.cursor(1)), dict(revision=2)):
            self.action("begin", **dict(packet, selection=dict(self.sel, **change)), ok=False)
        self.post(10, "x"*2049)
        self.action("review", selection=dict(self.sel, source=self.cursor(4)), ok=False)
        self.assertEqual(self.sql("SELECT count(*) FROM replay_turn"), [(0,)])
        self.assertEqual(len(self.call("page", query="excluded")["events"]), 1)

    def test_preflight_pause_survives_stale_claim_in_other_project(self):
        a, b = self.packet(), self.packet(self.second, self.other)
        self.assertEqual(self.begin(**dict(a, access="exhausted"))["reason"], "limit")
        self.assertEqual(self.action("begin", self.other, **b)["reason"], "limit")
        self.action("recheck", access="unknown")
        self.assertEqual(self.action("begin", self.other, **b)["reason"], "unknown")
        self.assertEqual(self.sql("SELECT count(*) FROM replay_turn"), [(0,)])
        self.assertEqual(self.action("recheck", access="eligible")["state"], "rechecked")
        self.assertEqual(self.action("begin", self.other, **b)["state"], "pending")
        self.action("recheck", access="eligible")
        self.assertEqual(self.begin(**a)["state"], "blocked")

    def test_concurrent_projects_share_one_hold(self):
        a, b = self.packet(), self.packet(self.second, self.other)
        with ThreadPoolExecutor(max_workers=2) as clients:
            calls = [clients.submit(self.action, "begin", id_, **packet)
                     for id_, packet in [(self.project, a), (self.other, b)]]
        self.assertEqual(sorted(f.result()["state"] for f in calls), ["blocked", "pending"])
        self.assertEqual(self.sql("SELECT sum(held) FROM replay_turn"), [(1,)])

    def test_hold_and_fixed_ceiling_across_restart(self):
        a, b = self.packet(), self.packet(self.second, self.other)
        self.assertEqual(self.begin(**a), self.begin(**a))
        self.assertEqual(self.command(op="enable_replay")["live"], False)
        self.assertEqual(self.action("begin", self.other, **b)["state"], "blocked")
        self.action("settle", key=token(8), ok=False)
        self.assertEqual(self.finish(), self.finish())
        self.assertEqual(self.action("begin", self.other, **b)["state"], "blocked")
        self.assertFalse(self.action("settle", key=token(8))["held"])
        self.assertEqual(self.action("begin", self.other, **b)["state"], "pending")
        self.finish(key=token(9), project=self.other)
        self.action("settle", self.other, key=token(9))
        self.assertEqual(self.begin(**self.packet(dict(self.sel, key=token(11))))["state"], "blocked")
        self.assertEqual(self.sql("SELECT count(*) FROM replay_event"), [(6,)])

    def test_cancel_and_late_settlement(self):
        self.begin()
        self.assertTrue(self.action("cancel", key=token(8))["held"])
        late = self.finish()
        self.assertEqual(late["state"], "cancelled")
        self.assertEqual(late["reported"]["output"], 12)
        self.assertTrue(late["held"])
        self.assertEqual(self.action("settle", key=token(8))["state"], "cancelled")
        self.assertFalse(self.finish()["held"])
        self.assertFalse(self.call("page", query="5")["events"])
        self.assertEqual(self.begin()["state"], "cancelled")

    def test_stale_after_correction_and_forget(self):
        packet = self.packet()
        self.call("correct", target=self.cursor(3), revision=1, key=token(40), text="replacement")
        self.action("begin", **packet, ok=False)
        self.begin(**self.packet(dict(self.sel, revision=2)))
        self.call("forget", target=self.cursor(3), revision=2, key=token(41))
        self.assertEqual(self.finish()["state"], "stale")
        self.assertFalse(self.call("page", query="5")["events"])
        self.assertTrue(self.finish()["held"])

    def test_invalidate_saved_reply_without_erasing_accounting(self):
        self.begin()
        self.finish()
        reply = self.call("page")["events"][-1]["cursor"]
        self.call("correct", target=reply, revision=1, text="verified", key=token(22), ok=False)
        self.action("review", selection=dict(self.sel, source=reply), ok=False)
        self.call("forget", target=self.cursor(3), revision=1, key=token(21))
        self.assertFalse(self.call("page", query="5")["events"])
        self.assertTrue(self.call("entry", cursor=reply)["events"][0]["forgotten"])
        self.assertTrue(self.action("status", key=token(8))["held"])
        self.assertEqual(self.sql("SELECT count(content_digest) FROM message_event WHERE project="
                                  "(SELECT project FROM replay_turn)"), [(1,)])

    def test_other_project_cannot_finish_or_see_a_turn(self):
        self.begin()
        self.finish(project=self.other, ok=False)
        self.action("cancel", self.other, key=token(8), ok=False)
        self.assertEqual(self.action("status", self.other, key=token(8)), {"state":"missing"})
        self.finish()
        self.assertEqual(self.call("page", project=self.other)["head"], f"{self.other}:2")
        origin = self.root / self.project / "origin.git"
        origin.rename(origin.with_name("lost"))
        self.action("status", key=token(8), ok=False)
        self.call("page", ok=False)

    def test_atomic_result_after_storage_failure(self):
        self.begin()
        self.sql("CREATE TRIGGER stop BEFORE INSERT ON message_event "
                 "BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.finish(ok=False)
        r = self.action("status", key=token(8))
        self.assertTrue(r["held"])
        self.assertEqual(r["state"], "pending")
        self.assertIsNone(r["reported"])
        self.assertEqual(self.sql("SELECT count(*) FROM replay_event"), [(1,)])
        self.sql("DROP TRIGGER stop")
        self.assertEqual(self.finish()["state"], "completed")
        self.assertEqual(len(self.call("page", query="5")["events"]), 1)

    def interrupted(self, outcome, state):
        self.begin()
        result = self.finish(outcome)
        self.assertEqual(result["state"], state)
        self.assertIsNone(result["reported"])
        self.assertTrue(result["held"])
        self.assertEqual(self.finish(), result)
        self.assertEqual(self.call("page")["events"][-1]["reason"], state)
        self.action("settle", key=token(8), ok=False)
        self.assertEqual(self.action("begin", self.other, **self.packet(self.second, self.other))["state"], "blocked")
        self.assertNotIn("provider", [e["actor"] for e in self.call("page")["events"]])

    def test_truncated_stream(self):
        self.interrupted("truncated", "interrupted")

    def test_tool_is_inert(self):
        self.interrupted("tool", "interrupted")

    def test_lost_account(self):
        self.interrupted("changed_account", "authorization")

    def test_revoked_while_pending_suppresses_text(self):
        self.begin()
        self.action("recheck", access="revoked")
        self.action("recheck", access="eligible")
        r = self.finish()
        self.assertEqual(r["state"], "authorization")
        self.assertTrue(r["held"])
        self.assertEqual(r["reported"]["input"], 35)
        self.assertFalse(self.call("page", query="5")["events"])

    def queue(self, access="exhausted", selection=None):
        return self.action("queue", **dict(self.packet(selection), access=access))

    def test_checkpoint_resumes_once_after_fresh_capacity(self):
        waiting = self.queue()
        self.assertEqual(waiting["state"], "waiting_usage")
        self.assertFalse(waiting["held"])
        self.assertEqual(waiting["reason"], "limit")
        self.assertEqual(self.call("page")["events"][-1]["kind"], "replay_waiting_usage")
        for access in ("unknown", "unavailable", "exhausted"):
            self.assertFalse(self.action("recheck", access=access)["resumed"])
            self.assertEqual(self.finish()["state"], "waiting_usage")
        self.assertEqual(self.begin(), waiting)
        other = self.packet(self.second, self.other)
        self.assertEqual(self.action("begin", self.other, **other)["state"], "blocked")
        local = dict(self.sel, route="substitute", key=token(20))
        self.begin(**self.packet(local))
        self.assertEqual(self.finish(key=token(20))["state"], "completed")
        self.assertFalse(self.action("recheck", self.other, access="eligible")["resumed"])
        self.assertEqual(self.begin()["reason"], "recheck_required")
        with ThreadPoolExecutor(max_workers=2) as clients:
            checks = [clients.submit(self.action, "recheck", access="eligible") for _ in range(2)]
        self.assertEqual(sum(c.result()["resumed"] for c in checks), 1)
        self.assertTrue(self.begin()["held"])
        self.assertEqual(self.finish()["state"], "completed")
        self.assertFalse(self.action("recheck", access="eligible")["resumed"])
        self.assertEqual(len(self.call("page", query="5")["events"]), 1)

    def test_cancelled_or_changed_wait_never_dispatches(self):
        self.queue()
        self.assertEqual(self.action("cancel", key=token(8))["state"], "cancelled")
        self.queue(selection=dict(self.sel, key=token(10)))
        self.call("correct", target=self.cursor(3), revision=1, key=token(40), text="updated")
        self.assertEqual(self.sql("SELECT proof FROM replay_checkpoint"), [("",)])
        self.assertFalse(self.action("recheck", access="eligible")["resumed"])
        self.assertEqual(self.action("status", key=token(10))["state"], "stale")
        self.assertEqual(self.action("status", key=token(8))["state"], "cancelled")
        self.assertEqual(self.sql("SELECT sum(held) FROM replay_turn"), [(0,)])

    def test_recheck_cannot_revive_revoked_or_modified_checkpoint(self):
        self.queue()
        self.action("recheck", access="changed_account")
        self.assertFalse(self.action("recheck", access="eligible")["resumed"])
        self.assertEqual(self.begin()["state"], "authorization")
        self.queue(selection=dict(self.sel, key=token(11)))
        self.sql("UPDATE replay_checkpoint SET proof='changed'")
        self.assertFalse(self.action("recheck", access="eligible")["resumed"])
        self.assertEqual(self.action("status", key=token(11))["state"], "stale")

    def test_failed_resume_commit_preserves_pause(self):
        waiting = self.queue()
        self.sql("CREATE TRIGGER stop BEFORE UPDATE ON replay_turn BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.action("recheck", access="eligible", ok=False)
        self.assertEqual(self.begin(), waiting)
        self.sql("DROP TRIGGER stop")
        self.assertTrue(self.action("recheck", access="eligible")["resumed"])

    def test_limit_after_send_keeps_hold_and_blocks_waiters(self):
        self.begin()
        self.assertEqual(self.finish("limit")["resume_blocked"], "unresolved_send")
        self.assertEqual(self.queue("eligible", dict(self.sel, key=token(11)))["reason"], "limit")
        self.assertFalse(self.action("recheck", access="eligible")["resumed"])
        self.assertEqual(self.action("status", key=token(11))["reason"], "shared_limit_or_hold")
        self.assertEqual(self.sql("SELECT sum(held) FROM replay_turn"), [(1,)])

    def test_exhausted(self):
        self.interrupted("limit", "limit")


if __name__ == "__main__":
    unittest.main()
