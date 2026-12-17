"""Offline design experiment. Synthetic events, identities and capacity only.

The only child is the reviewed qualification decoder. No provider process,
credentials, project store, command dispatcher or network client.
"""
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "crates/atomos-provider/fixtures/qualification.sse"
QUESTION = "Reply with only the digit for 2 + 3."
ROUTE = ("openai", "plan-a", "app-a")
LIMIT = "subscription_sharing_usage_limit_exceeded"
UNAVAILABLE = "subscription_sharing_usage_unavailable"


def direct(status, code=None, stream=b""):
    """Translate only known status/code pairs. The positive fixture is fixed."""
    if status != 200 or code is not None:
        return {
            (429, LIMIT): "limit",
            (503, UNAVAILABLE): "unavailable",
            (401, "subscription_sharing_invalid_user"): "auth",
            (403, "subscription_sharing_user_not_eligible"): "denied",
            (403, "chatpass_v2_scope_not_authorized"): "denied",
            (400, "subscription_sharing_unsupported_capability"): "unsupported",
        }.get((status, code), "unknown")
    binary = Path(os.environ["ATOMOS_QUALIFICATION_DECODER"])
    if not binary.is_absolute() or binary.name != "qualification-decode":
        raise ValueError("expected absolute path to the offline decoder")
    p = subprocess.run([binary], input=stream, capture_output=True, timeout=5, env={})
    if p.returncode == 0 and p.stdout == b"matched 35 12 10 4\n":
        return "answer"
    return "unknown"


def codex(events, thread, turn):
    """Replay a narrow projection of app-server events for one text item.

    This tests the decision boundary, not a general RPC parser. No approval
    response is sent. Reject unmodeled events and internal provider retries.
    """
    text = ""
    item = None
    terminal = None
    for method, params in events:
        if terminal or params.get("threadId") != thread:
            return "unknown"
        if method == "turn/completed":
            result = params["turn"]
            if result["id"] != turn:
                return "unknown"
            status = result["status"]
            if status == "completed" and text == "5" and not result.get("error"):
                terminal = "answer"
            elif status == "interrupted":
                terminal = "interrupted"
            elif status == "failed":
                info = (result.get("error") or {}).get("codexErrorInfo")
                terminal = "limit" if info == "usageLimitExceeded" else "unknown"
            else:
                return "unknown"
        elif params.get("turnId") != turn:
            return "unknown"
        elif method == "item/agentMessage/delta":
            if not params.get("itemId") or item not in (None, params["itemId"]):
                return "unknown"
            item = params["itemId"]
            text += params["delta"]
        elif method == "thread/tokenUsage/updated":
            continue  # Neither a terminal event nor proof of headroom.
        else:
            return "blocked"
    return terminal or "unknown"


class Replay:
    """Record the minimal input that would cross the adapter boundary."""

    def __init__(self, route, handle=None):
        self.route = route
        self.handle = handle
        self.requests = []

    def start(self, context):
        self.requests.append((self.handle, context))


class Substitute(Replay):
    """Deterministic independent adapter with no thread or external effect."""

    def answer(self):
        return "answer" if self.requests == [(None, QUESTION)] else "unknown"


