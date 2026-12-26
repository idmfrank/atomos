"""Simulated private installation. Only transient journals and example issues."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parent))
import issue_adapter as a
import issue_completion as c
from test_issue_adapter import CFG, ISSUE, ROW
from test_issue_intake import TASK


class Close(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name)/"poll.db"
        self.restart()
        self.issue = dict(ISSUE, body=json.dumps(TASK), comments=0)
        self.cfg = dict(CFG, close_completed={"after_issue":2})
        self.row = dict(ROW, status="accepted")
        self.proof = dict(state="waiting")
        self.comments = []
        self.closes = []

    def restart(self):
        self.state = a.State(self.path)
        self.addCleanup(self.state.db.close)

    def read(self):
        return json.loads(self.state.get("close:17"))["status"]

    def catalog(self, frame):
        if frame["kind"] == "completion":
            self.assertEqual(frame,dict(kind="completion",issue=17,number=3,marker=ROW["marker"]))
            return self.proof
        if frame["kind"] == "pending":
            return {"next":self.row}
        if frame["kind"] == "sent":
            self.row = None
            return {"sent":True}
        if frame["kind"] == "list_projects":
            return {"total":0,"pages":[[]]}
        self.assertEqual(frame,dict(kind="check"))
        return {"active":True}

    def call(self, path, body=None, tag=None, close_reason=None):
        if path == "":
            return dict(id=12,owner={"id":8},private=True,full_name=CFG["repository"],
                        has_issues=True,archived=False,disabled=False),None
        if path == "/issues/3":
            if close_reason:
                self.closes.append(close_reason)
                self.issue.update(state="closed",state_reason=close_reason)
            return dict(self.issue),None
        if path == "/issues/3/comments?per_page=30":
            return self.comments,None
        if body:
            self.assertEqual(path,"/issues/3/comments")
            self.comments.append(dict(body,user={"id":5},id=80,issue_url=ISSUE["url"],
                                      created_at="today",updated_at="today"))
            self.issue.update(updated_at="today",comments=len(self.comments))
            return self.comments[-1],None
        self.assertTrue(path.startswith(("/issues?","/issues/comments?")))
        return [],None

    def tick(self):
        a.tick(self.cfg,self.call,self.catalog,self.state,reconnect=lambda:self.call)

    def complete(self):
        self.proof = dict(state="completed",revision=c.revision(self.issue["body"]),actor=8,answers=[])

    def test_wait_for_work_and_readback(self):
        self.tick()
        self.tick()
        self.assertEqual(self.read(),"waiting")
        self.assertEqual(self.closes,[])
        self.complete()
        self.restart()
        self.tick()
        self.assertEqual(self.read(),"closed")
        self.issue.update(state="open")
        self.tick()
        self.assertEqual(self.closes,["completed"])
        self.assertNotIn(TASK["intent"],self.state.get("close:17"))

    def test_lookup(self):
        self.cfg.update(discovery=dict(anchor="a"*32,after_issue=2))
        self.issue.update(body=a.discovery.QUERY)
        a.remember(self.cfg,self.issue,self.state)
        self.tick()
        self.row=None
        self.restart()
        self.tick()
        self.assertEqual(self.closes,["completed"])
        self.assertEqual(self.read(),"closed")

    def test_dismissal(self):
        self.row["status"]="dismissed"
        self.tick()
        self.complete()
        self.proof.update(state="not_planned")
        self.tick()
        self.assertEqual(self.closes,["not_planned"])

    def test_scope_and_content(self):
        self.tick()
        self.complete()
        for change in [dict(user={"id":9}),dict(repository_url="elsewhere"),dict(number=4),
                       dict(state="closed"),dict(id=42),dict(url="other"),dict(pull_request={}),
                       dict(body="changed"),dict(comments=2),dict(updated_at="tomorrow")]:
            self.assertFalse(c.verified(self.cfg,json.loads(self.state.get("close:17")),
                                        dict(self.issue,**change),self.comments,self.proof))
        self.cfg["installation"] += 1
        self.tick()
        self.assertEqual(self.read(),"held")
        self.assertEqual(self.closes,[])

    def test_only_confirmed_status(self):
        for status in ("received","question"):
            self.row=dict(ROW,status=status)
            self.tick()
            self.assertIsNone(self.state.get("close:17"))
        for rule in (False,{"after_issue":3}):
            self.cfg.update(close_completed=rule)
            self.row=dict(ROW,status="accepted")
            self.tick()
            self.assertIsNone(self.state.get("close:17"))
        self.assertEqual(self.closes,[])

    def test_no_write_when_proof_changes(self):
        self.tick()
        self.complete()
        proofs = iter([self.proof, {"state":"waiting"}])
        c.reconcile(self.cfg,lambda:self.call,lambda _:next(proofs),self.state)
        self.assertEqual(self.read(),"held")
        self.assertEqual(self.closes,[])

    def test_waiting_does_not_block_lookup(self):
        self.cfg.update(discovery=dict(anchor="a"*32,after_issue=2))
        self.tick()
        self.tick()
        self.issue.update(id=18,body=a.discovery.QUERY)
        self.comments.clear()
        a.remember(self.cfg,self.issue,self.state)
        self.tick()
        self.tick()
        self.assertEqual(self.read(),"waiting")
        self.assertEqual(self.closes,["completed"])

    def test_changed_evidence(self):
        self.tick()
        self.complete()
        self.comments[-1].update(body="wrong")
        self.tick()
        self.assertEqual(self.closes,[])
        self.assertEqual(self.read(),"held")

    def test_answer_must_still_match(self):
        answer=json.dumps(dict(version=1,question="f"*32,answer="Local"))
        self.comments.append(dict(user={"id":8},id=60,body=answer,issue_url=ISSUE["url"]))
        self.tick()
        self.complete()
        self.proof.update(answers=[[60,c.revision(answer)]])
        self.comments[0].update(body=answer.replace("Local","Changed"))
        self.tick()
        self.assertEqual(self.closes,[])
        self.assertEqual(self.read(),"held")

    def interrupted(self, received):
        self.tick()
        self.complete()
        def lost(path, **kwargs):
            if "close_reason" in kwargs:
                if received:
                    self.call(path,**kwargs)
                raise TimeoutError()
            return self.call(path,**kwargs)
        with self.assertRaises(TimeoutError):
            c.reconcile(self.cfg,lambda:lost,self.catalog,self.state)
        self.assertEqual(self.read(),"attempted")
        self.restart()
        self.tick()
        self.tick()

    def test_lost_response(self):
        self.interrupted(True)
        self.assertEqual(self.read(),"closed")
        self.assertEqual(self.closes,["completed"])

    def test_uncertain_request(self):
        self.interrupted(False)
        self.assertEqual(self.read(),"held")
        self.assertEqual(self.closes,[])

    def test_transport(self):
        path="/repos/example/mail/issues/3"
        with patch.object(a.http.client,"HTTPSConnection") as conn:
            res=conn.return_value.getresponse.return_value
            res.status=200
            res.read.return_value=b"{}"
            a.api(path,"dummy",close_reason="completed")
            method,url,body,_=conn.return_value.request.call_args.args
            self.assertEqual((method,url),("PATCH",path))
            self.assertEqual(json.loads(body),dict(state="closed",state_reason="completed"))
            for url,reason in ((path+"/comments","completed"),(path,"reopened")):
                with self.assertRaises(ValueError):
                    a.api(url,"dummy",close_reason=reason)
            conn.return_value.request.assert_called_once()


if __name__ == "__main__":
    unittest.main()
