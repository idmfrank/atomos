"""Private catalog, disposable HTTPS and offline SDK. No installed services."""
import json
from pathlib import Path
import runpy
import subprocess
import time
import unittest

here = Path(__file__).resolve().parent
web = runpy.run_path(str(here / "test-browser-session.py"))
spec = runpy.run_path(str(here / "test-project-changes.py"))
token = web["token"]


def enable(case):
    case.command(op="enable_changes")
    case.command(op="enable_execution")
    case.command(op="enable_workspace_work", id=case.project)


class Combo(web["WebSession"]):
    def check_workspace(self, proc):
        enable(self)
        super().check_workspace(proc)


class Work(web["WebSession"]):
    git = spec["Changes"].git

    def action(self, kind, status=200, project=None, **fields):
        req = dict(kind="work", project=project or self.child, action=dict(kind=kind, **fields))
        result = self.chat(req, status)
        if status == 200:
            self.assertEqual(result["project"], req["project"])
            return result["result"]

    def setUp(self):
        super().setUp()
        claim = self.prepare()
        self.owner(claim)
        self.owner(dict(claim, kind="finish", answer=web["base"]["record"]))
        self.stop(self.proc)
        self.control_mode = "workspace"
        self.start()
        self.login()
        self.action("inspect", 409, self.project, offset=0)
        enable(self)
        self.child = self.chat(dict(kind="create", name="Reading", key=token(90)))["id"]
        self.checkout = self.root / self.child / "checkout"
        self.assertTrue(self.page()["work_enabled"])

    def page(self):
        return self.chat(dict(kind="conversation", project=self.child, action=dict(kind="page")))

    def test_inspection(self):
        self.chat(dict(kind="work", project=self.child, action=dict(kind="inspect", offset=0)),
                  403, **{"X-AtomOS-CSRF": "bad"})
        self.action("inspect", 409, self.other, offset=0)
        self.action("inspect", 409, offset=0, checkout="/")
        self.action("run", 409, command="pwd")
        self.assertEqual(self.action("inspect", offset=0)["commit"], "unborn")
        data = "# Reading\n### Requirement: Access\n#### Scenario: Remote\n- [ ] Prepare\n"
        for path in ["README.md", ".env", "credentials.json"]:
            (self.checkout/path).write_text(data)
        (self.checkout/"source.py").write_text("def read():\n    raise RuntimeError()\n")
        (self.checkout/"link.md").symlink_to("README.md")
        (self.checkout/"large.md").write_text("a"*16385)
        (self.checkout/"binary.txt").write_bytes(b"a\0b")
        for n in range(60):
            (self.checkout/f"file{n}.md").touch()
        self.git("add", ".")
        self.git("commit", "-qm", "initial")
        (self.checkout/"README.md").write_text("uncommitted")
        listing = self.action("inspect", offset=0)
        self.assertEqual((len(listing["files"]), listing["eligible"], listing["total"]), (48, 64, 67))
        self.assertFalse(self.action("inspect", offset=48)["more"])
        commit = listing["commit"]
        read = self.action("read", commit=commit, path="README.md")
        self.assertEqual(read["content"], data)
        self.assertEqual([read["summary"][k] for k in ("requirements","scenarios","unchecked")], [1,1,1])
        code = self.action("read", commit=commit, path="source.py")
        self.assertEqual(code["summary"]["outline"][0]["title"], "def read():")
        for path in [".env", "link.md", "../README.md", "credentials.json", "binary.txt", "large.md"]:
            self.action("read", 409, commit=commit, path=path)
        self.git("commit", "-qam", "next")
        self.action("read", 409, commit=commit, path="README.md")

    def drain(self):
        self.action("check", task=token(95))
        self.stop(self.proc)
        proc = subprocess.Popen([self.projects_binary(), "--workspace-worker", self.project],
                                cwd=self.root, env={})
        try:
            until = time.monotonic()+12
            while True:
                self.assertIsNone(proc.poll())
                req = dict(kind="work", project=self.child, action=dict(kind="status", task=token(95)))
                reply = subprocess.check_output([self.projects_binary(), "--workspace", self.project],
                    cwd=self.root, env={}, input=json.dumps(req)+"\n", text=True, timeout=8)
                current = json.loads(reply)["result"]
                if current["state"] == "completed":
                    break
                self.assertLess(time.monotonic(), until, current)
                time.sleep(.15)
        finally:
            proc.terminate()
            proc.wait(timeout=6)

    def test_trash(self):
        delete = dict(kind="delete_project", project=self.child, name="Reading", expected=0)
        self.chat(delete, 403, **{"X-AtomOS-CSRF":"wrong"})
        for bad in [dict(project=self.project), dict(project=self.other), dict(name="Other"),
                    dict(expected=1), dict(permanent=True)]:
            self.chat({**delete, **bad}, 409)
        self.action("note", key=token(121), text="Preserve this note")
        self.action("check", task=token(122))
        self.chat(delete, 409)
        self.action("cancel", task=token(122))
        events = self.page()["events"]
        identity = self.checkout.stat().st_ino
        self.assertTrue(self.chat(delete)["deleted"])
        self.chat(delete, 409)
        self.stop(self.proc)
        self.start()
        self.login()
        index = self.chat(dict(kind="projects"))
        self.assertEqual([p["id"] for p in index["projects"]], [self.project])
        self.assertEqual(index["trash"][0]["id"], self.child)
        self.action("inspect", 409, offset=0)
        self.chat(dict(kind="conversation", project=self.child, action=dict(kind="page")), 409)
        self.chat(dict(kind="create", key=token(90), name="Reading"), 409)
        self.chat(dict(kind="create", key=token(123), name="Reading"), 409)
        self.chat(dict(delete, kind="restore_project"), 409)
        restore = dict(delete, kind="restore_project", expected=1)
        self.assertFalse(self.chat(restore)["deleted"])
        self.chat(restore, 409)
        self.chat(delete, 409)
        self.assertEqual(self.page()["events"], events)
        self.assertEqual(self.checkout.stat().st_ino, identity)
        self.assertEqual(self.chat(dict(kind="projects"))["trash"], [])

    def test_layout(self):
        partial = self.checkout/"openspec/changes/book-list"
        partial.mkdir(parents=True)
        (partial/"proposal.md").write_text("Read only")
        self.git("add", ".")
        self.git("commit", "-qm", "proposal")
        first = self.git("rev-parse", "HEAD")
        self.action("audit", task=token(71), commit=first)
        (partial/"tasks.md").write_text("- [ ] Read")
        self.git("add", ".")
        self.git("commit", "-qm", "tasks")
        second = self.git("rev-parse", "HEAD")
        self.action("audit", 409, task=token(72), commit=first)
        self.action("audit", task=token(72), commit=second)
        self.drain()
        self.start()
        self.login()
        self.assertEqual(self.action("status", task=token(71))["state"], "interrupted")
        result = self.action("status", task=token(72))
        self.assertEqual(result["commit"], second)
        self.assertEqual(result["audit"], dict(changes=1, baseline=0, incomplete=1,
            examples=[dict(change="book-list", missing=["design.md","spec delta"])]))

    def test_worker(self):
        change = token(91)
        note = self.action("note", key=token(92), text="Reading group access")
        fields = dict(change=change, source=note["cursor"], source_revision=note["revision"],
                      draft=spec["DRAFT"])
        self.action("save", 409, self.project, expected=0, **fields)
        self.action("save", expected=0, **fields)
        review = self.action("review", change=change)
        self.assertEqual(review["commit"], "unborn")
        fields["draft"] = dict(fields["draft"], objective="Offer remote attendance.")
        self.action("save", expected=1, **fields)
        self.action("assign", 409, change=change, target=review["target"])
        review = self.action("review", change=change)
        self.assertEqual(len(review["files"]), 4)
        self.assertEqual(self.action("draft", change=change)["revision"], 2)
        self.action("check", task=token(93))
        self.action("cancel", 409, self.project, task=token(93))
        self.assertEqual(self.action("cancel", task=token(93))["state"], "cancelled")
        legacy = dict(op="assignment", id=self.child, task=token(94))
        self.command(**legacy, action=dict(kind="submit", job=dict(operation="check_catalog")))
        self.action("status", 409, task=token(94))
        assign = dict(change=change, target=review["target"])
        job = self.action("assign", **assign)
        self.assertEqual(job["state"], "queued")
        self.assertEqual(self.action("assign", **assign)["task"], job["task"])
        self.drain()
        self.assertEqual(self.command(**legacy, action=dict(kind="status"))["state"], "queued")
        self.start()
        self.login()
        result = self.action("status", task=job["task"])
        self.assertEqual((result["state"], result["local_evidence"]), ("completed", "files_match"))
        self.assertTrue(any(e.get("task") == job["task"] for e in self.page()["events"]))
        proof = self.action("verify", change=change)
        self.assertEqual(proof["state"], "files_match")
        self.assertEqual(proof["files"], review["files"])
        for name, content in review["files"].items():
            self.assertEqual((self.checkout/review["directory"]/name).read_text(), content)
        subprocess.run([spec["CLI"], "validate", spec["NAME"], "--strict", "--no-interactive"],
                       cwd=self.checkout, check=True, timeout=20)
        (self.checkout/review["directory"]/"tasks.md").write_text("changed")
        self.action("verify", 409, change=change)


def load_tests(loader, tests, pattern):
    return unittest.TestSuite([Work("test_inspection"), Work("test_layout"), Work("test_worker"), Work("test_trash"), Combo("test_workspace")])


if __name__ == "__main__":
    unittest.main()