class Trial:
    """One local task per project. Both projects share one account ceiling.

    Use the conservative account-wide pause when a limit's scope is unknown.
    One synthetic permit represents a fresh, enforceable decision for one
    call. Neither actual OpenAI route is assumed to supply such a permit.
    """

    def __init__(self, path):
        self.db = sqlite3.connect(path, isolation_level="IMMEDIATE", timeout=2)
        self.db.row_factory = sqlite3.Row
        self.db.executescript("""
            CREATE TABLE IF NOT EXISTS gate(
                id INTEGER PRIMARY KEY, epoch INTEGER, state TEXT, active TEXT);
            INSERT OR IGNORE INTO gate VALUES(1,0,'unknown',NULL);
            CREATE TABLE IF NOT EXISTS tasks(
                project TEXT PRIMARY KEY, state TEXT, attempt INTEGER,
                next_step INTEGER, hold INTEGER, actor TEXT, result TEXT);
            CREATE TABLE IF NOT EXISTS history(
                project TEXT, actor TEXT, body TEXT, disclosed INTEGER);
        """)

    def seed(self, project):
        with self.db:
            self.db.execute("INSERT INTO tasks VALUES(?,'ready',0,2,0,NULL,NULL)", (project,))
            self.db.executemany("INSERT INTO history VALUES(?,?,?,?)", [
                (project, "instance", "First step already applied", 0),
                (project, "owner", QUESTION, 1),
            ])

    def task(self, project):
        return self.db.execute("SELECT * FROM tasks WHERE project=?", (project,)).fetchone()

    def gate(self):
        return self.db.execute("SELECT * FROM gate WHERE id=1").fetchone()

    def admit(self, project, adapter, *, permit, grant=ROUTE, bound=True,
              policy=True, reconciled=True, now=1):
        # A permit is single use and tied to the exact route and epoch.
        with self.db:
            self.db.execute("BEGIN IMMEDIATE")
            g, t = self.gate(), self.task(project)
            if (not bound or not policy or not reconciled or not adapter or
                    adapter.route != grant or grant[1:] != ROUTE[1:] or
                    not isinstance(permit, tuple) or len(permit) != 4 or
                    permit[:3] != (grant, g["epoch"], "confirmed") or
                    type(permit[3]) is not int or not 0 <= now < permit[3] or
                    g["active"] or g["state"] in ("auth", "denied", "unknown_send") or
                    t["state"] not in ("ready", "limit", "unavailable") or t["hold"]):
                return None
            rows = self.db.execute(
                "SELECT body FROM history WHERE project=? AND disclosed=1 ORDER BY rowid DESC LIMIT 1",
                (project,)).fetchall()
            if not rows or len(rows[0][0].encode()) > 128:
                return None
            attempt = g["epoch"] + 1
            self.db.execute("UPDATE gate SET epoch=?,state='inflight',active=?", (attempt, project))
            self.db.execute("""UPDATE tasks SET state='inflight',attempt=?,hold=1,actor=?
                               WHERE project=?""", (attempt, grant[0], project))
        adapter.start(rows[0][0])
        return attempt

    def finish(self, project, attempt, event, *, settled=False):
        with self.db:
            self.db.execute("BEGIN IMMEDIATE")
            t = self.task(project)
            if (t["attempt"] != attempt or t["state"] != "inflight" or
                    self.gate()["active"] != project):
                return False
            # Terminal output is not authoritative settlement. Only the
            # independent fixture oracle can settle a possible send.
            known = event in ("answer", "limit", "unavailable", "auth", "denied")
            hold = int(not (known and settled))
            deliver = event == "answer" and not hold
            state = event if known else "unknown_send"
            if deliver:
                state = "done"
            elif event == "cancel":
                state = "cancelled"
            elif event == "answer":
                state = "unknown_send"
            reason = state
            if hold and event not in ("auth", "denied"):
                reason = "unknown_send"
            self.db.execute("UPDATE gate SET active=NULL,state=?,epoch=epoch+1", (reason,))
            self.db.execute("""UPDATE tasks SET state=?,hold=?,next_step=next_step+?,result=?
                               WHERE project=?""",
                            (state, hold, int(deliver), "5" if deliver else None, project))
            if deliver:
                self.db.execute("INSERT INTO history VALUES(?,?,?,0)", (project, t["actor"], "5"))
            return True

    def cancel_waiting(self, project):
        with self.db:
            self.db.execute("""UPDATE tasks SET state='cancelled'
                               WHERE project=? AND state IN ('limit','unavailable')""", (project,))

    def recover(self):
        pending = self.gate()["active"]
        if pending:
            self.finish(pending, self.task(pending)["attempt"], "unknown")


def permit(trial, route=ROUTE):
    return (route, trial.gate()["epoch"], "confirmed", 10)


def delta():
    return ("item/agentMessage/delta",
            dict(threadId="thread", turnId="turn", itemId="message", delta="5"))


def end(status, **fields):
    return ("turn/completed", dict(threadId="thread", turn=dict(id="turn", status=status, **fields)))


