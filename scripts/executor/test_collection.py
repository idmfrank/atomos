"""Use the actual workspace API and a disposable local repository."""
import json
from pathlib import Path
import runpy
import subprocess
import tempfile
import time
import unittest

fixture=runpy.run_path(str(Path(__file__).resolve().parents[1]/"test-workspace-work.py"))
token=fixture["token"]
request=("Build an offline browser collection of cards with title, shelf and notes fields. "
         "Add, edit and remove cards. Filter by shelf and search all fields. "
         "Save locally and reopen in the same browser.")


class Collection(fixture["Work"]):
    def assign_card(self, text=request):
        note=self.action("note",key=token(890),text=text)
        page=self.page()
        offer=page["events"][-1]["planning"]
        self.assertEqual(offer["route"],"collection")
        self.assertNotIn("planning_task",page)
        self.assertEqual(offer["fields"],["Title","Shelf","Notes"])
        args=dict(source=note["cursor"],target=offer["target"])
        self.action("build_collection",409,**dict(args,target="0"*64))
        self.action("build_collection",409,project=self.project,**args)
        receipt=self.action("build_collection",**args)
        self.assertEqual(receipt["state"],"queued")
        self.action("build_collection",409,**args)
        return receipt["task"]

    def once(self,task):
        return json.loads(subprocess.check_output(
            [self.projects_binary(),"--collection-once",self.project,task],
            cwd=self.root,env={},timeout=10))["advanced"]

    def test_branch(self):
        task=self.assign_card()
        self.assertFalse(self.once("0"*64))
        self.assertEqual(self.page()["progress"]["saved_tasks"],4)
        self.assertTrue(self.page()["commit_pending"])
        self.stop(self.proc)
        with subprocess.Popen([self.projects_binary(),"--workspace-worker",self.project],
                              cwd=self.root,env={}) as worker:
            try:
                for _ in range(80):
                    if self.git("branch","--list"):
                        break
                    self.assertIsNone(worker.poll())
                    time.sleep(.1)
            finally:
                worker.terminate()
                worker.wait(timeout=7)
        self.start()
        self.login()
        self.assertFalse(self.once(task))
        page=self.page()
        self.assertEqual(page["progress"]["last_build"],"committed",page["events"][-1])
        self.assertEqual(page["progress"]["checked_tasks"],4)
        queue=self.action("task_queue",offset=0)["items"]
        self.assertEqual([item["state"] for item in queue if item["kind"]=="step"],["checked"]*4)
        ref="atomos-"+task
        html=self.git("show",ref+":app/index.html")
        self.assertIn('"fields":["Title","Shelf","Notes"]',html)
        self.assertIn("connect-src 'none'",html)
        self.assertNotRegex(html,r"(?i)https?://|(?:src|href)=|fetch\(|XMLHttpRequest")
        self.assertNotIn(request,html)
        self.assertFalse((self.checkout/"app").exists())
        self.assertIn("OpenSpec",self.git("show",ref+":README.md"))
        with tempfile.TemporaryDirectory() as folder:
            root=Path(folder)
            for i in range(1,5):
                path=f"openspec/specs/task-{i}/spec.md"
                (root/path).parent.mkdir(parents=True)
                (root/path).write_text(self.git("show",ref+":app/"+path))
            subprocess.run(["openspec","validate","--all","--strict","--no-interactive"],
                           cwd=root,timeout=15,check=True)
            subprocess.run(["node","-"],cwd=root,timeout=6,check=True,text=True,
                           input=self.git("show",ref+":app/tests.js"))

    def test_adopt(self):
        def inbox(kind, **fields):
            subprocess.run([self.projects_binary(), "--issue-inbox", self.project,
                            "111", "example/mail", "Assistant"], cwd=self.root, env={},
                           input=json.dumps(dict(kind=kind, **fields)), text=True,
                           capture_output=True, check=True, timeout=10)

        inbox("check")
        inbox("add", number=4, issue=7, actor=10, revision="a"*64, name="Bookshelves",
              body=request.replace("title, shelf and notes", "book, shelf, year and review"))
        draft, = self.chat(dict(kind="projects"))["inbox"]["items"]
        project=self.chat(dict(kind="review_issue",receipt=draft["receipt"],decision="accept"))["project"]

        def page():
            return self.chat(dict(kind="conversation",project=project,action=dict(kind="page")))

        note=page()["events"][-1]
        self.assertEqual(note["inbox_sender"],"Assistant")
        self.assertFalse(page().get("commit_pending", False))
        self.assertEqual(self.action("task_queue",project=project,offset=0)["items"],[])
        offer=note["planning"]
        self.assertEqual(offer["fields"],["Book","Shelf","Year","Review"])
        task=self.action("build_collection",project=project,source=note["cursor"],
                         target=offer["target"])["task"]
        self.assertTrue(self.once(task))
        self.assertFalse(self.once(task))
        self.assertEqual(page()["progress"]["checked_tasks"],4)
        self.assertFalse(page()["progress"]["github"]["linked"])
        self.assertFalse(self.git("branch","--list"))

    def test_changed_head(self):
        task=self.assign_card()
        self.action("note",key=token(891),text="Wait for a revised request")
        self.assertTrue(self.once(task))
        self.assertEqual(self.page()["progress"]["last_build"],"blocked")
        self.assertEqual(self.git("branch","--list"),"")

    def test_decline(self):
        for n,s in enumerate([request+" Sync to a server.",request.replace("shelf and notes","shelf and shelf"),
                              request.replace("by shelf","by title"),request+"\nTask: Generate a report.",
                              request.replace("with title","with <code>")]):
            self.action("note",key=token(900+n),text=s)
            self.assertNotEqual(self.page()["events"][-1]["planning"]["route"],"collection")
        self.assertEqual(self.git("branch","--list"),"")


if __name__=="__main__":
    suite=unittest.TestSuite(Collection(t) for t in ("test_branch","test_adopt","test_changed_head","test_decline"))
    if not unittest.TextTestRunner().run(suite).wasSuccessful():
        raise SystemExit(1)
