"""Offline transport fixtures. No GitHub account or installed service needed."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import issue_adapter as a
from test_issue_intake import NEW, TASK

CFG = dict(repository="example/mail", owner=8, submitters=[8], app_id=9,
           installation=34, repo=12, bot=5, replies=True)
BASE = "https://api.github.com/repos/example/mail"
ISSUE = dict(repository_url=BASE, state="open", user={"id":8}, number=3,
             id=17, url=BASE+"/issues/3", body=json.dumps(NEW))
ROW = dict(issue=17, number=3, marker="a"*64, status="question", question="f"*32)


class Adapter(unittest.TestCase):
    def setUp(self):
        self.state = a.State(":memory:")
        self.addCleanup(self.state.db.close)
        self.frames = []
        self.posts = []

    def local(self, f):
        self.frames.append(f)
        return {"check":{"active":True}, "pending":{"next":ROW},
                "question":{"question":{"revision":"b"*64,"reference":ROW["question"]}}}.get(f["kind"])

    def call(self, path, body=None, tag=None):
        if path == "/issues/3":
            return ISSUE, None
        if body:
            self.posts.append(dict(body, user={"id":5}, issue_url=ISSUE["url"]))
            return self.posts[-1], None
        if path.startswith("/issues/3/comments"):
            return self.posts, None
        if tag:
            return None, tag
        if path.startswith("/issues/comments"):
            return [], "tag"
        return [ISSUE], "tag"

    def test_refresh_and_disabled_replies(self):
        for _ in range(2):
            a.tick(dict(CFG,replies=False), self.call, self.local, self.state)
        self.assertEqual([f["kind"] for f in self.frames], ["check","add","check"])
        self.assertEqual(self.posts, [])

    def test_task_and_clarification(self):
        item = dict(ISSUE, body=json.dumps(TASK))
        a.process(CFG,item,self.call,self.local)
        self.assertEqual(self.frames[-1]["project"], TASK["project_id"])
        for q in ("wrong",ROW["question"]):
            c = dict(id=42, user={"id":8}, body=json.dumps(dict(version=1,question=q,answer="Local")))
            a.process(CFG,item,self.call,self.local,c)
        self.assertEqual([f["kind"] for f in self.frames],["add","question","question","reply"])

    def test_no_implicit_authority(self):
        for change in (dict(user={"id":5}), dict(user={"id":12}), dict(user=None),
                       dict(pull_request={}),dict(body="malformed"),dict(state="closed"),
                       dict(repository_url=BASE+"x")):
            a.process(CFG,dict(ISSUE,**change),self.call,self.local)
        self.assertEqual(self.frames, [])

    def test_uncertain_comment_is_never_reposted(self):
        def lost(*args, **kw):
            reply = self.call(*args, **kw)
            if kw.get("body"):
                raise TimeoutError()
            return reply
        with self.assertRaises(TimeoutError):
            a.deliver(CFG,lost,self.local,self.state)
        self.assertNotIn(NEW["intent"],self.posts[0]["body"])
        for author, target in ((8,ISSUE["url"]),(5,BASE+"/issues/8"),(5,ISSUE["url"])):
            self.posts[0].update(user={"id":author},issue_url=target)
            a.deliver(CFG,self.call,self.local,self.state)
        self.assertEqual(len(self.posts),1)
        self.assertEqual(sum(f["kind"]=="sent" for f in self.frames),1)

    def test_identity_and_scope(self):
        perm = dict(issues="write",metadata="read")
        inst = dict(id=34, app_id=9, account={"id":8}, repository_selection="selected", permissions=perm)
        scope = dict(total_count=1,repositories=[dict(id=12,private=True)])
        meta = dict(id=12,owner={"id":8},private=True,full_name="example/mail",
                    has_issues=True,archived=False,disabled=False)
        for update,s,m,ok in (({},scope,meta,True), (dict(permissions=dict(perm,contents="read")),scope,meta,False),
                              (dict(suspended_at="now"),scope,meta,False),({},dict(scope,total_count=2),meta,False),
                              ({},scope,dict(meta,private=False),False), ({},scope,dict(meta,id=15),False)):
            replies = [[dict(inst,**update)],dict(token="read"),s,dict(token="scoped",permissions=perm),m]
            with patch.object(a,"app_jwt",return_value="fixture"), patch.object(a,"api",side_effect=[(v,None) for v in replies]):
                if ok:
                    self.assertTrue(callable(a.connect(CFG,None)))
                else:
                    with self.assertRaises(ValueError):
                        a.connect(CFG,None)

    def test_rate_limit(self):
        with patch.object(a.http.client,"HTTPSConnection") as con:
            res=con.return_value.getresponse.return_value
            res.status=429
            res.getheader.side_effect=lambda name,default: "120" if name=="Retry-After" else default
            with patch.object(a.time,"time",return_value=500):
                with self.assertRaises(a.Backoff) as caught:
                    a.api("/fixture","fixture")
            self.assertEqual(caught.exception.args,(620,))
            con.return_value.request.assert_called_once()


if __name__ == "__main__":
    unittest.main()
