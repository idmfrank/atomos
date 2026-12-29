"""Offline OAuth, browser, broker and worker integration with a real legacy catalog."""
import base64
import hashlib
import json
import os
from pathlib import Path
import runpy
import socket
import sqlite3
import subprocess as sp
import sys
import time

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here / "executor"))
import hosted_broker as broker
from test_github_provision import Fake, POLICY, TIP

tasks = runpy.run_path(str(here / "test-mcp-tasks.py"))
call, send, result, oauth = (tasks[k] for k in ("call", "send", "result", "oauth"))
SCOPES = tasks["ALL"].replace("offline_access", "projects:provision offline_access")
CONTENT = b"# Test project\n"
BLOB = hashlib.sha1(b"blob 15\0" + CONTENT).hexdigest()


class Remote(Fake):
    mode = "100644"

    def request(self, method, path, body=None):
        if "/git/commits/" in path:
            assert path.endswith(TIP)
            return 200, dict(sha=TIP, tree=dict(sha="a"*40))
        if "/git/trees/" in path:
            return 200, dict(sha="a"*40, truncated=False, tree=[
                dict(mode=self.mode, type="blob", size=len(CONTENT), sha=BLOB, path="README.md")])
        if "/git/blobs/" in path:
            return 200, dict(sha=BLOB, size=len(CONTENT), encoding="base64",
                             content=base64.b64encode(CONTENT).decode())
        return super().request(method, path, body)


