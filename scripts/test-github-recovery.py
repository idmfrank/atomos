"""Independent work-queue failure and recovery cases with disposable grants."""
import json
import os
from pathlib import Path
import runpy
import tempfile
import time
import unittest
from unittest.mock import patch

from cryptography.hazmat.primitives.asymmetric import rsa
from cryptography.hazmat.primitives import serialization as ser

suite = runpy.run_path(str(Path(__file__).with_name("test-github-work.py")))
work, Git, RULE, key = (suite[k] for k in ("work", "Git", "RULE", "key"))
pub = rsa.generate_private_key(public_exponent=65537, key_size=2048).public_key().public_bytes(
    ser.Encoding.PEM, ser.PublicFormat.SubjectPublicKeyInfo).decode()


class Recovery(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.config = self.root / "grant"
        self.cache = self.root / "cache"
        self.cache.mkdir(mode=0o700)
        self.github = Git()
        self.rule = RULE
        self.configure()
        self.open()

    def configure(self):
        t = int(time.time())
        self.config.write_text(json.dumps(dict(
            github_work=self.rule, provision="sample", subject="owner", client_id="test",
            issuer="https://identity.example.org/", resource="https://resource.example.org/mcp",
            kid="fixture", public_key=pub, valid_from=t-1, revoked=[], planning=True,
            intake="Assistant", task_controls=True, grant=dict(anchor=key(5), expires_at=t+1800,
            renewable=True, selection="active_with_progress"))))
        self.stamp = work.access(self.config)[1]

    def open(self):
        self.db = work.journal(self.root)
        self.addCleanup(self.db.close)

    def call(self, name, n=0, **args):
        msg = dict(operation=dict(name=name, **args), request_id=key(n),
                   expires=work.now()+400, policy_sha256=self.stamp)
        return work.intake(self.db, self.config, self.cache, msg)

    def run_one(self, infer=None):
        work.cycle(self.db, self.config, self.cache, lambda r,w:self.github, infer)

    def status(self):
        return self.call(work.STATUS, job_id=key(1))

    def submit(self, **kwargs):
        req = dict(repository=RULE["repository"], kind="issue", number=1, goal="Update sample",
                   file="README.md", mode="implement", expected="new text", draft=True)
        self.call(work.SUBMIT, 1, **(req | kwargs))
        self.run_one()

    def approve(self):
        self.call(work.APPROVE, 2, job_id=key(1), review=self.status()["review"], confirmed=True)

    def reserve(self):
        self.call(work.RELEASE, 3, job_id=key(1), review=self.status()["review"],
                  owner_confirmed=True, included_only=True)

    def test_private_permission_and_immutable_identity(self):
        self.github.private = False
        self.submit()
        self.assertEqual(self.status()["state"], "failed")
        with self.assertRaises(work.Refused):
            work.Remote(Git(), RULE | dict(repository_id=999), self.status()["request"]).pin()

    def test_symlink(self):
        self.submit()
        self.approve()
        self.github.symlink = True
        self.run_one()
        self.assertEqual(self.status()["state"], "failed")
        self.assertEqual(self.github.posts, [])

    def test_edited_issue(self):
        self.submit()
        self.approve()
        self.github.revision = "edited"
        self.run_one()
        self.assertEqual(self.status()["state"], "failed")

    def test_stale_review(self):
        self.submit()
        end = self.status()["expires"]
        with patch.object(work, "now", return_value=end):
            self.run_one()
            self.assertEqual(self.status()["state"], "expired")

    def test_removal(self):
        self.submit()
        self.approve()
        self.config.unlink()
        with self.assertRaises(FileNotFoundError):
            self.run_one()
        self.assertEqual(self.github.posts, [])

    def test_policy_change(self):
        self.submit()
        self.approve()
        before = self.stamp
        self.rule = dict(RULE, drafts=False)
        self.configure()
        self.run_one()
        self.assertEqual(work.read(self.db, key(1), before)["state"], "expired")
        with self.assertRaises(work.Refused):
            self.status()

    def test_ambiguous_turn_consumes_slot(self):
        self.submit()
        self.approve()
        self.run_one()
        self.reserve()
        attempts = []
        def dropped(job, prompt):
            attempts.append(job["id"])
            raise TimeoutError
        self.run_one(dropped)
        self.db.close()
        self.open()
        self.run_one(dropped)
        self.assertEqual(attempts, [key(1)])
        self.assertEqual(self.status()["state"], "held")
        self.assertEqual(self.status()["remaining_calls"], 0)
        self.assertEqual(self.github.posts, [])

    def test_restart_after_claim(self):
        self.submit()
        self.approve()
        self.run_one()
        self.reserve()
        with self.assertRaises(SystemExit), patch.object(work, "execute", side_effect=SystemExit):
            self.run_one()
        self.db.close()
        self.open()
        self.run_one()
        self.assertEqual(self.status()["state"], "held")
        self.assertEqual(self.status()["remaining_calls"], 0)

    def test_candidate_failure(self):
        self.submit(file="example.py", expected="def add")
        self.approve()
        self.run_one()
        self.reserve()
        self.run_one(lambda j,p:dict(text=json.dumps(dict(content="def add(a,b): return a-b")), units=19))
        item = self.status()
        self.assertEqual(item["state"], "failed")
        self.assertEqual(item["units"], 19)
        self.assertFalse(item["checks"][-1]["passed"])
        self.assertEqual(self.github.posts, [])

    def test_check_only(self):
        self.submit(mode="check", expected="missing", draft=False)
        self.approve()
        self.run_one()
        self.assertEqual(self.status()["state"], "failed")
        self.assertEqual(self.status()["remaining_calls"], 1)

    def test_overbroad_app(self):
        import github_publish as pub
        installation = dict(account=dict(login="sample",id=234), target_type="User",
                            app_id=345, id=456, suspended_at=None, repository_selection="all")
        with patch.object(pub, "app_jwt", return_value="test"), patch.object(pub, "api", return_value=installation):
            with self.assertRaises(ValueError):
                pub.issue_work(RULE, {"intent":"draft"}, "ignored")


if __name__ == "__main__":
    os.umask(0o077)
    unittest.main()