class ProviderAccess(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name) / "trial.sqlite"
        self.t = Trial(self.path)
        self.addCleanup(lambda: self.t.db.close())
        for project in ("a", "b"):
            self.t.seed(project)
        self.ai = Replay(ROUTE, "private-handle")

    def restart(self):
        self.t.db.close()
        self.t = Trial(self.path)
        self.t.recover()

    def test_direct_requires_complete_stream_and_usage(self):
        # The repository fixture lacks the final blank SSE line by design.
        raw = FIXTURE.read_bytes()
        self.assertEqual(direct(200, stream=raw), "unknown")
        self.assertEqual(direct(200, stream=raw + b"\n"), "answer")
        self.assertEqual(direct(200, stream=raw.replace(b'"total_tokens":47', b'"total_tokens":9')
                                + b"\n"), "unknown")

    def test_distinct_failure_classes(self):
        cases = [
            (429, LIMIT, "limit"), (429, None, "unknown"), (500, LIMIT, "unknown"),
            (401, "subscription_sharing_invalid_user", "auth"),
            (403, "subscription_sharing_user_not_eligible", "denied"),
            (403, "chatpass_v2_scope_not_authorized", "denied"),
            (503, UNAVAILABLE, "unavailable"),
            (400, "subscription_sharing_unsupported_capability", "unsupported"),
        ]
        for status, code, expected in cases:
            with self.subTest(status=status, code=code):
                self.assertEqual(direct(status, code), expected)

    def test_turn_completion_and_attribution(self):
        events = [delta(), end("completed")]
        self.assertEqual(codex(events, "thread", "turn"), "answer")
        self.assertEqual(codex(events, "foreign", "turn"), "unknown")
        self.assertEqual(codex(events, "thread", "old"), "unknown")
        self.assertEqual(codex(events + [delta()], "thread", "turn"), "unknown")
        usage = ("thread/tokenUsage/updated", dict(threadId="thread", turnId="turn"))
        self.assertEqual(codex([delta(), usage], "thread", "turn"), "unknown")
        self.assertEqual(codex([delta(), end("interrupted")], "thread", "turn"), "interrupted")
        failed = end("failed", error={"codexErrorInfo": "usageLimitExceeded"})
        self.assertEqual(codex([delta(), failed], "thread", "turn"), "limit")

    def test_no_approval_or_automatic_retry(self):
        for method in ("item/commandExecution/requestApproval", "item/fileChange/requestApproval",
                       "item/tool/call", "error", "unexpected"):
            event = (method, dict(threadId="thread", turnId="turn", willRetry=True))
            self.assertEqual(codex([event, delta(), end("completed")], "thread", "turn"), "blocked")

    def test_loss_and_switch_keep_history_with_bounded_disclosure(self):
        self.ai.handle = None
        self.t.db.execute("INSERT INTO history VALUES('b','owner','another project',1)")
        self.t.db.commit()
        substitute = Substitute(("fixture", *ROUTE[1:]))
        for adapter in (self.ai, substitute):
            current = permit(self.t, adapter.route)
            if adapter is substitute:
                self.assertIsNone(self.t.admit("a", adapter, permit=current))
            attempt = self.t.admit("a", adapter, permit=current, grant=adapter.route)
            self.assertIsNotNone(attempt)
            self.assertEqual(adapter.requests, [(None, QUESTION)])
            if adapter is self.ai:
                answer = codex([delta(), end("completed")], "thread", "turn")
            else:
                answer = adapter.answer()
            self.assertTrue(self.t.finish("a", attempt, answer, settled=True))
            self.assertEqual(self.t.task("a")["result"], "5")
            if adapter is self.ai:
                # New owner turn in the same local history.
                self.t.db.execute("UPDATE tasks SET state='ready',result=NULL WHERE project='a'")
                self.t.db.execute("INSERT INTO history VALUES('a','owner',?,1)", (QUESTION,))
                self.t.db.commit()
        self.restart()
        rows = self.t.db.execute("SELECT actor FROM history WHERE project='a' ORDER BY rowid")
        self.assertEqual([row[0] for row in rows], ["instance", "owner", "openai", "owner", "fixture"])

    def test_cancel_while_paused_cannot_revive(self):
        attempt = self.t.admit("a", self.ai, permit=permit(self.t))
        self.t.finish("a", attempt, direct(429, LIMIT), settled=True)
        self.t.cancel_waiting("a")
        self.restart()
        self.assertIsNone(self.t.admit("a", self.ai, permit=permit(self.t)))
        self.assertEqual(self.t.task("a")["state"], "cancelled")
        self.assertEqual(len(self.ai.requests), 1)

    def test_limit_alone_does_not_settle(self):
        attempt = self.t.admit("a", self.ai, permit=permit(self.t))
        self.t.finish("a", attempt, direct(429, LIMIT))
        self.restart()
        self.assertEqual(self.t.task("a")["state"], "limit")
        self.assertEqual(self.t.task("a")["hold"], 1)
        self.assertIsNone(self.t.admit("b", self.ai, permit=permit(self.t)))

    def test_invalid_capacity_binding_or_expiry(self):
        token = permit(self.t)
        for adapter in (Replay(("openai", "other", "app-a")), Replay(("openai", "plan-a", "other"))):
            self.assertIsNone(self.t.admit("a", adapter, permit=permit(self.t, adapter.route),
                                           grant=adapter.route))
            self.assertEqual(adapter.requests, [])
        self.assertIsNone(self.t.admit("a", self.ai, permit=token, now=10))
        self.assertEqual(self.ai.requests, [])

    def test_single_use_evidence_does_not_authorize_a_second_project(self):
        fresh = permit(self.t)
        attempt = self.t.admit("a", self.ai, permit=fresh)
        result = direct(200, stream=FIXTURE.read_bytes() + b"\n")
        self.assertTrue(self.t.finish("a", attempt, result, settled=True))
        self.assertIsNone(self.t.admit("b", self.ai, permit=fresh))
        self.assertEqual(self.t.task("a")["result"], "5")
        self.assertEqual(self.t.task("b")["state"], "ready")
        self.assertEqual(len(self.ai.requests), 1)

    def test_offline_or_unenforceable_keeps_local_access(self):
        self.assertIsNone(self.t.admit("a", None, permit=permit(self.t)))
        self.assertIsNone(self.t.admit("a", self.ai, permit=permit(self.t), bound=False))
        self.assertIsNone(self.t.admit("a", self.ai, permit=permit(self.t), grant=("other",)))
        with self.t.db:
            self.t.db.execute("INSERT INTO history VALUES('a','owner',?,1)", ("x"*129,))
        self.assertIsNone(self.t.admit("a", self.ai, permit=permit(self.t)))
        self.assertEqual(self.ai.requests, [])
        local = self.t.db.execute("SELECT body FROM history WHERE project=? AND body LIKE ?",
                                  ("a", "%step%")).fetchall()
        self.assertEqual([r[0] for r in local], ["First step already applied"])

    def test_shared_pause_survives_restart_and_safe_resume(self):
        old = permit(self.t)
        attempt = self.t.admit("a", self.ai, permit=old)
        peer = Trial(self.path)
        self.addCleanup(peer.db.close)
        self.assertIsNone(peer.admit("b", self.ai, permit=permit(peer)))
        self.assertTrue(self.t.finish("a", attempt, direct(429, LIMIT), settled=True))
        self.assertIsNone(peer.gate()["active"])
        self.assertEqual(peer.gate()["state"], "limit")
        self.restart()
        self.assertEqual(self.t.task("a")["next_step"], 2)
        for evidence in (None, old, "timer", "catalog", "token-count", "credits",
                         permit(self.t, ("openai", "another", "app-a"))):
            for project in ("a", "b"):
                self.assertIsNone(self.t.admit(project, self.ai, permit=evidence))
        fresh = permit(self.t)
        for field in ("policy", "bound", "reconciled"):
            self.assertIsNone(self.t.admit("a", self.ai, permit=fresh, **{field: False}))
        self.assertEqual(len(self.ai.requests), 1)
        resumed = self.t.admit("a", self.ai, permit=fresh)
        self.assertIsNotNone(resumed)
        self.assertFalse(self.t.finish("a", attempt, "answer", settled=True))
        self.assertTrue(self.t.finish("a", resumed, "answer", settled=True))
        self.assertEqual(self.t.task("a")["next_step"], 3)
        self.assertIsNone(peer.admit("b", self.ai, permit=fresh))
        self.assertEqual(len(self.ai.requests), 2)

    def test_revoked_access_blocks_even_fresh_capacity(self):
        attempt = self.t.admit("a", self.ai, permit=permit(self.t))
        self.t.finish("a", attempt, direct(401, "subscription_sharing_invalid_user"), settled=True)
        self.restart()
        self.assertEqual(self.t.gate()["state"], "auth")
        self.assertIsNone(self.t.admit("b", self.ai, permit=permit(self.t)))
        self.assertEqual(len(self.ai.requests), 1)

    def test_unavailable_is_not_exhaustion(self):
        attempt = self.t.admit("a", self.ai, permit=permit(self.t))
        self.t.finish("a", attempt, direct(503, UNAVAILABLE), settled=True)
        self.assertEqual(self.t.gate()["state"], "unavailable")
        self.assertIsNone(self.t.admit("a", self.ai, permit=None))

    def test_cancellation_suppresses_late_delivery(self):
        attempt = self.t.admit("a", self.ai, permit=permit(self.t))
        self.assertTrue(self.t.finish("a", attempt, "cancel"))
        self.restart()
        self.assertFalse(self.t.finish("a", attempt, "answer", settled=True))
        self.assertEqual(self.t.task("a")["state"], "cancelled")
        self.assertIsNone(self.t.task("a")["result"])
        self.assertEqual(self.t.task("a")["hold"], 1)
        self.assertIsNone(self.t.admit("a", self.ai, permit=permit(self.t)))

    def test_disconnect_keeps_unknown_send(self):
        self.t.admit("a", self.ai, permit=permit(self.t))
        self.restart()
        self.assertEqual(self.t.task("a")["hold"], 1)
        self.assertEqual(self.t.gate()["state"], "unknown_send")
        for project in ("a", "b"):
            self.assertIsNone(self.t.admit(project, self.ai, permit=permit(self.t)))
        self.assertEqual(len(self.ai.requests), 1)

    def test_completed_text_is_not_settlement(self):
        attempt = self.t.admit("a", self.ai, permit=permit(self.t))
        self.t.finish("a", attempt, codex([delta(), end("completed")], "thread", "turn"))
        self.assertIsNone(self.t.task("a")["result"])
        self.assertEqual(self.t.task("a")["hold"], 1)


if __name__ == "__main__":
    unittest.main()
