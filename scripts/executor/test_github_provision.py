"""Disposable, entirely offline proof of the remote creation boundary."""
import copy
import contextlib
import io
import sys
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from github_provision import GitHub, Ledger, Policy, Provisioner, Refused, main

KEY = "a" * 32
OTHER = "b" * 32
TIP = "1" * 40
POLICY = Policy("example-owner", 123, True)
SLUG = "new-project"


class Fake:
    def __init__(self):
        self.calls = []
        self.repo = None
        self.owner = {"login": POLICY.owner_login, "id": POLICY.owner_id}
        self.post_status = 201
        self.lose = False
        self.bad_ref = False
        self.repo_reads = 0
        self.fail_readback = False

    def request(self, method, path, body=None):
        self.calls.append((method, path, body))
        if path == "/user":
            return 200, self.owner
        if method == "POST":
            assert path == "/user/repos"
            if self.post_status != 201:
                return self.post_status, None
            self.repo = {"id": 456, "full_name": POLICY.owner_login + "/" + body["name"],
                         "owner": copy.copy(self.owner), "private": body["private"],
                         "visibility": "private", "description": body["description"],
                         "default_branch": "main"}
            if self.lose:
                raise TimeoutError
            return 201, copy.deepcopy(self.repo)
        if path.endswith("/git/ref/heads/main"):
            return (404, None) if self.bad_ref else (200, {
                "ref": "refs/heads/main", "object": {"type": "commit", "sha": TIP}})
        if self.repo is None:
            return 404, None
        if self.fail_readback:
            raise TimeoutError
        return 200, copy.deepcopy(self.repo)

    @property
    def posts(self):
        return [c for c in self.calls if c[0] == "POST"]


class TestProvision(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.ledger = Ledger(self.root)
        self.api = Fake()
        self.p = Provisioner(POLICY, self.ledger, self.api)

    def tearDown(self):
        self.ledger.close()
        self.tmp.cleanup()

    def test_create_private_main_remote_only(self):
        r = self.p.create(KEY, SLUG)
        self.assertEqual(r["state"], "verified")
        self.assertEqual(r["repository_id"], 456)
        self.assertEqual(r["tip"], TIP)
        self.assertEqual(r["default_branch"], "main")
        args = self.api.posts[0][2]
        self.assertEqual(set(args), {"name", "private", "auto_init", "description"})
        self.assertTrue(args["private"] and args["auto_init"])
        self.assertEqual(args["name"], SLUG)
        self.assertEqual({x.name for x in self.root.iterdir()}, {"repository-provision.db"})
        self.assertNotIn("credential", json.dumps(r))

    def test_duplicate_uses_same_receipt_no_http(self):
        r = self.p.create(KEY, SLUG)
        n = len(self.api.calls)
        self.assertEqual(self.p.create(KEY, SLUG), r)
        self.assertEqual(len(self.api.calls), n)

    def test_duplicate_after_reopen(self):
        first = self.p.create(KEY, SLUG)
        self.ledger.close()
        self.ledger = Ledger(self.root)
        p = Provisioner(POLICY, self.ledger, self.api)
        self.assertEqual(p.create(KEY, SLUG), first)
        self.assertEqual(len(self.api.posts), 1)

    def test_conflicting_id(self):
        self.p.create(KEY, SLUG)
        with self.assertRaises(Refused):
            self.p.create(KEY, "unrelated")
        self.assertEqual(len(self.api.posts), 1)

    def test_conflicting_slug(self):
        self.p.create(KEY, SLUG)
        with self.assertRaises(Refused):
            self.p.create(OTHER, SLUG)
        self.assertEqual(len(self.api.posts), 1)

    def test_invalid_slug(self):
        for s in ("../escape", "with space", "Foo", "a/b", "-bad", "bad-", "a"*65):
            with self.assertRaises(Refused):
                self.p.create(KEY, s)
        self.assertEqual(self.api.calls, [])

    def test_denied_policy(self):
        p = Provisioner(Policy(POLICY.owner_login, POLICY.owner_id, False), self.ledger, self.api)
        with self.assertRaises(Refused):
            p.create(KEY, SLUG)
        self.assertEqual(self.api.calls, [])
        self.assertEqual(self.ledger.receipt(KEY)["state"], "missing")

    def test_wrong_authenticated_owner(self):
        self.api.owner = {"login": "unexpected", "id": 5}
        self.assertEqual(self.p.create(KEY, SLUG)["state"], "blocked")
        self.assertEqual(self.api.posts, [])

    def test_existing_repo_never_adopted(self):
        self.api.repo = {"id": 999}
        self.assertEqual(self.p.create(KEY, SLUG)["state"], "conflict")
        self.assertEqual(self.api.posts, [])
        with self.assertRaises(Refused):
            self.p.reconcile(KEY)

    def test_creation_denied_not_retried(self):
        self.api.post_status = 403
        self.assertEqual(self.p.create(KEY, SLUG)["state"], "blocked")
        self.assertEqual(self.p.create(KEY, SLUG)["state"], "blocked")
        self.assertEqual(len(self.api.posts), 1)
        with self.assertRaises(Refused):
            self.p.reconcile(KEY)

    def test_invisible_collision(self):
        self.api.post_status = 422
        self.assertEqual(self.p.create(KEY, SLUG)["state"], "conflict")
        self.assertEqual(len(self.api.posts), 1)
        with self.assertRaises(Refused):
            self.p.reconcile(KEY)

    def test_ambiguous_response_reconcile_only(self):
        self.api.lose = True
        self.assertEqual(self.p.create(KEY, SLUG)["state"], "unknown")
        self.assertEqual(self.p.create(KEY, SLUG)["state"], "unknown")
        self.assertEqual(self.p.reconcile(KEY)["state"], "verified")
        self.assertEqual(len(self.api.posts), 1)

    def test_ambiguous_response_no_repo(self):
        self.api.post_status = 502
        self.assertEqual(self.p.create(KEY, SLUG)["state"], "unknown")
        self.assertEqual(self.p.reconcile(KEY)["state"], "unknown")
        self.assertEqual(len(self.api.posts), 1)

    def test_main_missing_holds(self):
        self.api.bad_ref = True
        self.assertEqual(self.p.create(KEY, SLUG)["state"], "unknown")
        self.assertEqual(self.p.reconcile(KEY)["state"], "unknown")
        self.api.bad_ref = False
        self.assertEqual(self.p.reconcile(KEY)["state"], "verified")
        self.assertEqual(len(self.api.posts), 1)

    def test_visibility_or_marker_or_default_changes_hold(self):
        for field,value in [("private", False), ("description", "other"), ("default_branch", "master")]:
            with self.subTest(field=field), tempfile.TemporaryDirectory() as d:
                ledger = Ledger(Path(d))
                try:
                    api = Fake()
                    api.lose = True
                    p = Provisioner(POLICY, ledger, api)
                    p.create(KEY, SLUG)
                    api.repo[field] = value
                    self.assertEqual(p.reconcile(KEY)["state"], "unknown")
                    self.assertEqual(len(api.posts), 1)
                finally:
                    ledger.close()

    def test_changed_repository_id_after_201_not_adopted(self):
        self.api.fail_readback = True
        self.assertEqual(self.p.create(KEY, SLUG)["state"], "unknown")
        self.api.fail_readback = False
        self.api.repo["id"] = 789
        self.assertEqual(self.p.reconcile(KEY)["state"], "unknown")
        self.assertEqual(len(self.api.posts), 1)

    def test_owner_mismatch_reconcile(self):
        self.api.lose = True
        self.p.create(KEY, SLUG)
        other = Provisioner(Policy("other-owner", 999, True), self.ledger, self.api)
        n = len(self.api.calls)
        with self.assertRaises(Refused):
            other.reconcile(KEY)
        self.assertEqual(len(self.api.calls), n)

    def test_claim_durable_before_post(self):
        old = self.api.request
        def assert_claim(method, path, body=None):
            if method == "POST":
                with sqlite_reader(self.root) as db:
                    row = db.execute("SELECT attempted,state FROM requests WHERE request_id=?", (KEY,)).fetchone()
                    self.assertEqual(tuple(row), (1, "sending"))
            return old(method, path, body)
        self.api.request = assert_claim
        self.assertEqual(self.p.create(KEY, SLUG)["state"], "verified")

    def test_status_missing_read_only(self):
        self.assertEqual(self.ledger.receipt(KEY)["state"], "missing")
        self.assertEqual(self.api.calls, [])

    def test_unsafe_state_dir_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            os.chmod(d, 0o755)
            with self.assertRaises(Refused):
                Ledger(d)

    def test_state_symlink_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "repository-provision.db").symlink_to(self.root / "repository-provision.db")
            with self.assertRaises(OSError):
                Ledger(root)