class Hosted(tasks["api"]["intake"]["Intake"]):
    account = POLICY
    slug = "hosted-project"
    restricted = False

    def catalog(self, msg):
        parent, child = socket.socketpair()
        with parent, child:
            parent.sendall(json.dumps(msg).encode())
            parent.shutdown(socket.SHUT_WR)
            p = sp.run([self.projects_binary(), "--hosted-broker", self.policy, str(os.getuid())],
                       stdin=child, stdout=child, stderr=sp.PIPE, env={}, cwd=self.root, timeout=10)
            assert p.returncode == 0, (msg["op"], p.stderr)
            return json.loads(parent.recv(4096))

    def dispatch(self):
        ledger = broker.Ledger(self.ledger)
        try:
            return broker.dispatch(self.catalog, ledger, self.policy.read_bytes(), lambda p, r: self.remote)
        finally:
            ledger.close()

    def exercise(self, home, path):
        self.configure(planning=True, task_controls=True, provision=self.account.owner_login)
        self.issuer.expected_scope = SCOPES
        meta = send(path, route="/.well-known/oauth-protected-resource/mcp")[2]
        token = self.issuer.exchange(meta, server=self.issuer.server, credentials=dict(client_secret=self.issuer.secret))
        token = self.issuer.refresh(self.issuer.current)
        old = self.issuer.sign(scope=tasks["ALL"])

        def ok(msg):
            code, _, data = send(path, msg, token)
            assert code == 200 and not data.get("result", {}).get("isError"), (json.loads(msg)["params"]["name"], data)
            return result(data)

        def reject(msg, auth=token):
            code, _, data = send(path, msg, auth)
            assert code == 200 and ("error" in data or data["result"]["isError"]), (code,data)
            assert "structuredContent" not in str(data)

        self.policy = home / "hosted"
        self.ledger = home / "ledger"
        self.ledger.mkdir(mode=0o700)
        self.remote = Remote()
        self.policy.write_text(json.dumps(dict(anchor=self.project, enabled=True,
            owner_login=self.account.owner_login, owner_id=self.account.owner_id, only_slug=self.slug if self.restricted else None,
            discovery_policy=str(home / "policy"), expires_at=int(time.time())+600)))
        before = ok(call("list_projects"))
        caps = ok(call("health"))["capabilities"]
        assert "create_project" not in caps and set(broker_ops) <= set(caps), caps
        db = self.root / "projects.db"

        def legacy():
            with sqlite3.connect(db) as c:
                assert c.execute("pragma foreign_key_check").fetchall() == []
                return c.execute("SELECT rowid,* FROM project WHERE checkout IS NOT NULL").fetchall()

        saved = legacy()
        git = lambda: set(self.root.rglob(".git")) | set(self.root.rglob("origin.git"))
        original = git()
        assert original
        name = "Hosted project"
        args = dict(project_name=name, repository_slug=self.slug, confirmed=True,
                    request_id="1"*32, owner_login=self.account.owner_login)
        create = call("create_github_project", **args)
        status = call("get_repository_status", request_id=args["request_id"])
        reject(create)
        enabled = sp.run([self.projects_binary(), "--enable-hosted", self.policy], cwd=self.root,
                         capture_output=True, env={})
        assert enabled.returncode == 0, enabled.stderr
        assert ok(call("list_projects")) == before and legacy() == saved
        if not self.restricted:
            self.associate(ok, reject, old, db)
        reject(create, old)
        reject(call("create_project", request_id="2"*32, project_name=name))
        for changes in [dict(confirmed=False), dict(repository_slug="../git"), dict(owner_login="another"),
                        dict(repository_slug="-bad"), dict(private=False)]:
            reject(call("create_github_project", **(args | changes)))
        pending = ok(create)
        assert pending["state"] == "pending" and ok(status) == ok(create) == pending
        assert ok(call("list_projects")) == before and self.page()["work_enabled"]
        print("PASS catalog upgrade, denied scope, destination, no fallback and pending replay", flush=True)
        self.create_remote(ok, status, db)
        receipt = ok(status)
        assert receipt["state"] == "verified" and ok(create) == receipt
        pid = receipt["project_id"]
        assert pid in str(ok(call("list_projects")))
        assert git() == original and not (self.root / pid).exists()
        assert ok(call("get_project_status", project_id=pid))["progress"]["total"] == 0
        dest = dict(project_id=pid, project_name=name)
        request = ok(call("submit_task", **dest, title="Verify repository README.md", request_id="3"*32))
        source = dict(dest, position=request["position"])
        q = ok(call("start_planning", **source, request_id="4"*32))
        assert "README.md" in q["question"], q
        plan = ok(call("answer_clarification", **source, review=q["review"], answer="repository", request_id="5"*32))
        assert plan["effect"] == "repository" and receipt["main"] in plan["tasks"][0]["action"]
        assert self.catalog({"op":"next"})["op"] == "idle"
        approval = dict(source, request_id="6"*32, review=plan["review"])
        reject(call("approve_work", **dict(approval, review=q["review"])))
        approved = ok(call("approve_work", **approval))
        assert approved["work_state"] == "queued"
        assert self.dispatch() == "checked"
        read = call("get_task_result", project_id=pid, plan=request["position"], number=1)
        evidence = ok(read)["evidence"]
        assert evidence["kind"] == "repository" and evidence["matched"]
        assert self.catalog({"op":"next"})["op"] == "idle"
        assert git() == original and legacy() == saved and not (self.root / pid).exists()
        print("PASS reopened remote project, exact review, pinned task, evidence, legacy bindings and cleanup", flush=True)
        self.verify(evidence, receipt, db)
        if not self.restricted:
            self.browser_cases(pid, db, git, original, home)
            args.update(request_id="9"*32, project_name="Withdrawn", repository_slug="withdrawn")
            assert ok(call("create_github_project", **args))["state"] == "pending"
            self.configure(planning=True, task_controls=True)
            assert self.dispatch() == "idle"
            with sqlite3.connect(db) as c:
                assert c.execute("SELECT state FROM hosted_request WHERE slug='withdrawn'").fetchone() == ("blocked",)
            print("PASS revoked grant blocked before external work")

    def browser_cases(self, pid, db, git, original, home):
        page = self.chat(dict(kind="conversation", project=pid, action=dict(kind="page")))
        assert page["hosted"] and page["name"] == "Hosted project"
        projects = self.chat(dict(kind="projects"))["projects"]
        assert next(p for p in projects if p["id"] == pid)["repository"] == "example-owner/hosted-project"
        self.action("inspect", 409, pid, offset=0)
        self.command(ok=False, op="create", key="0"*32, name="Fallback")
        create = dict(kind="create", name="Browser", key="f"*32)
        self.chat(create, 409)
        self.chat(dict(create, repository="another/browser"), 409)
        assert self.chat(dict(create, repository="example-owner/browser"))["state"] == "pending"
        self.remote = Remote()
        self.remote.post_status = 422
        assert self.dispatch() == "blocked"
        assert self.chat(dict(kind="projects"))["hosting"]["requests"][0]["state"] == "blocked"

        def inbox(kind, **values):
            sp.run([self.projects_binary(),"--issue-inbox",self.project,"111","example/mail","Assistant"],
                   cwd=self.root,input=json.dumps(dict(kind=kind,**values)),text=True,env={},
                   timeout=12,capture_output=True,check=True)
        inbox("check")
        inbox("add", number=5, issue=7, actor=10, revision="a"*64, name="Mail", body="Sample")
        item, = self.chat(dict(kind="projects"))["inbox"]["items"]
        choose = dict(kind="review_issue", receipt=item["receipt"], decision="accept")
        self.chat(choose, 409)
        choose["repository"] = "example-owner/mail"
        assert self.chat(choose)["state"] == "pending"
        self.remote = Remote()
        original_request = self.remote.request

        def other(*args):
            code, obj = original_request(*args)
            if obj and "id" in obj:
                obj["id"] = 777
            return code, obj
        self.remote.request = other
        assert self.dispatch() == "verified"
        assert self.chat(choose)["state"] == "accepted"
        assert git() == original
        print("PASS stale browser refused, collision blocked, approved inbox resume and no Git fallback")

    def associate(self, ok, reject, old, db):
        with sqlite3.connect(db) as c:
            name = c.execute("SELECT name FROM project WHERE id=?", (self.child,)).fetchone()[0]
        snap = dict(project_id=self.child, project_name=name, owner_login=self.account.owner_login,
                    owner_id=self.account.owner_id, repository_slug="-".join(name.lower().split()),
                    repository_id=912345, private=True, default_branch="main", main="c"*40)

        def cli(op, data, success=True):
            p = sp.run([self.projects_binary(), "--"+op], cwd=self.root, input=json.dumps(data).encode(),
                       capture_output=True, env={}, timeout=8)
            assert (p.returncode == 0) == success, (op, p.stderr, data if success else "")
            if success:
                return json.loads(p.stdout)

        msg = call("get_repository_status", project_id=self.child)
        reject(msg)
        for delta in (dict(default_branch="dev"), dict(private=False), dict(repository_id=0),
                      dict(repository_slug="other"), dict(owner_id=0), dict(owner_login="wrong"),
                      dict(project_name="wrong"), dict(main="0"*40), dict(project_id=self.other)):
            cli("review-association", dict(snapshot=snap | delta), False)
        review = cli("review-association", dict(snapshot=snap))["review"]
        cli("associate-legacy", dict(snapshot=snap), False)
        cli("associate-legacy", dict(snapshot=snap | dict(main="d"*40), review=review), False)
        receipt = cli("associate-legacy", dict(snapshot=snap, review=review))
        cli("associate-legacy", dict(snapshot=snap, review=review), False)
        assert receipt == cli("association-status", self.child) == ok(msg)
        assert receipt["state"] == "associated" and not receipt["delivery_granted"]
        reject(msg, old)
        reject(call("get_repository_status", request_id="1"*32, project_id=self.child))
        reject(call("get_repository_status"))
        reject(call("create_github_project", request_id="e"*32, project_name="Duplicate",
                    confirmed=True, owner_login=self.account.owner_login, repository_slug=snap["repository_slug"]))
        print("PASS private association, immutable review, scoped snapshot and reserved destination", flush=True)

    def create_remote(self, ok, status, db):
        self.remote.lose = True
        assert self.dispatch() == "unknown" and ok(status)["state"] == "unknown"
        assert self.dispatch() == "idle"
        with sqlite3.connect(db) as c:
            c.execute("UPDATE hosted_event SET at=at-61")
        assert self.dispatch() == "verified" and len(self.remote.posts) == 1
        print("PASS lost POST response, durable restart and GET-only recovery")

    def verify(self, evidence, receipt, db):
        assert evidence["sha256"] == hashlib.sha256(CONTENT).hexdigest()
        job = dict(slug=self.slug, repository_id=456, tip=TIP)
        self.remote.mode = "120000"
        for changes in ({}, {"repository_id": 457}, {"tip": "b"*40}):
            try:
                broker.check_readme(self.remote, self.account, job | changes)
            except broker.Refused:
                continue
            raise AssertionError("drift or link accepted")
        print("PASS remote substitution, branch drift and symlink denied")


broker_ops = ("create_github_project", "get_repository_status")
if __name__ == "__main__":
    assert sys.flags.isolated and __debug__
    os.umask(0o077)
    Hosted().debug()
