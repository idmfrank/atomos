"""Offline catalog checks through the actual owner session."""
import json
from pathlib import Path
import runpy
import subprocess as sp

Work = runpy.run_path(str(Path(__file__).resolve().parents[1]/"test-workspace-work.py"))["Work"]


class Inbox(Work):
    def runTest(self):
        def call(kind, ok=True, **fields):
            p=sp.run([self.projects_binary(),"--issue-inbox",self.project,"111","example/mail","Assistant"],
                     cwd=self.root,input=json.dumps(dict(kind=kind,**fields)),text=True,env={},
                     timeout=12,capture_output=True)
            self.assertEqual(p.returncode == 0,ok,(kind,p.stderr))
            return json.loads(p.stdout) if ok else None

        def drafts():
            return self.chat(dict(kind="projects"))["inbox"]["items"]

        def decide(item,action,status=200):
            return self.chat(dict(kind="review_issue",receipt=item["receipt"],decision=action),status)

        self.assertNotIn("inbox",self.chat(dict(kind="projects")))
        project=dict(number=5,issue=7,actor=10,revision="a"*64,name="Workshop",body="Manage loans")
        call("add",False,**project)
        call("check")
        call("add",**project)
        self.assertEqual(call("add",**project)["state"],"seen")
        pending=call("pending")["next"]
        self.assertNotIn("Manage",json.dumps(pending))
        call("sent",marker=pending["marker"])
        self.assertIsNone(call("pending")["next"])
        first,=drafts()
        call("add",**dict(project,revision="b"*64,body="Read loan records"))
        decide(first,"accept",409)
        latest,=drafts()
        self.assertNotEqual(first["receipt"],latest["receipt"])
        decide(latest,"ask")
        question,=drafts()
        self.assertEqual(question["state"],"question")
        ask=call("pending")["next"]
        self.assertEqual(ask["status"],"question")
        answer=dict(number=5,issue=7,actor=10,comment=90,revision="c"*64,
                    body="Include year",question=ask["question"])
        call("reply",False,**dict(answer,issue=8))
        call("reply",False,**dict(answer,actor=77))
        call("reply",**answer)
        call("reply",False,**answer)
        item,=drafts()
        self.assertIn("Include year",item["body"])
        created=decide(item,"accept")["project"]
        decide(item,"accept",409)
        self.stop(self.proc)
        self.start()
        self.login()
        self.assertEqual(call("add",**project)["state"],"seen")
        self.assertEqual(drafts(),[])
        page=self.chat(dict(kind="conversation",project=created,action=dict(kind="page")))
        self.assertFalse(page["work_pending"])
        self.assertIn("Inbox #5",page["events"][-1]["text"])
        self.assertEqual(page["events"][-1]["inbox_sender"],"Assistant")
        self.action("note",key="a"*32,text="Inbox #5")
        self.assertNotIn("inbox_sender",self.page()["events"][-1])
        self.assertEqual(page["chat_session"]["phase"],"closed")
        task=dict(number=6,issue=8,actor=10,revision="e"*64,body="List short titles",project=self.child)
        self.assertEqual(call("add",**dict(task,project=self.other))["state"],"refused")
        call("add",**task)
        t,=drafts()
        self.assertEqual(decide(t,"accept")["project"],self.child)
        self.assertIn("List short titles",self.page()["events"][-1]["text"])
        self.assertEqual(self.git("branch","--list"),"")
        self.assertFalse(self.page()["work_pending"])
        call("add",**dict(task,issue=12,number=10))
        item,=drafts()
        delete=dict(kind="delete_project",project=self.child,name="Reading",expected=0)
        self.chat(delete)
        decide(item,"accept",409)
        self.chat(dict(delete,kind="restore_project",expected=1))
        decide(item,"accept",409)
        decide(item,"dismiss")
        self.assertEqual(drafts(),[])


if __name__ == "__main__":
    Inbox().debug()
    print("PASS private draft, edit, clarification, lost receipt, scoped adoption, restart and Trash")
