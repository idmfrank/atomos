"""No live repository or application credentials. Simulate GitHub, restart and scope drift."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_issue_adapter import CFG, ISSUE
from test_issue_intake import SCOPE
from issue_intake import Refused
import issue_adapter as a
import issue_discovery as d


class Picker(unittest.TestCase):
    def setUp(self):
        self.cfg = dict(CFG, discovery=dict(anchor="d"*32, after_issue=2))
        self.issue = dict(ISSUE, body=d.QUERY, updated_at="first")
        self.latest = self.issue
        self.meta = dict(id=12, owner={"id":8}, private=True, full_name=CFG["repository"],
                         has_issues=True, archived=False, disabled=False)
        self.posts = []
        self.state = a.State(":memory:")
        self.addCleanup(self.state.db.close)
        self.reads = 0
        self.rows = [dict(name="@all #1 <x> ~~~", id=f"{i:032x}") for i in range(32)]
        self.result = dict(total=32, pages=[self.rows[i:i+8] for i in range(0,32,8)])
        self.header = d.correlation(12, 17, 3, 8, d.QUERY)

    def catalog(self, frame):
        self.assertEqual(frame, dict(kind="list_projects", anchor="d"*32, repo=12, repository="example/mail"))
        self.reads += 1
        return self.result

    def session(self):
        self.calls = 0
        return self.call

    def call(self, path, body=None):
        if not path:
            return self.meta, None
        if path == "/issues/3":
            self.calls += 1
            return self.issue if self.calls == 1 else self.latest, None
        if body:
            self.assertEqual(path, "/issues/3/comments")
            self.posts.append(dict(body, user={"id":5}, issue_url=ISSUE["url"]))
            return self.posts[-1], None
        self.assertEqual(path, "/issues/3/comments?per_page=30")
        return self.posts, None

    def send(self):
        a.remember(self.cfg, self.issue, self.state)
        a.resolve(self.cfg, self.session, self.catalog, self.state)

    def test_opt_in_and_identity(self):
        for change in (dict(discovery=False), dict(replies=False), CFG,
                       dict(discovery=dict(anchor="1"*32, after_issue=3))):
            self.assertIsNone(a.lookup_key(change if change is CFG else dict(self.cfg,**change), self.issue))
        for field in (dict(id=0), dict(number=True), dict(state="closed"), dict(user={"id":99}),
                      dict(user={"id":5}), dict(pull_request={}), dict(url="wrong"),
                      dict(repository_url="different")):
            self.assertIsNone(a.lookup_key(self.cfg, dict(self.issue,**field)))
        for body in ('{"version":true,"kind":"list_projects"}', d.QUERY[:-1]+',"version":1}',
                     d.QUERY[:-1]+',"command":"read"}', " "*8193+d.QUERY, "[]", "bad"):
            self.assertFalse(d.query(body))
        self.assertEqual(self.posts, [])

    def test_installation_before_disclosure(self):
        from unittest.mock import patch
        permissions = dict(issues="write", metadata="read")
        installation = dict(app_id=9, id=34, repository_selection="selected",
                            account=dict(id=8), permissions=permissions, app_slug="demo")
        scope = dict(total_count=1, repositories=[dict(id=12, private=True)])
        bot = dict(type="Bot", login="demo[bot]", id=5)
        for changes, identity, accepted in (({}, bot, True), (dict(app_id=22), bot, False),
                                            (dict(id=20), bot, False), ({}, dict(bot,id=7), False),
                                            (dict(suspended_at="paused"),bot,False)):
            api = [[dict(installation,**changes)],dict(token="read"),scope,
                   dict(token="write",permissions=permissions),identity,self.meta]
            with patch.object(a,"app_jwt",return_value="fixture"), patch.object(
                    a,"api",side_effect=[(value,None) for value in api]):
                if accepted:
                    self.assertTrue(callable(a.connect(self.cfg,None,verify_sender=True)))
                else:
                    with self.assertRaises(ValueError):
                        a.connect(self.cfg,None,verify_sender=True)

    def test_destination_rechecked(self):
        original = self.meta
        for field in (dict(private=False),dict(id=77),dict(owner={"id":77}),dict(archived=True)):
            with self.assertRaises(ValueError):
                self.meta = dict(original, **field)
                self.send()
                self.fail("privacy failure")
        self.assertEqual(self.posts, [])

    def test_changed_issue(self):
        self.latest = dict(self.issue, body=d.QUERY+" ")
        self.send()
        self.assertEqual(self.posts, [])
        self.assertEqual(json.loads(self.state.get("discovery:17"))["status"], "held")

    def test_wrong_enrollment(self):
        a.remember(self.cfg, self.issue, self.state)
        self.cfg["installation"] += 1
        self.send()
        self.assertEqual((self.posts, self.reads), ([], 0))

    def test_recovery(self):
        def lose():
            normal = self.session()
            def call(*args, **kwargs):
                reply = normal(*args, **kwargs)
                if kwargs.get("body"):
                    raise TimeoutError()
                return reply
            return call
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)/"poll.db"
            state = a.State(path)
            a.remember(self.cfg,self.issue,state)
            with self.assertRaises(TimeoutError):
                a.resolve(self.cfg,lose,self.catalog,state)
            state.db.close()
            state = a.State(path)
            self.addCleanup(state.db.close)
            for _ in range(3):
                a.remember(self.cfg,self.issue,state)
                a.resolve(self.cfg,self.session,self.catalog,state)
            self.assertEqual((len(self.posts),self.reads),(1,1))
            saved = state.get("discovery:17")
            self.assertEqual(json.loads(saved)["status"], "sent")
            self.assertNotIn("@all",saved)

    def test_unconfirmed(self):
        a.remember(self.cfg,self.issue,self.state)
        key = "discovery:17"
        raw = self.state.get(key)
        claimed = dict(json.loads(raw), status="attempted", digest="d"*64)
        self.assertTrue(self.state.claim(key,raw,claimed))
        self.assertFalse(self.state.claim(key,raw,claimed))
        self.send()
        self.send()
        self.assertEqual(self.posts,[])
        self.assertEqual(json.loads(self.state.get(key))["status"], "held")

    def test_forged_recovery_and_disabled_scope(self):
        self.send()
        key = "discovery:17"
        record = json.loads(self.state.get(key))
        self.state.put(key, json.dumps(dict(record, status="attempted")))
        self.posts[0]["user"]["id"] = 99
        self.cfg["replies"] = False
        self.send()
        self.assertEqual(json.loads(self.state.get(key))["status"],"attempted")
        self.cfg["replies"] = True
        self.send()
        self.assertEqual(json.loads(self.state.get(key))["status"],"held")
        self.assertEqual(len(self.posts),1)

    def test_selection(self):
        verified = "e"*32
        task = ("Report counts", ["Offline"], ["Compute"], ["Returns zero"])
        self.assertEqual(json.loads(d.PendingTask.prepare(*task, verified_id=verified))["project_id"], verified)
        pending = d.PendingTask.prepare(*task)
        self.assertEqual(pending.lookup, d.QUERY)
        self.assertNotIn(task[0], pending.lookup)
        task[2].append("Edit")
        self.send()
        self.send()
        self.assertEqual(len(self.posts),1)
        comment = self.posts[0]
        self.assertNotIn("@all",comment["body"])
        self.assertNotIn("<x>",comment["body"])
        params = (SCOPE,17,3,8,d.QUERY,comment,ISSUE["url"])
        choices = d.read_choices(*params)
        self.assertEqual(len(choices),32)
        self.assertEqual(choices[-1][1],choices[0][1])
        for target in (None,verified,"@all",choices[0][1]):
            with self.assertRaises(Refused):
                pending.select(*params,confirmed_id=target)
        for change in (dict(user={"id":8}),dict(issue_url="different"),
                       dict(body=comment["body"].replace("project_list","projects"))):
            with self.assertRaises(Refused):
                d.read_choices(*params[:5],dict(comment,**change),params[-1])
        with self.assertRaises(Refused):
            d.read_choices(SCOPE,18,*params[2:])
        result=json.loads(pending.select(*params,confirmed_id=choices[-1][0]))
        self.assertEqual(result, dict(version=1,kind="create_task",project_id=self.rows[-1]["id"],
                                     intent=task[0],constraints=task[1],tasks=["Compute"],checks=task[3]))

    def test_bounds(self):
        for row in self.rows:
            row["name"] = "@"*64
        self.assertLess(len(d.render(self.header,self.result)),d.LIMIT)
        self.assertEqual(d.validate(dict(total=0,pages=[[]])),[])
        for data in (dict(self.result,total=33),dict(self.result,total=True),
                     dict(self.result,pages=self.result["pages"][:2]),
                     dict(total=2,pages=[[self.rows[0]]*2]),dict(total=2,pages=[self.rows[1::-1]])):
            with self.assertRaises(Refused):
                d.validate(data)
        for change in (dict(name="x"*65),dict(name="a\nb"),dict(id="bad"),dict(path="/")):
            with self.assertRaises(Refused):
                d.validate(dict(total=1,pages=[[dict(self.rows[0],**change)]]))


if __name__ == "__main__":
    unittest.main()