def sqlite_reader(root):
    import sqlite3
    return sqlite3.connect(root / "repository-provision.db")

class TestCLI(unittest.TestCase):
    def test_actual_cli_entrypoint_with_fake_transport(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            state = root / "state"
            state.mkdir(mode=0o700)
            policy = root / "policy.json"
            policy.write_text(json.dumps({"owner_login": POLICY.owner_login,
                                          "owner_id": POLICY.owner_id, "enabled": True}))
            policy.chmod(0o600)
            credential = root / "credential"
            credential.write_text("synthetic-not-a-real-token")
            credential.chmod(0o600)
            api = Fake()
            prefix = ["github_provision", "--policy", str(policy), "--state", str(state)]
            output = io.StringIO()
            with patch("github_provision.GitHub", return_value=api), patch.object(
                sys, "argv", prefix+["--credential", str(credential), "create", KEY, SLUG]
            ), contextlib.redirect_stdout(output):
                self.assertEqual(main(), 0)
            receipt = json.loads(output.getvalue())
            self.assertEqual(receipt["state"], "verified")
            self.assertNotIn("synthetic-not-a-real-token", output.getvalue())
            output = io.StringIO()
            with patch("github_provision.GitHub", side_effect=AssertionError("no network on status")), patch.object(
                sys, "argv", prefix+["status", KEY]
            ), contextlib.redirect_stdout(output):
                self.assertEqual(main(), 0)
            self.assertEqual(json.loads(output.getvalue()), receipt)
            self.assertEqual(len(api.posts), 1)
            self.assertEqual({p.name for p in state.iterdir()}, {"repository-provision.db"})


class TestTransport(unittest.TestCase):
    def test_fixed_host_and_no_redirect(self):
        with patch("github_provision.http.client.HTTPSConnection") as cls:
            conn = cls.return_value
            res = conn.getresponse.return_value
            res.status = 302
            res.read.return_value = b"redirect"
            self.assertEqual(GitHub("synthetic-token").request("GET", "/user"), (302, None))
            self.assertEqual(cls.call_args.args[0], "api.github.com")
            self.assertEqual(conn.request.call_count, 1)
            self.assertTrue(conn.close.called)

    def test_oversized_response_refused(self):
        with patch("github_provision.http.client.HTTPSConnection") as cls:
            res = cls.return_value.getresponse.return_value
            res.status = 200
            res.read.return_value = b"x" * 262145
            with self.assertRaises(Refused):
                GitHub("synthetic-token").request("GET", "/user")


if __name__ == "__main__":
    unittest.main()
