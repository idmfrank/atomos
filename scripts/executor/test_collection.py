"""Use the actual workspace API and a disposable local repository."""
import hashlib
import json
from pathlib import Path
import runpy
import sqlite3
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
        self.assertIn("Open data file",html)
        self.assertIn("Save to new file",html)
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

    def test_delivery(self):
        task=self.assign_card()
        self.assertTrue(self.once(task))
        ref="refs/heads/atomos-"+task
        commit=self.git("rev-parse",ref)
        page=self.page()
        self.assertFalse(any("planning" in e for e in page["events"]))
        self.assertEqual(page["progress"]["preview"],dict(commit=commit,decision=None,collection=True))
        manifest=self.action("tested_files",commit=commit)
        self.assertEqual(manifest["files"],self.git("ls-tree","-r","--name-only",commit).splitlines())
        self.assertEqual(len(manifest["files"]),8)
        for slot,name in enumerate(manifest["files"]):
            result=self.action("tested_files",commit=commit,slot=slot,part=0)
            data=bytes.fromhex(result["data"])
            self.assertEqual(data,subprocess.check_output(["git","show",commit+":"+name],cwd=self.checkout))
            self.assertEqual(result["name"],name)
            self.assertEqual(result["digest"],hashlib.sha256(data).hexdigest())
            if name=="app/index.html":
                html=result["data"]
        self.action("tested_files",409,commit=commit,path="../../outside")
        self.action("tested_files",409,commit=commit,slot=8,part=0)
        self.action("tested_files",409,commit=commit,part=0)
        self.action("tested_files",409,commit=commit,project=self.project)
        self.action("open_preview",409,commit="0"*40,part=0)
        self.action("open_preview",409,commit=commit,part=3)
        preview=self.action("open_preview",commit=commit,part=0)
        self.assertEqual(preview["data"],html)
        self.assertNotIn("publish",preview)
        self.assertIsNone(preview["review"])
        self.assertEqual(len(preview["tests"]),4)
        self.assertEqual(page["events"],self.page()["events"])
        args=dict(commit=commit,note="",decision="accepted")
        self.action("review_preview",409,**args)
        self.action("review_preview",409,scope="0"*64,**args)
        args["scope"]=preview["collection_scope"]
        self.action("review_preview",409,publish="1"*64,**args)
        self.git("update-ref","-d",ref)
        self.action("open_preview",409,commit=commit,part=0)
        self.action("tested_files",409,commit=commit)
        self.action("review_preview",409,**args)
        self.git("update-ref",ref,commit)
        for _ in range(2):
            self.action("review_preview",**args)
        self.stop(self.proc)
        self.start()
        self.login()
        after=self.page()
        self.assertEqual(after["progress"]["preview"]["decision"],"accepted")
        self.assertNotIn("delivery",after["progress"]["preview"])
        self.assertEqual(len(after["events"]),len(page["events"])+1)
        self.assertEqual(self.action("open_preview",commit=commit,part=0)["review"],["accepted",""])
        self.action("review_preview",409,**dict(args,note="Changed"))

    def reject(self, report="My entries disappeared when I reopened the file."):
        task=self.assign_card(request+" Use browser storage.")
        self.assertTrue(self.once(task))
        commit=self.git("rev-parse","atomos-"+task)
        preview=self.action("open_preview",commit=commit,part=0)
        self.action("review_preview",scope=preview["collection_scope"],commit=commit,
                    decision="changes",note=report)
        return task,commit,self.page()["progress"]["revision"]

    def background(self):
        self.stop(self.proc)
        with subprocess.Popen([self.projects_binary(),"--workspace-worker",self.project],
                              cwd=self.root,env={}) as worker:
            try:
                for _ in range(100):
                    self.assertIsNone(worker.poll())
                    with sqlite3.connect(self.root/"projects.db") as conn:
                        if conn.execute("SELECT state FROM commit_job WHERE project=? ORDER BY rowid DESC LIMIT 1",(self.child,)).fetchone()[0]!="revision_pending":
                            break
                    time.sleep(.1)
                else:
                    self.fail("worker did not settle")
            finally:
                worker.terminate()
                worker.wait(timeout=7)
        self.start()
        self.login()

    def test_repair(self):
        task,parent,rev=self.reject()
        self.assertEqual(rev["state"],"available")
        self.assertEqual(self.page()["progress"]["checked_tasks"],3)
        self.assertFalse(self.page()["commit_pending"])
        self.action("revise_application",409,project=self.project,target=rev["target"])
        self.action("revise_application",409,target="e"*64)
        self.action("note",key=token(940),text="Please fix the missing records.")
        self.action("revise_application",409,target=rev["target"])
        target=self.page()["progress"]["revision"]["target"]
        self.action("revise_application",target=target)
        self.action("revise_application",409,target=target)
        self.assertTrue(self.page()["commit_pending"])
        self.background()
        page=self.page()
        self.assertEqual(page["progress"]["revision"]["state"],"retest",page["events"][-1])
        self.assertFalse(page["commit_pending"])
        self.assertFalse(any(e["actor"] in ("codex","provider","codex_live") for e in page["events"]))
        self.assertEqual(page["progress"]["checked_tasks"],3)
        steps=[s["state"] for s in self.action("task_queue",offset=0)["items"] if s["kind"]=="step"]
        self.assertEqual(steps,["checked"]*3+["retest"])
        oid=page["progress"]["preview"]["commit"]
        self.assertEqual(self.git("rev-parse","atomos-"+target),oid)
        self.assertEqual(self.git("rev-parse",oid+"^"),parent)
        self.assertEqual(self.git("rev-parse","atomos-"+task),parent)
        self.assertEqual(self.git("diff","--name-only",parent,oid).splitlines(),
                         ["app/README.md","app/index.html","app/tests.js"])
        self.action("open_preview",409,commit=parent,part=0)
        preview=self.action("open_preview",commit=oid,part=0)
        self.assertNotIn("publish",preview)
        self.assertIsNone(preview["review"])
        html=bytes.fromhex(preview["data"]).decode()
        self.assertIn("collection-"+task[:32],html)
        self.assertIn("indexedDB",html)
        self.assertNotIn("My entries disappeared",html)
        self.assertEqual(len(self.action("tested_files",commit=oid)["files"]),8)
        self.action("review_preview",scope=preview["collection_scope"],commit=oid,
                    decision="accepted",note="")
        self.assertEqual(self.page()["progress"]["checked_tasks"],4)
        self.action("revise_application",409,target=target)

    def test_stop_on_drift(self):
        task,parent,rev=self.reject("On reload there are zero cards")
        self.action("revise_application",target=rev["target"])
        self.action("note",key=token(941),text="Wait.")
        self.background()
        page=self.page()
        self.assertEqual(page["progress"]["revision"]["state"],"blocked")
        self.assertEqual(page["progress"]["preview"]["commit"],parent)
        self.assertEqual(len(self.git("branch","--list").splitlines()),1)
        self.action("revise_application",409,target=rev["target"])

    def test_second_rejection(self):
        _,parent,rev=self.reject()
        self.action("revise_application",target=rev["target"])
        self.background()
        commit=self.page()["progress"]["preview"]["commit"]
        self.assertNotEqual(parent,commit)
        preview=self.action("open_preview",commit=commit,part=0)
        self.action("review_preview",scope=preview["collection_scope"],commit=commit,
                    decision="changes",note="Missing records on reload.")
        page=self.page()
        next_repair=page["progress"]["revision"]
        self.assertEqual(next_repair["state"],"available")
        self.assertTrue(next_repair["document"])
        self.assertEqual(page["progress"]["checked_tasks"],3)
        self.action("revise_application",409,target=rev["target"])
        self.action("plan_revision",409,commit=commit,key=token(947))
        self.action("revise_application",target=next_repair["target"])
        self.background()
        page=self.page()
        revised=page["progress"]["preview"]["commit"]
        self.assertEqual(page["progress"]["revision"]["state"],"retest",page["events"][-1])
        self.assertTrue(page["progress"]["revision"]["document"])
        self.assertEqual(page["progress"]["revision"]["parent"],commit)
        self.assertEqual(self.git("rev-parse",revised+"^^"),parent)
        self.assertEqual(self.git("rev-parse",revised+"^"),commit)
        self.assertEqual(len(self.git("branch","--list").splitlines()),3)
        self.assertEqual(page["progress"]["checked_tasks"],3)
        self.assertFalse(page["commit_pending"])
        self.assertFalse(any(e["actor"] in ("codex_live","codex","provider") for e in page["events"]))
        result=self.action("open_preview",commit=revised,part=0)
        self.assertIn("Open data file",bytes.fromhex(result["data"]).decode())
        self.assertIn("Save to a local data file",self.git("show",revised+":README.md"))
        steps=[s for s in self.action("task_queue",offset=0)["items"] if s["kind"]=="step"]
        self.assertEqual(steps[3]["label"],"Save to a local data file")
        self.assertEqual(steps[3]["state"],"retest")
        self.assertNotIn("publish",result)
        self.action("open_preview",409,commit=commit,part=0)
        ref="refs/heads/atomos-"+rev["target"]
        self.git("update-ref",ref,parent,commit)
        self.action("open_preview",409,commit=revised,part=0)
        self.git("update-ref",ref,commit,parent)
        self.action("review_preview",scope=result["collection_scope"],commit=revised,
                    decision="changes",note="The collection is still empty on reload.")
        self.assertEqual(self.page()["progress"]["revision"]["state"],"needs_planner")
        self.action("revise_application",409,target=next_repair["target"])
        self.action("plan_revision",409,commit=commit,key=token(948))
        self.action("plan_revision",commit=revised,key=token(949))
        self.assertFalse(self.page()["commit_pending"])
        self.assertEqual(len(self.git("branch","--list").splitlines()),3)

    def test_file_repair_accepted(self):
        _,_,rev=self.reject()
        self.action("revise_application",target=rev["target"])
        self.background()
        commit=self.page()["progress"]["preview"]["commit"]
        view=self.action("open_preview",commit=commit,part=0)
        self.action("review_preview",scope=view["collection_scope"],commit=commit,
                    decision="changes",note="My saved entries disappeared again.")
        rev=self.page()["progress"]["revision"]
        self.action("revise_application",target=rev["target"])
        self.background()
        oid=self.page()["progress"]["preview"]["commit"]
        view=self.action("open_preview",commit=oid,part=0)
        self.assertIsNone(view["review"])
        self.action("review_preview",scope=view["collection_scope"],commit=oid,
                    decision="accepted",note="")
        self.stop(self.proc)
        self.start()
        self.login()
        progress=self.page()["progress"]
        self.assertEqual(progress["checked_tasks"],4)
        self.assertEqual(progress["revision"]["state"],"accepted")
        self.assertNotIn("delivery",progress["preview"])
        self.assertEqual(self.git("rev-parse",oid+"^"),commit)
        self.action("revise_application",409,target=rev["target"])

    def test_unrelated_second_report(self):
        _,_,rev=self.reject()
        self.action("revise_application",target=rev["target"])
        self.background()
        commit=self.page()["progress"]["preview"]["commit"]
        view=self.action("open_preview",commit=commit,part=0)
        self.action("review_preview",scope=view["collection_scope"],commit=commit,
                    decision="changes",note="The edited card is intact and the deleted card is gone after reload.")
        self.assertEqual(self.page()["progress"]["revision"]["state"],"needs_planner")
        self.assertFalse(self.page()["commit_pending"])

    def test_explicit_storage_constraint(self):
        _,_,rev=self.reject("On reload all entries vanished. Browser storage only.")
        self.action("revise_application",target=rev["target"])
        self.background()
        commit=self.page()["progress"]["preview"]["commit"]
        view=self.action("open_preview",commit=commit,part=0)
        self.action("review_preview",scope=view["collection_scope"],commit=commit,
                    decision="changes",note="Edited record still missing.")
        self.assertEqual(self.page()["progress"]["revision"]["state"],"needs_planner")

    def test_unsupported_changes(self):
        _,parent,rev=self.reject("Add color labels and sort by date.")
        self.assertEqual(rev["state"],"needs_planner")
        self.assertNotIn("target",rev)
        self.action("plan_revision",409,commit="0"*40,key=token(945))
        self.action("plan_revision",commit=parent,key=token(945))
        self.action("plan_revision",409,commit=parent,key=token(946))
        page=self.page()
        self.assertIn("planning_task",page)
        self.assertEqual(page["events"][-1]["planning"]["state"],"needs_planner")
        self.assertFalse(page["commit_pending"])

    def test_changes(self):
        task=self.assign_card()
        self.assertTrue(self.once(task))
        commit=self.git("rev-parse","atomos-"+task)
        preview=self.action("open_preview",commit=commit,part=0)
        args=dict(commit=commit,scope=preview["collection_scope"],decision="changes")
        self.action("review_preview",409,note=" ",**args)
        move=dict(kind="delete_project",project=self.child,name="Reading",expected=0)
        self.chat(move)
        self.action("tested_files",409,commit=commit)
        self.chat(dict(move,kind="restore_project",expected=1))
        self.action("review_preview",409,note="Outdated",**args)
        restored=self.action("open_preview",commit=commit,part=0)
        self.assertNotEqual(restored["collection_scope"],args["scope"])
        args["scope"]=restored["collection_scope"]
        self.action("review_preview",note="Wider cards",**args)
        self.assertEqual(self.page()["progress"]["preview"]["decision"],"changes")
        self.assertEqual(self.action("open_preview",commit=commit,part=0)["review"],["changes","Wider cards"])
        self.action("review_preview",409,**dict(args,decision="accepted",note=""))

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
    suite=unittest.TestSuite(Collection(t) for t in ("test_branch","test_delivery","test_changes","test_adopt","test_changed_head","test_decline","test_repair","test_stop_on_drift","test_second_rejection","test_file_repair_accepted","test_unrelated_second_report","test_explicit_storage_constraint","test_unsupported_changes"))
    if not unittest.TextTestRunner().run(suite).wasSuccessful():
        raise SystemExit(1)
