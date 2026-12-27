"""Disposable end-to-end inbox selection through a real workspace and simulated GitHub."""
import json
import os
from pathlib import Path
import socket
import subprocess as sp
from concurrent.futures import ThreadPoolExecutor
from unittest.mock import patch
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_inbox_catalog import Work
from test_issue_adapter import CFG, ISSUE
from issue_intake import Enrollment
import issue_adapter as adapter
import issue_discovery as picker


class Discovery(Work):
    def runTest(self):
        cfg = dict(CFG, discovery=dict(anchor=self.project, after_issue=2))
        issue = dict(ISSUE, body=picker.QUERY)
        posts = []
        policy = Enrollment(cfg["repo"], cfg["installation"], cfg["bot"], frozenset(cfg["submitters"]))

        def catalog(frame, enabled=True, ok=True, selection=None):
            route = "--issue-inbox-discovery" if enabled else "--issue-inbox"
            args = []
            if selection is not None:
                route = "--issue-inbox-selected"
                path = self.base / "selection"
                path.write_text(json.dumps(dict(anchor=self.project, selection=selection,
                                                expires_at=int(time.time()) + 600)))
                path.chmod(0o600)
                args.append(path)
            reply = sp.run([self.projects_binary(), route, self.project, str(cfg["repo"]),
                            cfg["repository"], "Assistant", *args], cwd=self.root, env={},
                           input=json.dumps(frame), text=True, capture_output=True, timeout=8)
            self.assertEqual(reply.returncode == 0, ok, reply.stderr)
            if ok:
                return json.loads(reply.stdout)
            self.assertEqual(reply.stdout, "")

        def fake(path, body=None, tag=None):
            if path == "":
                return dict(id=12, owner={"id": 8}, private=True, full_name=cfg["repository"],
                            has_issues=True, archived=False, disabled=False), None
            if path == "/issues/3":
                return issue, None
            if body:
                posts.append(dict(body, user=dict(id=5), issue_url=issue["url"]))
                return posts[-1], None
            if path.startswith("/issues/comments"):
                return [], None
            return [issue], None

        frame = dict(kind="list_projects", repo=12, repository=cfg["repository"], anchor=self.project)
        catalog(frame, ok=False)
        catalog(dict(kind="check"), enabled=False)
        catalog(frame, enabled=False, ok=False)
        for bad in (dict(anchor=self.other), dict(repo=999), dict(repository="test/elsewhere"),
                    dict(command="inspect"), dict(kind="list_files")):
            catalog(dict(frame, **bad), ok=False)
        active = {self.child, self.project}
        for i in range(9):
            name = "@everyone #5 <tag> ~~~" if not i else "Sample " + str(i)
            project = self.chat(dict(kind="create", name=name, key=f"{700+i:032x}"))["id"]
            active.add(project)
        # Exercise the same one-frame Unix socket used by the adapter, including
        # EOF framing and the real handler binary. No installed endpoint.
        path = str(self.base / "picker.sock")
        with socket.socket(socket.AF_UNIX) as listener, patch.dict(os.environ, INBOX_SOCKET=path):
            listener.bind(path)
            listener.listen(1)
            listener.settimeout(8)
            def serve():
                peer, _ = listener.accept()
                with peer:
                    sp.run([self.projects_binary(), "--issue-inbox-discovery", self.project,
                            "12", "example/mail", "Assistant"], stdin=peer, stdout=peer,
                           cwd=self.root, env={}, timeout=8, check=True)
            with ThreadPoolExecutor(max_workers=1) as pool:
                serving = pool.submit(serve)
                self.assertEqual(adapter.rpc(frame), catalog(frame))
                serving.result()
        before = self.sql("SELECT * FROM history ORDER BY project,position")
        state = adapter.State(self.base / "discovery.db")
        self.addCleanup(state.db.close)
        for _ in range(2):
            adapter.tick(cfg, fake, catalog, state, reconnect=lambda: fake)
        self.assertEqual(len(posts), 1)
        self.assertEqual(self.sql("SELECT * FROM history ORDER BY project,position"), before)
        self.assertEqual(self.sql("SELECT count(*) FROM inbox_draft"), [(0,)])
        self.assertEqual(self.sql("SELECT count(*) FROM inbox_out"), [(0,)])
        self.assertNotIn("@everyone", posts[0]["body"])
        choices = picker.read_choices(policy, 17, 3, 8, issue["body"], posts[0], issue["url"])
        self.assertEqual([p[0] for p in choices], sorted(active))
        self.assertNotIn(self.other, dict(choices))
        self.assertIn(self.child, dict(choices))
        self.assertEqual([len(page) for page in catalog(frame)["pages"]], [8, 3])

        # A limited picker must not reveal the anchor or newly added projects.
        scope = [self.child+"@0"]
        limited = catalog(frame, selection=scope)
        self.assertEqual(picker.validate(limited), [self.child])
        self.assertEqual(limited["pages"][0][0]["name"], "Reading")
        for bad in ([], scope * 2, [self.other+"@0"], scope+[self.project+"@2"]):
            catalog(frame, selection=bad, ok=False)
        draft = dict(kind="add", issue=37, number=37, actor=8, revision="e"*64,
                     body="Unselected project", project=self.project)
        self.assertEqual(catalog(draft, selection=scope)["state"], "refused")
        self.assertEqual(self.sql("SELECT count(*) FROM inbox_draft"), [(0,)])
        pending = picker.PendingTask.prepare("Count books", ["Local"], ["Count"], ["Empty gives zero"])
        task = pending.select(policy, 17, 3, 8, issue["body"], posts[0], issue["url"],
                              confirmed_id=self.child)
        second = dict(issue, number=4, id=18, url=issue["url"][:-1]+"4", body=task)
        def limited_catalog(request):
            return catalog(request, selection=scope)
        self.assertEqual(adapter.process(cfg, second, fake, limited_catalog)["state"], "received")
        item, = self.chat(dict(kind="projects"))["inbox"]["items"]
        self.assertIn("Count books", item["body"])
        self.assertIn(self.child, item.values())
        decision = dict(kind="review_issue", receipt=item["receipt"], decision="accept")
        self.assertEqual(self.chat(decision)["project"], self.child)
        self.assertIn("Count books", self.page()["events"][-1]["text"])
        self.assertFalse(self.page()["work_pending"])
        self.assertFalse(self.page().get("commit_pending", False))
        self.assertEqual(self.git("branch", "--list").strip(), "")

        next_issue = dict(second, number=5, id=19)
        adapter.process(cfg, next_issue, fake, catalog)
        item, = self.chat(dict(kind="projects"))["inbox"]["items"]
        delete = dict(kind="delete_project", project=self.child, name="Reading", expected=0)
        self.chat(delete)
        self.assertNotIn(self.child, json.dumps(catalog(frame)))
        catalog(frame, selection=scope, ok=False)
        self.assertEqual(adapter.process(cfg, dict(second, number=6, id=20), fake, catalog)["state"], "refused")
        self.chat(dict(delete, kind="restore_project", expected=1))
        self.chat(dict(decision, receipt=item["receipt"]), 409)
        catalog(frame, selection=scope, ok=False)
        self.assertEqual(catalog(frame, selection=[self.child+"@2"]), limited)
        print("PASS selected inbox, excluded destination and explicit restore review")
        # Synthetic catalog faults only. No real project is modified.
        self.sql("UPDATE workspace_member SET anchor='%s' WHERE project='%s'" % (self.other,self.child))
        self.assertNotIn(self.child, json.dumps(catalog(frame)))
        self.assertEqual(adapter.process(cfg, dict(second, number=7, id=21), fake, catalog)["state"], "refused")
        self.sql("UPDATE workspace_trash SET revision=3")
        self.sql("INSERT OR IGNORE INTO workspace_trash SELECT id,1 FROM project")
        self.assertEqual(catalog(frame), dict(total=0, pages=[[]]))


if __name__ == "__main__":
    assert sys.flags.isolated and os.getuid()
    os.umask(0o077)
    Discovery().debug()
    print("PASS pinned private lookup, paging, scoped selection, ordinary review, Trash and empty result")
