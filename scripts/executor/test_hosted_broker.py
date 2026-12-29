"""Offline GitHub App scope and installation checks."""
import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from hosted_broker import installation, PERMISSIONS, Policy, Refused


class App(unittest.TestCase):
    def setUp(self):
        self.account = dict(id=9, login="example")
        self.policy = Policy("example", 9, True)
        self.record = dict(app_id=11, slug="app", owner_id=9)
        self.app = dict(id=11, slug="app", owner=self.account, public=False, events=[])
        self.items = [dict(app_id=11, id=15, account=self.account, target_type="User",
                           repository_selection="selected", suspended_at=None, permissions=PERMISSIONS)]
        self.grants = []

    def request(self, method, path, body=None):
        if method == "GET":
            return 200, {"/app": self.app, "/app/installations": self.items}[path]
        self.assertEqual((method, path), ("POST", "/app/installations/15/access_tokens"))
        self.grants.append(body)
        return 201, dict(token="fake", permissions=body["permissions"] | {"metadata": "read"},
                         repositories=[{"id": 7}])

    def test_minimal_grants(self):
        installation(self, self.policy, self.record)
        installation(self, self.policy, self.record, 7)
        self.assertEqual(self.grants, [
            dict(permissions={"contents": "read", "repository_creation": "write"}),
            dict(permissions={"contents": "read"}, repository_ids=[7])])
        with self.assertRaises(Refused):
            installation(self, self.policy, self.record, 8)

    def test_refuse_unsafe_installations_before_issuance(self):
        original = copy.deepcopy(self.items[0])
        for change in (dict(account=dict(login="example", id=10)), dict(suspended_at="now"),
                       dict(app_id=12), dict(target_type="Organization"), dict(repository_selection="all"),
                       dict(permissions=dict(PERMISSIONS, administration="write")),
                       dict(permissions=dict(contents="read", metadata="read")),
                       dict(permissions=dict(PERMISSIONS, contents="write"))):
            with self.subTest(change=change), self.assertRaises(Refused):
                self.items = [original | change]
                installation(self, self.policy, self.record)
        for items in ([], [original]*2):
            self.items = items
            with self.assertRaises(ValueError):
                installation(self, self.policy, self.record)
        self.assertEqual(self.grants, [])


if __name__ == "__main__":
    unittest.main()
