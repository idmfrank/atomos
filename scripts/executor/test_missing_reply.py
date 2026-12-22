"""Exercise local denial, closed pipes and uncertain project outcomes without a provider."""
import http.client
import http.server
import io
import json
from pathlib import Path
import sys
import threading
import time
import unittest
from contextlib import redirect_stderr, redirect_stdout
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
from project_task import exchange, report_failure
from test_offline import Bridge


class Responses(unittest.TestCase):
    def test_bridge_never_fabricates_a_completion(self):
        cases = ["", "\n", "private_detail\n", "[]\n", "{}\n", "x" * 32769 + "\n",
                 '{"state":"ready"}\n', '{"state":"ready","text":"sensitive","usage":{}}\n',
                 '{"state":"ready","text":"ok","usage":{"input":1,"output":1},"ledger":"settled"}']
        for reply in cases + ['{"state":"denied"}\n']:
            with self.subTest(size=len(reply)), http.server.HTTPServer(("127.0.0.1", 0), Bridge) as server:
                server.capability = "local-fixture"
                server.single, server.attempted, server.ledger = True, False, []
                server.account = SimpleNamespace(stdin=io.StringIO(), stdout=io.StringIO(reply))
                errors = io.StringIO()
                with redirect_stderr(errors):
                    for expected in (403 if "denied" in reply else 502, 403):
                        thread = threading.Thread(target=server.handle_request, daemon=True)
                        thread.start()
                        conn = http.client.HTTPConnection(*server.server_address, timeout=4)
                        try:
                            conn.request("POST", "/v1/responses", b"{}", {
                                "Authorization": "Bearer local-fixture", "originator": "AtomOS"})
                            response = conn.getresponse()
                            self.assertEqual(response.status, expected)
                            content = response.read()
                            self.assertNotIn(b"private_detail", content)
                            self.assertNotIn(b"response.completed", content)
                        finally:
                            conn.close()
                            thread.join(5)
                self.assertEqual(errors.getvalue(), "")
                self.assertEqual(server.ledger, [])
                self.assertEqual(len(server.account.stdin.getvalue().splitlines()), 1)

    def test_owner_diagnostic_is_bounded(self):
        out = io.StringIO()
        with redirect_stdout(out):
            report_failure({})
            report_failure(dict(diagnostic=dict(reason="private_detail", events_seen=1026)))
            report_failure(dict(diagnostic=dict(reason="body", events_seen=True)))
        self.assertEqual(out.getvalue().splitlines(), [
            "No verified reply. unconfirmed SDK events seen unknown",
            "No verified reply. body SDK events seen unknown"])

    def test_claim_with_no_answer_closes_once(self):
        scope = dict(project="a"*32, task="b"*64, serial=1, prompt="A private test prompt")
        terms = dict(project=scope["project"], task=scope["task"], serial=1,
                     body=dict(model="gpt-6.3-astra",stream=True,store=False,reasoning=dict(effort="low"),
                               input=[dict(role="user",content=scope["prompt"])]),
                     decision="a"*64, policy="codex-project-once-v1", route="chatgpt_plan",
                     deadline_ms=30000, response_byte_limit=262144, expires=time.time()+90,
                     method="POST", destination="https://api.openai.com/v1/responses", max_requests=1,
                     provider_output_token_cap=None, app_credits=False, app_limit_below_100_percent=True,
                     tools=0, redirects=0, retries=0, incremental_spend=0, prior_calls=0,
                     prior_retained_units=0, aggregate_calls=1, reserved_units=1050000,
                     aggregate_planning_units=1050000)
        for tail in (b"", b"invalid\n", b'{"project":null}\n', b'{"project":{}}\n', None):
            with self.subTest(missing=tail is not None):
                calls = []
                def control(frame):
                    calls.append(frame)
                    return dict(state="closed") if frame["kind"] == "settle" else scope

                receipt = dict(state="closed", outcome="unknown", usage=None, authorized_requests=0,
                               diagnostic=dict(reason="event_limit", events_seen=1025))
                reply = json.dumps(dict(project=dict(receipt=receipt, text=None))).encode()+b"\n"
                child = SimpleNamespace(stdin=io.BytesIO(), wait=lambda timeout: 0,
                    stdout=io.BytesIO(json.dumps(dict(review=terms)).encode()+b"\n"+
                                      (reply if tail is None else tail)))
                peer = SimpleNamespace(stdin=io.BytesIO(), stdout=io.BytesIO(b"{}\n"))
                secret, out = bytearray(b"disposable test secret"), io.StringIO()
                with redirect_stdout(out):
                    state = exchange(child, peer, secret, lambda: True, lambda _: True, control,
                                     scope, simulated=True)
                self.assertEqual(state, "closed")
                self.assertFalse(any(secret))
                self.assertEqual([c["kind"] for c in calls], ["disclosure", "authorize", "recheck", "settle"])
                self.assertEqual(calls[-1]["outcome"], "unknown")
                self.assertNotIn("text", calls[-1])
                self.assertEqual(json.loads(peer.stdin.getvalue().splitlines()[-1]), {"state":"denied"})
                self.assertIn("event_limit SDK events seen 1025" if tail is None else "Usage unknown", out.getvalue())


if __name__ == "__main__":
    unittest.main()
